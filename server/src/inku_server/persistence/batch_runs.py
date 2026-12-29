"""Durable, owner-scoped batch leases using the existing application settings table."""

from __future__ import annotations

import hashlib
import json
import re
import time
import uuid
from dataclasses import dataclass

from fastapi import HTTPException
from sqlalchemy import select
from sqlalchemy.engine import Engine

from ..batch_limits import FILE_LINE_LIMIT, FILE_TEXT_LIMIT, FILE_WORK_LIMIT, TEXT_LIMIT
from ..description_labels import pipeline_description
from ..description_whitespace import trim_description_whitespace
from .schema import AppSettingRow

LEASE_MS = 90_000


def batch_prefix(owner: str) -> str:
    return "batch-run:" + hashlib.sha256(owner.encode()).hexdigest() + ":"


def batch_text_prefix(owner: str) -> str:
    return "batch-text:" + hashlib.sha256(owner.encode()).hexdigest() + ":"


def _text_key(owner: str, run_id: str) -> str:
    return batch_text_prefix(owner) + hashlib.sha256(run_id.encode()).hexdigest()


def _check_limit(code: str, actual: int, limit: int, line: int | None = None) -> None:
    if actual > limit:
        raise HTTPException(422, {"code": code, "limit": limit, "actual": actual, "line": line})


def _check_new_prompt(body: dict) -> None:
    prompt = body.get("prompt", "")
    if body.get("source") != "file":
        _check_limit("batch_text_too_long", len(prompt), TEXT_LIMIT)
        return
    prompt = re.sub(r"\r\n|[\r\u0085\u2028\u2029]", "\n", prompt)
    _check_limit("batch_text_too_long", len(prompt), FILE_TEXT_LIMIT)
    _check_limit("batch_too_many_works", body["total"], FILE_WORK_LIMIT)
    lines = prompt.split("\n")
    for number, line in enumerate(lines, 1):
        _check_limit("batch_line_too_long", len(line), FILE_LINE_LIMIT, number)
    works = sum(bool(trim_description_whitespace(pipeline_description(text)))
                for line in lines if (text := trim_description_whitespace(line)))
    _check_limit("batch_too_many_works", works, FILE_WORK_LIMIT)
    if works != body["total"]:
        raise HTTPException(422, "batch_work_count_mismatch")


def _summary(record: dict) -> dict:
    result = {key: value for key, value in record.items() if key not in {"prompt", "prompt_sha256", "lease"}}
    result.setdefault("source", "box")
    result.setdefault("filename", None)
    result.setdefault("characters", len(record.get("prompt", "")))
    return result


def _key(owner: str, run_id: str) -> str:
    return batch_prefix(owner) + hashlib.sha256(run_id.encode()).hexdigest()


@dataclass
class BatchRuns:
    engine: Engine

    def require(self, owner: str, run_id: str, lease: str) -> None:
        with self.engine.connect() as connection:
            row = connection.execute(select(AppSettingRow.value).where(AppSettingRow.key == _key(owner, run_id))).scalar_one_or_none()
        record = json.loads(row) if row else None
        if not record or record["lease"] != lease or record["state"] != "running" or record["updated_at"] + LEASE_MS <= int(time.time() * 1000):
            raise HTTPException(409, "batch_lease_lost")

    def start(self, owner: str, body: dict, active_ids: set[str]) -> dict:
        now = int(time.time() * 1000)
        key = _key(owner, body["run_id"])
        prompt = body.get("prompt", "")
        prompt_sha256 = hashlib.sha256(prompt.encode()).hexdigest()
        text_key = _text_key(owner, body["run_id"])
        with self.engine.connect() as connection:
            connection.exec_driver_sql("BEGIN IMMEDIATE")
            row = connection.execute(select(AppSettingRow.value).where(AppSettingRow.key == key)).scalar_one_or_none()
            previous = json.loads(row) if row else None
            if previous:
                if previous["state"] == "completed":
                    raise HTTPException(409, "batch_already_completed")
                if body["run_id"] in active_ids or (previous["state"] == "running" and previous["updated_at"] + LEASE_MS > now):
                    raise HTTPException(409, "batch_still_active")
                same_prompt = (previous["prompt"] == prompt if "prompt" in previous
                               else previous.get("prompt_sha256") == prompt_sha256)
                if not same_prompt or any(previous.get(field) != body.get(field) for field in ("total", "kind", "conditions")):
                    raise HTTPException(409, "batch_plan_changed")
            else:
                _check_new_prompt(body)
            lease = uuid.uuid4().hex
            record = {**body, "prompt_sha256": prompt_sha256, "characters": len(prompt),
                      "state": "running", "lease": lease, "updated_at": now,
                      "completed": previous.get("completed", 0) if previous else 0}
            record.pop("prompt", None)
            if previous:
                record["source"] = previous.get("source", "box")
                record["filename"] = previous.get("filename")
            if prompt:
                from sqlalchemy.dialects.sqlite import insert

                connection.execute(insert(AppSettingRow.__table__).values(key=text_key, value=prompt, at=now)
                                   .on_conflict_do_nothing(index_elements=["key"]))
            if not previous and body["kind"] == "web":
                rows = connection.execute(select(AppSettingRow.value).where(
                    AppSettingRow.key.startswith(batch_prefix(owner)), AppSettingRow.key != key))
                obsolete = []
                for (value,) in rows:
                    older = json.loads(value)
                    if older["kind"] != "web" or older["run_id"] in active_ids:
                        continue
                    if older["state"] == "running" and older["updated_at"] + LEASE_MS > now:
                        continue
                    obsolete.append(_text_key(owner, older["run_id"]))
                if obsolete:
                    connection.execute(AppSettingRow.__table__.delete().where(AppSettingRow.key.in_(obsolete)))
            if previous:
                connection.execute(AppSettingRow.__table__.update().where(AppSettingRow.key == key).values(value=json.dumps(record, ensure_ascii=False), at=now))
            else:
                connection.execute(AppSettingRow.__table__.insert().values(key=key, value=json.dumps(record, ensure_ascii=False), at=now))
            connection.commit()
        return {"lease": lease, "lease_ms": LEASE_MS}

    def update(self, owner: str, run_id: str, lease: str, completed: int, state: str) -> None:
        now = int(time.time() * 1000)
        key = _key(owner, run_id)
        with self.engine.connect() as connection:
            connection.exec_driver_sql("BEGIN IMMEDIATE")
            row = connection.execute(select(AppSettingRow.value).where(AppSettingRow.key == key)).scalar_one_or_none()
            record = json.loads(row) if row else None
            if not record or record["lease"] != lease or record["state"] != "running":
                raise HTTPException(409, "batch_lease_lost")
            if completed > record["total"]:
                raise HTTPException(422, "batch_completed_exceeds_total")
            if state == "completed" and max(record["completed"], completed) != record["total"]:
                raise HTTPException(422, "batch_not_complete")
            if state == "finished_with_failures" and max(record["completed"], completed) == record["total"]:
                raise HTTPException(422, "batch_has_no_failures")
            record.update(completed=max(record["completed"], completed), state=state, updated_at=now)
            if state == "completed" and record.get("prompt"):
                prompt = record.pop("prompt")
                record.update(characters=len(prompt), prompt_sha256=hashlib.sha256(prompt.encode()).hexdigest())
            connection.execute(AppSettingRow.__table__.update().where(AppSettingRow.key == key).values(value=json.dumps(record, ensure_ascii=False), at=now))
            if state == "completed":
                connection.execute(AppSettingRow.__table__.delete().where(AppSettingRow.key == _text_key(owner, run_id)))
            connection.commit()

    def detail(self, owner: str, run_id: str) -> dict:
        key, text_key = _key(owner, run_id), _text_key(owner, run_id)
        with self.engine.connect() as connection:
            rows = dict(connection.execute(select(AppSettingRow.key, AppSettingRow.value).where(
                AppSettingRow.key.in_((key, text_key)))).all())
        if key not in rows:
            raise HTTPException(404, "batch_not_found")
        record = json.loads(rows[key])
        summary = _summary(record)
        prompt = record.get("prompt", rows.get(text_key))
        if prompt is None and summary["characters"]:
            raise HTTPException(410, "batch_text_gone")
        return {**summary, "prompt": prompt or ""}

    def list(self, owner: str | None, active_ids: set[str]) -> list[dict]:
        with self.engine.connect() as connection:
            query = select(AppSettingRow.key, AppSettingRow.value, AppSettingRow.at).where(
                AppSettingRow.key.startswith(batch_prefix(owner) if owner is not None else "batch-run:"))
            rows = connection.execute(query.order_by(AppSettingRow.at.desc()).limit(100)).all()
        now = int(time.time() * 1000)
        result = []
        for _key_value, value, _at in rows:
            item = json.loads(value)
            item.pop("lease", None)
            if item["state"] != "completed" and item["run_id"] in active_ids and (
                item["state"] != "running" or item["updated_at"] + LEASE_MS <= now
            ):
                item["state"] = "uncertain"
            elif item["state"] == "running" and item["updated_at"] + LEASE_MS <= now:
                item["state"] = "lease_expired"
            result.append(_summary(item))
        return result

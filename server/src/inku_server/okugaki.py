"""Manual, read-only lineage recitation for okugaki records.

This module depends on the shared composition mirror, but no generation module
depends on it.  Requests are deliberately built one generation at a time so an
earlier observation cannot contain information from a later generation.
"""

from __future__ import annotations

import base64
import hashlib
import json
import os
from collections import OrderedDict
from datetime import datetime
from threading import Lock
from time import monotonic
from typing import Any, Callable
from zoneinfo import ZoneInfo

from inku_analysis.rasterizer import svg_to_png

from .model_settings import provider_for_model
from .saved_work import saved_work
from .vision_client import check_vision_access, vision_connection, vision_text

DEFAULT_MODEL = os.getenv("INKU_OKUGAKI_MODEL", "meta/llama-3.2-90b-vision-instruct")
_VISION_RESPONSE_CACHE: OrderedDict[str, tuple[float, str]] = OrderedDict()
_VISION_RESPONSE_CACHE_LOCK = Lock()


def _core(request: dict[str, Any]) -> dict[str, Any]:
    """Ask the core for an okugaki rule; its facts are the same on every host."""
    answer = saved_work(request)
    if answer.get("outcome") != "ok":
        raise ValueError(f"okugaki core refused: {answer.get('code')}: {answer.get('reason')}")
    return answer


def build_fact_sheet(branch: dict[str, Any]) -> dict[str, Any]:
    nodes = []
    for node in branch["nodes"]:
        history = node.get("history") if isinstance(node.get("history"), dict) else {}
        score = history.get("score")
        nodes.append({
            "id": node["id"],
            "state": node["state"],
            "at": node["at"],
            "child_count": node.get("child_count", 0),
            "source_text": history.get("source_text"),
            "input": history.get("input"),
            "score": score if isinstance(score, dict) else None,
        })
    edges = [
        {"derivation_kind": edge["derivation_kind"], "metadata": edge.get("metadata")}
        for edge in branch["edges"]
    ]
    return _core({"action": "colophon_fact_sheet", "nodes": nodes, "edges": edges})["fact_sheet"]


def build_generation_request(fact_sheet: dict[str, Any], index: int, prior_observations: list[str]) -> dict[str, Any]:
    """Build a prefix-only request. Tests rely on this structural boundary."""
    return _core({
        "action": "colophon_request",
        "fact_sheet": fact_sheet,
        "index": index,
        "prior_observations": prior_observations,
    })["request"]


def _png_data_url(svg: str, *, width: int = 512, height: int = 512) -> str:
    png = svg_to_png(svg, width=width, height=height)
    return "data:image/png;base64," + base64.b64encode(png).decode("ascii")


def _vision_thumbnail_data_url(svgs: list[str]) -> str | None:
    """Rasterize one work or one before/after pair once, preserving artwork aspect."""
    clean = [svg for svg in svgs if svg]
    if not clean:
        return None
    encoded = [base64.b64encode(svg.encode("utf-8")).decode("ascii") for svg in clean[:2]]
    if len(encoded) == 1:
        sheet = (
            '<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="0 0 512 512">'
            '<rect width="512" height="512" fill="white"/>'
            f'<image href="data:image/svg+xml;base64,{encoded[0]}" x="0" y="0" width="512" height="512" '
            'preserveAspectRatio="xMidYMid meet"/>'
            '</svg>'
        )
        return _png_data_url(sheet)
    sheet = (
        '<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="512" viewBox="0 0 1024 512">'
        '<rect width="1024" height="512" fill="white"/>'
        f'<image href="data:image/svg+xml;base64,{encoded[0]}" x="0" y="0" width="512" height="512" '
        'preserveAspectRatio="xMidYMid meet"/>'
        f'<image href="data:image/svg+xml;base64,{encoded[1]}" x="512" y="0" width="512" height="512" '
        'preserveAspectRatio="xMidYMid meet"/>'
        '</svg>'
    )
    return _png_data_url(sheet, width=768, height=384)


def _system_prompt(language: str) -> str:
    if language == "en":
        return (
            "You are a first-person reader of an artwork lineage. Describe only visible, observable changes. "
            "Use 'I see' or 'it appears to me'. Never score, rank, recommend, praise, condemn, infer authorial "
            "intent or emotion, or describe this generation as progress toward a later result. Captions are context only: "
            "never quote, paraphrase, or narrate them. Name concrete shapes, colors, positions, density, and movement. "
            "Return one short paragraph only."
        )
    return (
        "あなたは作品系譜を読む一人称の鑑賞者です。見える物理と観察できる変化だけを、"
        "「私には〜と見える」「私は〜と読んだ」の形で述べてください。評価、点数、順位、推薦、"
        "作者の意図や感情の断定、後の完成へ向かう目的論を含めないでください。詞書は補助情報に限り、"
        "引用・言い換え・物語化をせず、形、色、位置、密度、動きの見える差を具体的に述べ、短い一段落だけを返してください。"
    )


def _cached_vision_response(cache_key: str, generate: Callable[[], str]) -> str:
    """Reuse successful prefix reads so retrying a failed branch resumes cheaply."""
    ttl_seconds = max(0.0, float(os.getenv("INKU_OKUGAKI_CACHE_TTL_SECONDS", "1800")))
    if ttl_seconds == 0:
        return generate()
    now = monotonic()
    with _VISION_RESPONSE_CACHE_LOCK:
        cached = _VISION_RESPONSE_CACHE.get(cache_key)
        if cached is not None and now - cached[0] <= ttl_seconds:
            _VISION_RESPONSE_CACHE.move_to_end(cache_key)
            return cached[1]
        if cached is not None:
            del _VISION_RESPONSE_CACHE[cache_key]
    response = generate()
    if not response:
        return response
    max_entries = max(1, int(os.getenv("INKU_OKUGAKI_CACHE_MAX_ENTRIES", "256")))
    with _VISION_RESPONSE_CACHE_LOCK:
        _VISION_RESPONSE_CACHE[cache_key] = (monotonic(), response)
        _VISION_RESPONSE_CACHE.move_to_end(cache_key)
        while len(_VISION_RESPONSE_CACHE) > max_entries:
            _VISION_RESPONSE_CACHE.popitem(last=False)
    return response


def _vision_cache_key(
    *, provider: str, model_id: str, base_url: str, language: str, request: dict[str, Any], images: list[str],
    session: dict[str, Any] | None = None,
) -> str:
    payload = {
        "version": 1,
        "provider": provider,
        "model": model_id,
        "base_url": base_url,
        "language": language,
        "system_prompt": _system_prompt(language),
        "request": request,
        "images": [hashlib.sha256(image.encode("utf-8")).hexdigest() for image in images],
    }
    if session is not None:
        payload["chatgpt_session"] = session
    canonical = json.dumps(payload, ensure_ascii=False, sort_keys=True, separators=(",", ":"))
    return hashlib.sha256(canonical.encode("utf-8")).hexdigest()


def _generation_instruction(language: str, request: dict[str, Any], *, paired: bool) -> str:
    facts = json.dumps(request, ensure_ascii=False, sort_keys=True)
    if language == "ja":
        note = "画像は左が前世代、右が現世代です。両者の見える差を読んでください。" if paired else "画像は現世代です。見える物理だけを読んでください。"
        return note + "\n現在までに知り得る事実:\n" + facts
    note = (
        "The image places the previous generation on the left and the current generation on the right. Describe their visible difference."
        if paired
        else "The image is the current generation. Describe only its visible physical features."
    )
    return note + "\nFacts available up to this generation:\n" + facts


def _vision_chat(
    *,
    model: str,
    language: str,
    request: dict[str, Any],
    images: list[str],
    settings: dict[str, Any],
) -> str:
    provider, model_id = provider_for_model(model, stage="vision", settings=settings, operation="okugaki")
    connection = vision_connection(provider, settings)
    check_vision_access(connection, model_id, settings=settings)
    if "invariant_prompt" in request:
        instruction = str(request["invariant_prompt"])
    else:
        instruction = _generation_instruction(language, request, paired=len(images) > 0 and bool(request.get("generation_index", 0)))
    cache_key = _vision_cache_key(
        provider=provider,
        model_id=model_id,
        base_url=str(connection["base_url"]),
        language=language,
        request=request,
        images=images,
        session={key: connection[key] for key in ("owner_id", "profile_id", "generation")}
        if provider == "chatgpt" else None,
    )

    def request_completion() -> str:
        return vision_text(
            connection, model_id, system=_system_prompt(language), text=instruction, images=images,
            temperature=0.35, max_tokens=260,
        )

    return _cached_vision_response(cache_key, request_completion)


def _invariant_prompt(language: str, invariants: dict[str, Any]) -> str:
    facts = json.dumps(invariants, ensure_ascii=False, sort_keys=True)
    if language == "en":
        return (
            "In one first-person paragraph, verbalize only the following mechanically computed invariants. "
            "Do not add causality, intent, evaluation, scores, or a story of progress. Facts:\n" + facts
        )
    return (
        "次の機械抽出された不変量だけを、一人称の短い結びとして言語化してください。"
        "因果、意図、評価、点数、進歩の物語を加えないでください。\n" + facts
    )


def evaluation_warnings(body: str, language: str) -> list[str]:
    return _core({"action": "colophon_warnings", "body": body, "language": language})["warnings"]


def _first_person(text: str, language: str) -> str:
    return _core({"action": "colophon_first_person", "text": text, "language": language})["text"]


def generate_okugaki(
    branch: dict[str, Any],
    *,
    model: str,
    language: str,
    settings: dict[str, Any],
    reader: Callable[..., str] | None = None,
    at: int,
) -> dict[str, Any]:
    fact_sheet = build_fact_sheet(branch)
    read = reader or _vision_chat
    observations: list[str] = []
    for index, node in enumerate(branch["nodes"]):
        request = build_generation_request(fact_sheet, index, observations)
        source_svgs: list[str] = []
        if index and branch["nodes"][index - 1].get("history", {}).get("svg"):
            source_svgs.append(branch["nodes"][index - 1]["history"]["svg"])
        if node.get("history", {}).get("svg"):
            source_svgs.append(node["history"]["svg"])
        thumbnail = _vision_thumbnail_data_url(source_svgs)
        observation = read(
            model=model,
            language=language,
            request=request,
            images=[thumbnail] if thumbnail else [],
            settings=settings,
        )
        observations.append(_first_person(observation, language))
    conclusion = _first_person(
        read(
            model=model,
            language=language,
            request={"invariant_prompt": _invariant_prompt(language, fact_sheet["invariants"])},
            images=[],
            settings=settings,
        ),
        language,
    )
    timezone_name = os.getenv("INKU_TIMEZONE", "Asia/Tokyo")
    date = datetime.fromtimestamp(at / 1000, tz=ZoneInfo(timezone_name)).date().isoformat()
    signature = f"読み手: {model} / {date}" if language == "ja" else f"Reader: {model} / {date}"
    body = "\n\n".join([*observations, conclusion, signature])
    return {
        "target_node_id": fact_sheet["target_node_id"],
        "branch_snapshot": fact_sheet["branch_snapshot"],
        "model": model,
        "at": at,
        "language": language,
        "body": body,
        "signature": signature,
        "warnings": evaluation_warnings(body, language),
        "fact_sheet": fact_sheet,
    }

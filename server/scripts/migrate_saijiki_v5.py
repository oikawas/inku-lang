"""Offline, one-shot v4 to v5 conversion. No provider or Server startup."""
import argparse
import shutil
import tempfile
from inku_server.persistence.saijiki_v5_plugins import plan_packages
from collections import Counter
import time
from sqlalchemy import create_engine
from inku_server.persistence.history_search_index import sync_ids
from hashlib import sha256
import json
from pathlib import Path
import sqlite3

import inku_render

DONE = "saijiki_v5_saved_records"


def encode(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()


def digest(data):
    return sha256(data if isinstance(data, bytes) else data.encode()).hexdigest()


def convert(db, row, doc):
    definitions = []
    if doc["macro_locks"]:
        for item in json.loads(row["fork_context_bytes"])["config"]["definitions"]:
            if isinstance(item["body"], str):
                key = item["body"]
                raw, = db.execute("SELECT text FROM saved_context_bodies WHERE owner_id=? AND sha256=?",
                                  (row["user_id"], key)).fetchone()
                if digest(raw) != key:
                    raise ValueError("invalid frozen definition")
                item = json.loads(raw)
            definitions.append(item)
    unit = dict(document=doc, definitions=definitions,
                composition_seed=int(row["composition_seed"] or 0) % (1 << 64),
                canvas_aspect_id=row["render_canvas_aspect_id"] or "square")
    result = json.loads(inku_render.pipeline_migrate_saijiki_v4(encode(unit)))
    answer = result.get("document") or {}
    if "migration" not in answer or answer["document"]["macro_locks"] != doc["macro_locks"]:
        raise ValueError((row["id"], answer.get("error", {}).get("code", "invalid migration")))
    return answer["document"], answer["migration"]


def move_laws(db, row, fork, moved):
    # Saved laws match whole sentences. Reuse the edits of the actual
    # document (including its angle seed); do not recompile isolated lines.
    original = fork["document"]
    lines = original["source"].splitlines()
    replacements = moved["source"].splitlines()
    if len(lines) != len(replacements):
        raise ValueError("migration changed line boundaries")
    by_line = {}
    for old, new in zip(lines, replacements):
        key = old.strip()
        if by_line.setdefault(key, new.strip()) != new.strip():
            by_line[key] = None  # never associate an ambiguous duplicate
    for layer in (fork.get("laws_layers") or {}).get("layers", []):
        layer["sentences"] = [by_line.get(text) or text for text in layer["sentences"]]
    basis = fork.get("laws_basis")
    if basis:
        # A child may retain the digest of a different source. Do not turn
        # that stale digest into an assertion that the child still matches.
        if basis["committed_digest"] == digest(original["source"]):
            basis["committed_digest"] = digest(moved["source"])
        if not (fork.get("placement_record") or {}).get("typed_laws"):
            composed, _ = convert(db, row, {**original, "source": basis["composed"]})
            basis["composed"] = composed["source"]


def plan(db):
    db.row_factory = sqlite3.Row
    unmatched = db.execute("""SELECT count(*) FROM variation_authority a WHERE NOT EXISTS
        (SELECT 1 FROM pipeline_history_links l WHERE l.owner_id=a.owner_id AND
        l.variation_id=a.variation_id AND l.revision=a.revision AND l.ddl_digest=a.ddl_digest)""").fetchone()[0]
    if unmatched:
        raise ValueError(f"{unmatched} unmatched authorities")
    for row in db.execute("""SELECT h.id,h.user_id,h.ddl,h.image_ddl,h.instruction_lang_resolved,
        h.composition_seed,h.render_canvas_aspect_id,l.fork_context_bytes,l.fork_context_digest,
        l.variation_id,l.revision,l.ddl_digest FROM history h LEFT JOIN pipeline_history_links l
        ON h.user_id=l.owner_id AND h.id=l.history_id ORDER BY h.rowid"""):
        source = row["ddl"] or ""
        blob = row["fork_context_bytes"]
        if not source.strip() and not blob and not row["image_ddl"]:
            continue
        lang = inku_render.pipeline_resolve_instruction_language(source, row["instruction_lang_resolved"] or "auto", "ja")
        doc = dict(source=source, language=lang, macro_locks=[], saijiki="inku.saijiki.v4")
        fork = json.loads(blob) if blob else None
        if fork:
            doc = fork["document"]
            if (digest(blob) != row["fork_context_digest"] or source != doc["source"]
                    or digest(source) != row["ddl_digest"] or fork["ddl_digest"] != row["ddl_digest"]):
                raise ValueError(f'inconsistent fork {row["id"]}')
        moved, meta = convert(db, row, doc)
        if fork:
            move_laws(db, row, fork, moved)
        image = row["image_ddl"]
        if image:
            obj = json.loads(image)
            if obj.get("before_review"):
                review, detail = convert(db, row, {**doc, "source": obj["before_review"]})
                obj["before_review"] = review["source"]
                meta["review"] = detail["class"]
                image = encode(obj).decode()
        yield row, moved, meta, image, fork


def apply_row(db, row, moved, meta, image, fork):
    key = row["user_id"], row["id"]
    source = moved["source"]
    sha = digest(source)
    db.execute("UPDATE history SET ddl=?,image_ddl=? WHERE user_id=? AND id=?",
               (source if row["ddl"] is not None else None, image, *key))
    if meta["class"] in ("U", "R") or meta.get("legacy_redraw"):
        raw = source.encode()
        meta["words"] = [raw[t["start_byte"]:t["end_byte"]].decode().split("」" if moved["language"] == "ja" else '" (')[0][1:]
                         for t in meta["targets"]]
        db.execute("INSERT INTO saijiki_v5_placement VALUES (?,?,?,?,?,0)",
                   (*key, sha, meta["class"], encode(meta)))
    if not row["fork_context_bytes"]:
        return
    fork.update(document=moved, ddl_digest=sha)
    blob = encode(fork)
    db.execute("""UPDATE pipeline_history_links SET ddl_digest=?,fork_context_bytes=?,
        fork_context_digest=? WHERE owner_id=? AND history_id=?""", (sha, blob, digest(blob), *key))
    match = row["user_id"], row["variation_id"], row["revision"], row["ddl_digest"]
    db.execute("""UPDATE variation_authority SET source=?, document_json=?, ddl_digest=?
        WHERE owner_id=? AND variation_id=? AND revision=? AND ddl_digest=?""",
               (source, encode(moved).decode(), sha, *match))
    db.execute("""UPDATE variation_authority_actions SET ddl_digest=?
        WHERE owner_id=? AND variation_id=? AND revision=? AND ddl_digest=?""", (sha, *match))


def run(path, backup=None, plugins=None):
    uri = path.resolve(strict=True).as_uri()
    engine = create_engine("sqlite://", creator=lambda: sqlite3.connect(
        uri + ("?mode=rw" if backup else "?mode=ro"), uri=True))
    with engine.begin() as connection:
        db = connection.connection.driver_connection
        if not backup:
            db.execute("PRAGMA query_only=ON")
        if db.execute("SELECT 1 FROM app_settings WHERE key=?", (DONE,)).fetchone():
            print("Already migrated")
            return
        changes = plan_packages(plugins) if plugins else {}
        for package in changes:
            print("plugin", package.parent.name)
        if backup and plugins:
            shutil.copytree(plugins, backup.with_suffix(".plugins"), symlinks=True)
        if backup:
            backup.touch(mode=0o600, exist_ok=False)
            db.execute("BEGIN IMMEDIATE")
            with sqlite3.connect(uri + "?mode=ro", uri=True) as src, sqlite3.connect(backup) as dst:
                src.backup(dst)
                if dst.execute("PRAGMA integrity_check").fetchone() != ("ok",):
                    raise ValueError("backup failed")
            db.execute("""CREATE TABLE saijiki_v5_placement(owner_id TEXT,history_id TEXT,
                ddl_digest TEXT,kind TEXT,detail BLOB,consumed INTEGER,PRIMARY KEY(owner_id,history_id))""")
        changed = []
        counts = Counter()
        review = Counter()
        for row, moved, meta, image, fork in plan(db):
            counts[meta["class"]] += 1
            if "review" in meta:
                review[meta["review"]] += 1
            if meta["class"] != "-" or "review" in meta:
                print(row["id"], meta["class"], meta["reason"] or "-", len((row["ddl"] or "").encode()),
                      len(moved["source"].encode()), meta.get("review", "-"))
            if backup:
                apply_row(db, row, moved, meta, image, fork)
                changed.append(row["id"])
        print("history", dict(counts), "before_review", dict(review))
        if backup:
            sync_ids(connection, changed)
            db.execute("DELETE FROM pipeline_candidate_executions")
            db.execute("INSERT INTO app_settings(key,value,at) VALUES(?,?,?)",
                       (DONE, json.dumps(counts), int(time.time() * 1000)))
            if db.execute("PRAGMA foreign_key_check").fetchone():
                raise ValueError("foreign key check failed")
            for package, payload in changes.items():
                with tempfile.NamedTemporaryFile(dir=package.parent, delete=False) as tmp:
                    tmp.write(payload)
                temp = Path(tmp.name)
                shutil.copymode(package, temp)
                temp.replace(package)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("database", type=Path)
    parser.add_argument("--apply", action="store_true")
    parser.add_argument("--backup", type=Path)
    parser.add_argument("--plugins", type=Path)
    args = parser.parse_args()
    if args.apply != bool(args.backup):
        parser.error("--apply and --backup must be used together")
    run(args.database, args.backup, args.plugins)

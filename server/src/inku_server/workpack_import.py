"""Validate portable work packs and apply the core's import plan atomically."""

import json
from uuid import NAMESPACE_URL, uuid5

from .persistence.schema import HistoryRow, LineageEdgeRow, LineageNodeRow, OkugakiRow
from .workpack_export import MAX_PACK, _EDGE_FIELDS, _HISTORY_FIELDS, _NODE_FIELDS
from .workpack_refinement import import_refinement

_MAX_LINE = 64 * 1024 * 1024
_MODELS = {"history": HistoryRow, "lineage_node": LineageNodeRow,
           "lineage_edge": LineageEdgeRow, "colophon": OkugakiRow}


def read_workpack(file):
    from inku_render import pipeline_workpack_read_line

    counts, entries, rows = None, [], {}
    total = 0
    line_number = 0
    while line := file.readline(_MAX_LINE + 2):
        line_number += 1
        total += len(line)
        if total > MAX_PACK:
            raise ValueError("Work pack exceeds 256 MiB")
        if line.endswith(b"\n"):
            line = line[:-1]
        checked = json.loads(pipeline_workpack_read_line(line, line_number))
        outcome = checked["outcome"]
        if outcome == "header":
            counts = checked["counts"]
        elif outcome == "record":
            kind, key = checked["kind"], checked["key"]
            entries.append({name: checked[name] for name in ("kind", "key", "identity")})
            rows[kind, key] = json.loads(line)
        elif outcome != "unknown_kind":
            raise ValueError(f"Invalid work pack at line {line_number}: {checked.get('code', 'invalid')}")
    if counts is None:
        raise ValueError("Work pack is missing its header")
    return counts, entries, rows


def _owners(session, model, ids):
    return dict(_by_ids(session.query(model.id, model.user_id), model.id, ids))


def _by_ids(query, column, ids):
    ids = list(ids)
    for start in range(0, len(ids), 500):
        yield from query.filter(column.in_(ids[start:start + 500]))


def _destination_ids(session, owner, entries):
    """Reserve portable IDs unless they collide with another account."""
    result = {}
    for kind, model in _MODELS.items():
        ids = {entry["key"] for entry in entries if entry["kind"] == kind}
        owners = _owners(session, model, ids)
        alternatives = {
            key: str(uuid5(NAMESPACE_URL, json.dumps(["inku.workpack", owner, kind, key])))
            for key in ids if owners.get(key) != owner
        }
        occupied = _owners(session, model, set(alternatives.values()))
        mapping = {
            key: alternative for key, alternative in alternatives.items()
            if key in owners or occupied.get(alternative) == owner
        }
        if ids.intersection(mapping.values()) or any(
            alternative in occupied and occupied[alternative] != owner for alternative in mapping.values()
        ):
            raise ValueError("Work pack IDs conflict with existing works")
        result[kind] = mapping
    return result


def _plan(session, owner, pack):
    from inku_render import pipeline_workpack_plan

    counts, entries, rows = pack
    maps = _destination_ids(session, owner, entries)
    works, nodes = maps["history"], maps["lineage_node"]
    records, destination_rows, known_editions = [], {}, set()
    for entry in entries:
        kind, key = entry["kind"], entry["key"]
        identity = dict(entry["identity"])
        row = dict(rows[kind, key])
        if kind in _MODELS:
            key = maps[kind].get(key, key)
            identity["id"] = row["id"] = key
        for field, (target, mapping) in {
            "node_id": ("lineage_node_id", nodes), "history_id": ("history_id", works),
            "parent": ("parent_node_id", nodes), "child": ("child_node_id", nodes),
            "target_node_id": ("target_node_id", nodes),
        }.items():
            if identity.get(field) in mapping:
                identity[field] = row[target] = mapping[identity[field]]
        if kind in ("annotation", "refinement"):
            key = identity["history_id"]
        if kind == "refinement" and identity["saijiki"] is not None:
            row["saijiki"] = identity["saijiki"]
            known_editions.add(key)
        if kind == "colophon" and nodes:
            snapshot = json.loads(row["branch_snapshot"])
            row["branch_snapshot"] = json.dumps([nodes.get(item, item) for item in snapshot], ensure_ascii=False)
        records.append({"kind": kind, "key": key, "identity": identity})
        destination_rows[kind, key] = row

    work_ids = [record["key"] for record in records if record["kind"] == "history"]
    node_ids = {record["key"] for record in records if record["kind"] == "lineage_node"}
    node_ids.update(record["identity"]["parent"] for record in records if record["kind"] == "lineage_edge")
    node_query = session.query(LineageNodeRow.id, LineageNodeRow.root_node_id).filter(LineageNodeRow.user_id == owner)
    roots = {node_id: root or node_id for node_id, root in _by_ids(node_query, LineageNodeRow.id, node_ids)}
    edge_query = session.query(LineageEdgeRow.child_node_id, LineageEdgeRow.parent_node_id)
    parents = dict(_by_ids(edge_query.filter(LineageEdgeRow.user_id == owner), LineageEdgeRow.child_node_id, roots))
    answer = json.loads(pipeline_workpack_plan(json.dumps({
        "action": "plan", "counts": counts, "records": records,
        "existing": {"works": [key for key, scope in _owners(session, HistoryRow, work_ids).items() if scope == owner],
                     "node_roots": roots, "parents": parents},
    }).encode()))
    if answer["outcome"] != "ok":
        raise ValueError(f"Invalid work pack: {answer.get('detail') or answer.get('code', 'invalid')}")
    answer["refinements"] = [key for key in answer["refinements"] if key in known_editions]
    return answer, destination_rows


def plan_workpack(session_factory, owner, pack):
    with session_factory() as session:
        plan, rows = _plan(session, owner, pack)
    return {
        "works": len(plan["works"]), "skipped": plan["skipped"], "nodes": len(plan["node_roots"]),
        **{key: len(plan[key]) for key in ("edges", "annotations", "colophons", "refinements")},
        "titles": [rows["history", key]["input"][:100] for key in plan["works"][:5]],
    }


def import_workpack(session_factory, owner, pack):
    with session_factory() as session, session.begin():
        session.connection().exec_driver_sql("BEGIN IMMEDIATE")
        plan, rows = _plan(session, owner, pack)
        annotations, refinements = set(plan["annotations"]), set(plan["refinements"])
        thumbs = []
        for key in plan["works"]:
            item = rows["history", key]
            work = HistoryRow(user_id=owner, **{name: item.get(name) for name in _HISTORY_FIELDS})
            work.elapsed_ms = item.get("elapsed_ms") or 0
            if work.render_wild is not None:
                work.render_wild = str(work.render_wild)
            if key in annotations:
                annotation = rows["annotation", key]
                work.note, work.for_revision = annotation["note"], annotation["for_revision"]
            session.add(work)
            if key in refinements:
                record = rows["refinement", key]
                work.catalog_mode = record["options"].get("catalog_mode")
                work.draw_route = record["options"].get("route")
                work.ui_lang = record["options"].get("ui_lang")
                if "image_ddl" in record:
                    work.image_ddl = json.dumps(record["image_ddl"], ensure_ascii=False)
                work.image_provenance = record.get("image_provenance")
                import_refinement(session, work, record)
            thumbs.append({"id": work.id, "svg": work.svg, "render_hash": work.render_hash})
        for key, root in plan["node_roots"].items():
            node = rows["lineage_node", key]
            values = {name: node.get(name) for name in _NODE_FIELDS}
            values["root_node_id"] = root
            session.add(LineageNodeRow(user_id=owner, **values))
        session.flush()
        for key in plan["edges"]:
            edge = rows["lineage_edge", key]
            session.add(LineageEdgeRow(user_id=owner, **{name: edge[name] for name in _EDGE_FIELDS}))
        for key in plan["colophons"]:
            colophon = dict(rows["colophon", key])
            colophon.pop("kind")
            colophon["branch_snapshot_json"] = colophon.pop("branch_snapshot")
            fields = ("id", "target_node_id", "branch_snapshot_json", "model", "at", "language", "body",
                      "warnings_json", "fact_sheet_json")
            session.add(OkugakiRow(user_id=owner, **{name: colophon[name] for name in fields}))
    return plan["works"], thumbs

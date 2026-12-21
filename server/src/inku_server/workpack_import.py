"""Validate portable work packs and apply the core's import plan atomically."""

import json
from uuid import NAMESPACE_URL, uuid5

from .language_support.registry import stored_instruction_lang
from .persistence.schema import HistoryRow, LineageEdgeRow, LineageNodeRow, OkugakiRow
from .workpack_export import MAX_PACK, _EDGE_FIELDS, _HISTORY_FIELDS, _NODE_FIELDS
from .workpack_saved_work import configured_render_defaults, import_work, save_migration
from .persistence.work_title import stored_title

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
    node_query = session.query(LineageNodeRow.id, LineageNodeRow.root_node_id, LineageNodeRow.state).filter(
        LineageNodeRow.user_id == owner)
    roots, tombstones = {}, []
    for node_id, root, state in _by_ids(node_query, LineageNodeRow.id, node_ids):
        roots[node_id] = root or node_id
        if state == "tombstone":
            tombstones.append(node_id)
    edge_query = session.query(LineageEdgeRow.child_node_id, LineageEdgeRow.parent_node_id)
    parents = dict(_by_ids(edge_query.filter(LineageEdgeRow.user_id == owner), LineageEdgeRow.child_node_id, roots))
    work_query = session.query(HistoryRow.id, HistoryRow.trashed).filter(HistoryRow.user_id == owner)
    existing_works, trashed = [], []
    for work_id, in_trash in _by_ids(work_query, HistoryRow.id, work_ids):
        existing_works.append(work_id)
        if in_trash:
            trashed.append(work_id)
    # A permanent deletion leaves the work's node as a tombstone under the same
    # ID; the core brings such a work back, and counts the trashed ones apart.
    answer = json.loads(pipeline_workpack_plan(json.dumps({
        "action": "plan", "counts": counts, "records": records,
        "existing": {"works": existing_works, "node_roots": roots, "parents": parents,
                     "tombstones": tombstones, "trashed": trashed},
    }).encode()))
    if answer["outcome"] != "ok":
        raise ValueError(f"Invalid work pack: {answer.get('detail') or answer.get('code', 'invalid')}")
    answer["refinements"] = [key for key in answer["refinements"] if key in known_editions]
    return answer, destination_rows


def plan_workpack(session_factory, owner, pack):
    with session_factory() as session:
        plan, rows = _plan(session, owner, pack)
    return {
        "works": len(plan["works"]), "skipped": plan["skipped"], "skipped_trashed": plan["skipped_trashed"],
        "nodes": len(plan["node_roots"]),
        **{key: len(plan[key]) for key in ("edges", "annotations", "colophons", "refinements")},
        "titles": [rows["history", key]["input"][:100] for key in plan["works"][:5]],
    }


def import_workpack(session_factory, owner, pack):
    render_defaults = configured_render_defaults()
    with session_factory() as session, session.begin():
        session.connection().exec_driver_sql("BEGIN IMMEDIATE")
        plan, rows = _plan(session, owner, pack)
        annotations, refinements = set(plan["annotations"]), set(plan["refinements"])
        thumbs = []
        for key in plan["works"]:
            item = rows["history", key]
            values = {name: item.get(name) for name in _HISTORY_FIELDS}
            values["instruction_lang_resolved"] = stored_instruction_lang(
                values.get("source_text"), values.get("instruction_lang_requested"),
                values.get("instruction_lang_resolved"),
            )
            work = HistoryRow(user_id=owner, **values)
            work.elapsed_ms = item.get("elapsed_ms") or 0
            # Another host's title is kept when the rule accepts it.
            work.title = stored_title(work.title)
            if work.render_wild is not None:
                work.render_wild = str(work.render_wild)
            if key in annotations:
                annotation = rows["annotation", key]
                work.note, work.for_revision = annotation["note"], annotation["for_revision"]
            session.add(work)
            if key in refinements:
                record = rows["refinement", key]
                import_work(session, work, item, record, render_defaults)
            if "migration_placement" in item:
                save_migration(session, work, item["migration_placement"])
            thumbs.append({"id": work.id, "svg": work.svg, "render_hash": work.render_hash})
        for key, root in plan["node_roots"].items():
            node = rows["lineage_node", key]
            values = {name: node.get(name) for name in _NODE_FIELDS}
            values["root_node_id"] = root
            # The core never names a live stored node, so a stored row here is a
            # tombstone, written back as the pack's live node.
            stored = session.get(LineageNodeRow, key)
            if stored is None:
                session.add(LineageNodeRow(user_id=owner, **values))
            else:
                for name, value in values.items():
                    setattr(stored, name, value)
        session.flush()
        for key in plan["edges"]:
            edge = rows["lineage_edge", key]
            session.add(LineageEdgeRow(user_id=owner, **{name: edge[name] for name in _EDGE_FIELDS}))
        # A permanent deletion emptied the metadata of the edges it touched; the
        # lineage itself stays as stored.
        for key in plan["restored_edges"]:
            edge = rows["lineage_edge", key]
            session.query(LineageEdgeRow).filter(
                LineageEdgeRow.user_id == owner,
                LineageEdgeRow.parent_node_id == edge["parent_node_id"],
                LineageEdgeRow.child_node_id == edge["child_node_id"],
            ).update({LineageEdgeRow.metadata_json: edge["metadata_json"]}, synchronize_session=False)
        fields = ("id", "target_node_id", "branch_snapshot_json", "model", "at", "language", "body",
                  "warnings_json", "fact_sheet_json")
        for key in plan["colophons"]:
            colophon = dict(rows["colophon", key])
            colophon.pop("kind")
            colophon["branch_snapshot_json"] = colophon.pop("branch_snapshot")
            values = {name: colophon[name] for name in fields}
            stored = session.get(OkugakiRow, key)
            if stored is None:
                session.add(OkugakiRow(user_id=owner, **values))
            elif stored.user_id == owner and stored.target_node_id == values["target_node_id"]:
                # A colophon kept on a revived tombstone is overwritten.
                for name, value in values.items():
                    setattr(stored, name, value)
            else:
                # The same ID on another node is a collision, as before: the
                # whole import fails and rolls back.
                raise ValueError("Work pack colophon IDs conflict with existing colophons")
    return plan["works"], thumbs

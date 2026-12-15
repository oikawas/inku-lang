"""Export the portable work-pack contract without rewriting stored artwork."""

from __future__ import annotations

import json
import time

from .persistence import access
from .persistence.migrations import MIGRATION_VERSION
from .persistence.workpack_history_fields import HISTORY_FIELDS as _HISTORY_FIELDS
from .persistence.schema import HistoryRow, LineageEdgeRow, LineageNodeRow, OkugakiRow, PipelineHistoryLinkRow
from .workpack_saved_work import export_refinement

MAX_PACK = 256 * 1024 * 1024

_NODE_FIELDS = ("id", "history_id", "state", "description_hash", "render_hash", "at", "deleted_at", "root_node_id")
_EDGE_FIELDS = ("id", "parent_node_id", "child_node_id", "derivation_kind", "metadata_json", "at")

# Optional history fields written only when a work has them, so a pack of
# works without them keeps its bytes (the process words since P9, 2026-12-06;
# the device and build that drew the work since 2026-12-07).
_OMITTED_WHEN_NULL = frozenset({"draw_route", "sketch_requested", "composition_requested", "kotei_requested",
                                "catalog_mode", "title", "render_platform", "render_build_number"})


def _encode_line(encode, request: dict) -> bytes | None:
    try:
        payload = json.dumps(request, ensure_ascii=False, allow_nan=False).encode("utf-8")
    except (ValueError, UnicodeError) as error:
        raise ValueError("Work pack contains an invalid value") from error
    result = encode(payload)
    if result["error"] is not None:
        error = json.loads(result["error"])
        if request["kind"] == "annotation" and error["outcome"] == "omit":
            return None
        if error.get("code") == "too_large":
            raise ValueError("A work pack line exceeds 64 MiB")
        raise ValueError("Work pack contains an invalid value")
    return result["line"]


class _Pack:
    """The pack's lines, written after room kept for the header.

    The header counts the lines, so it is known last. Building the lines and
    then `header + lines` held the whole pack twice (11-28 review D7); the
    header goes into the room in front instead.
    """

    def __init__(self) -> None:
        self.output = bytearray(_HEADER_ROOM)

    def add(self, line: bytes) -> None:
        if len(self.output) - _HEADER_ROOM + len(line) + 1 > MAX_PACK:
            raise ValueError("Work pack exceeds 256 MiB")
        self.output.extend(line)
        self.output.extend(b"\n")

    def finish(self, header: bytes) -> memoryview:
        body = len(self.output) - _HEADER_ROOM
        if len(header) + 1 + body > MAX_PACK:
            raise ValueError("Work pack exceeds 256 MiB")
        start = _HEADER_ROOM - len(header) - 1
        if start < 0:
            return memoryview(header + b"\n" + self.output[_HEADER_ROOM:])
        self.output[start:_HEADER_ROOM] = header + b"\n"
        return memoryview(self.output)[start:]


# The header is its counts, the producer and the format's names: well under this.
_HEADER_ROOM = 4096
# Works read at a time; a work holds its whole SVG.
_WORK_CHUNK = 50


def export_workpack(session_factory, actor: dict, ids: list[str], *, app_version: str, build: int) -> bytes:
    return bytes(export_workpack_view(session_factory, actor, ids, app_version=app_version, build=build))


def export_workpack_view(session_factory, actor: dict, ids: list[str], *, app_version: str, build: int) -> memoryview:
    """The pack, without copying it once more for the response.

    The works are read and written a few at a time, so their rows are not all
    held while the pack is built: a 105 MiB pack of production's works peaked
    at 517 MB before (11-28 review D7).

    Every row comes from one read transaction (12-11 review item 2). pysqlite
    opens no transaction for a SELECT, so each SELECT saw the latest commit: a
    title and its lineage time changed together in one commit reached the pack
    half old and half new, and a work trashed just before the bodies were read
    went out with `trashed: 1`. A deferred `BEGIN` reserves no write lock; the
    snapshot is taken at the first SELECT and released when the session closes,
    before the response is sent. This leans on WAL, which the canonical store
    always uses (`CANONICAL_SQLITE_PRAGMAS`): there a writer commits while the
    pack is read and only the checkpoint waits. Without WAL the open read would
    hold every writer back until `database is locked`.
    """
    from inku_render import pipeline_workpack_encode_line

    ids = list(dict.fromkeys(ids))
    if not ids:
        raise ValueError("No works selected")

    readable = access._readable_by(actor, HistoryRow.user_id, HistoryRow.id)
    with session_factory() as session:
        connection = session.connection()
        if connection.dialect.name == "sqlite" and not connection.connection.driver_connection.in_transaction:
            connection.exec_driver_sql("BEGIN")
        found = session.query(HistoryRow.id, HistoryRow.user_id, HistoryRow.lineage_node_id).filter(
            readable, HistoryRow.id.in_(ids), HistoryRow.trashed == 0,
        ).all()
        by_id = {row.id: row for row in found}
        if len(by_id) != len(ids):
            raise LookupError("One or more works are unavailable or in the trash")
        works = [by_id[item_id] for item_id in ids]
        from sqlalchemy import tuple_

        linked = {
            link.history_id: link
            for link in session.query(PipelineHistoryLinkRow).filter(tuple_(PipelineHistoryLinkRow.owner_id, PipelineHistoryLinkRow.history_id).in_(
                [(work.user_id, work.id) for work in works]
            ))
        }
        from .persistence.saved_context_bodies import bodies_for_links
        bodies_by_link = bodies_for_links(session, [(link.owner_id, link.history_id) for link in linked.values()])
        node_ids = list(dict.fromkeys(row.lineage_node_id for row in works if row.lineage_node_id))
        nodes_by_id = {row.id: row for row in session.query(LineageNodeRow).filter(LineageNodeRow.id.in_(node_ids)).all()}
        nodes = [nodes_by_id[node_id] for node_id in node_ids if node_id in nodes_by_id]
        node_ids = [node.id for node in nodes]
        edges = session.query(LineageEdgeRow).filter(
            LineageEdgeRow.child_node_id.in_(node_ids), LineageEdgeRow.parent_node_id.in_(node_ids)
        ).all()
        edge_by_child = {edge.child_node_id: edge for edge in edges}
        # A readable work does not itself grant access to another user's colophon.
        colophons = session.query(OkugakiRow).filter(
            OkugakiRow.target_node_id.in_(node_ids), access._readable_by(actor, OkugakiRow.user_id)
        ).order_by(OkugakiRow.at, OkugakiRow.id).all()
        kinds = ("history", "lineage_node", "lineage_edge", "annotation", "colophon", "refinement")
        counts = dict.fromkeys(kinds, 0)
        pack = _Pack()

        def write(kind: str, record: dict) -> None:
            line = _encode_line(pipeline_workpack_encode_line, {"kind": kind, "record": record})
            if line is not None:
                pack.add(line)
                counts[kind] += 1

        connection = session.connection()
        has_migrations = connection.exec_driver_sql(
            "SELECT 1 FROM sqlite_master WHERE type='table' AND name='saijiki_v5_placement'"
        ).first()
        annotations: list[dict] = []
        refinements: list[dict] = []
        for start in range(0, len(ids), _WORK_CHUNK):
            chunk = ids[start:start + _WORK_CHUNK]
            loaded = {row.id: row for row in session.query(HistoryRow).filter(readable, HistoryRow.id.in_(chunk))}
            for item_id in chunk:
                work = loaded[item_id]
                history = {name: getattr(work, name) for name in _HISTORY_FIELDS
                           if name not in _OMITTED_WHEN_NULL or getattr(work, name) is not None}
                if has_migrations:
                    info = connection.exec_driver_sql(
                        "SELECT detail,consumed FROM saijiki_v5_placement WHERE owner_id=? AND history_id=?",
                        (work.user_id, work.id),
                    ).first()
                    if info:
                        detail = json.loads(info.detail)
                        if detail.get("words") or detail.get("legacy_redraw"):
                            history["migration_placement"] = {
                                "words": detail["words"], "consumed": bool(info.consumed),
                                **({"legacy_redraw": True} if detail.get("legacy_redraw") else {}),
                            }
                write("history", history)
                annotations.append({"history_id": work.id, "note": work.note, "for_revision": work.for_revision})
                if (record := export_refinement(work, linked.get(work.id), bodies_by_link[(work.user_id, work.id)])) is not None:
                    refinements.append(record)
            for work in loaded.values():
                session.expunge(work)
            del loaded
        for row in nodes:
            write("lineage_node", {name: getattr(row, name) for name in _NODE_FIELDS})
        for node_id in node_ids:
            if node_id in edge_by_child:
                write("lineage_edge", {name: getattr(edge_by_child[node_id], name) for name in _EDGE_FIELDS})
        for record in annotations:
            write("annotation", record)
        # Sorted into their nodes once, each node's list keeping the SQL's
        # (at, id) order (12-11 review item 7: not every colophon per node).
        colophons_by_node: dict[str, list[OkugakiRow]] = {}
        for row in colophons:
            colophons_by_node.setdefault(row.target_node_id, []).append(row)
        for node_id in node_ids:
            for row in colophons_by_node.get(node_id, ()):
                write("colophon", {
                    "id": row.id, "target_node_id": row.target_node_id, "branch_snapshot": row.branch_snapshot_json,
                    "model": row.model, "at": row.at, "language": row.language, "body": row.body,
                    "warnings_json": row.warnings_json, "fact_sheet_json": row.fact_sheet_json})
        for record in refinements:
            write("refinement", record)
    if not counts["refinement"]:
        del counts["refinement"]
    header = _encode_line(pipeline_workpack_encode_line, {
        "kind": "header", "exported_at": int(time.time() * 1000), "counts": counts,
        "producer": {"host": "server", "app_version": app_version, "build": build, "schema_version": MIGRATION_VERSION},
    })
    assert header is not None
    return pack.finish(header)

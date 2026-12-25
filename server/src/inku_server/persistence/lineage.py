"""Persistence owner for lineage graph reads."""

from __future__ import annotations

import json
from collections.abc import Callable
from dataclasses import dataclass

from sqlalchemy import LargeBinary, func, or_, text
from sqlalchemy.orm import defer

from . import access
from .ancestry import max_generations_by_root
from .schema import HistoryRow, LineageEdgeRow, LineageNodeRow


def _attach_position_notation(session, nodes, histories) -> None:
    """Only hydrate the readable description links, in one batch for the graph."""
    from .variation_authority import history_notations

    items = {}
    for node in nodes:
        history = node.get("history")
        if history and (history.get("draw_options") or {}).get("route") == "read_and_draw":
            row = histories[history["id"]]
            items[row.user_id, row.id] = history["draw_options"]
    for key, mode in history_notations(session, list(items)).items():
        items[key]["placement"] = mode


def _lineage_window(focus: str, edges: list[dict], descendant_depth: int, node_limit: int, path_only: bool = False) -> dict:
    from ..saved_work import shipping_rule
    return shipping_rule({"action": "lineage_window", "focus": focus, "edges": edges,
                          "descendant_depth": descendant_depth, "node_limit": node_limit, "path_only": path_only})


@dataclass(frozen=True)
class HistoryIdentityLineageBackfill:
    """Repair legacy history identity fields and lineage roots."""

    session_factory: Callable[[], object]
    description_hash_fn: Callable[[str], str]
    uuid_fn: Callable[[], object]

    def backfill(self, session=None) -> None:
        if session is not None:
            self._backfill(session, owns_session=False)
            return
        with self.session_factory() as owned_session:
            self._backfill(owned_session, owns_session=True)

    def _backfill(self, session, *, owns_session: bool) -> None:
        rows = session.query(HistoryRow).filter(
            or_(
                HistoryRow.source_text.is_(None),
                HistoryRow.description_hash.is_(None),
                HistoryRow.lineage_node_id.is_(None),
            )
        ).all()
        changed = False
        for row in rows:
            source_text = row.source_text if row.source_text is not None else row.input
            if row.source_text is None:
                row.source_text = source_text
                changed = True
            expected_hash = self.description_hash_fn(source_text)
            if not row.description_hash:
                row.description_hash = expected_hash
                changed = True
            if not row.history_visibility:
                row.history_visibility = "normal"
                changed = True
            node = None
            if row.lineage_node_id:
                node = session.get(LineageNodeRow, row.lineage_node_id)
            if node is None:
                node = session.query(LineageNodeRow).filter(
                    LineageNodeRow.history_id == row.id
                ).first()
            if node is None and row.user_id:
                node = LineageNodeRow(
                    id=str(self.uuid_fn()),
                    user_id=row.user_id,
                    history_id=row.id,
                    state="active",
                    description_hash=row.description_hash,
                    render_hash=row.render_hash,
                    at=row.at,
                    root_node_id=None,
                )
                session.add(node)
                changed = True
            if node is not None and row.lineage_node_id != node.id:
                row.lineage_node_id = node.id
                changed = True
        session.flush()
        nodes = session.query(LineageNodeRow).all()
        parent_by_child = {
            edge.child_node_id: edge.parent_node_id
            for edge in session.query(LineageEdgeRow).all()
        }
        node_by_id = {node.id: node for node in nodes}

        def resolve_root(node_id: str) -> str:
            seen: set[str] = set()
            current = node_id
            while current in parent_by_child and current not in seen:
                seen.add(current)
                parent_id = parent_by_child[current]
                if parent_id not in node_by_id:
                    break
                current = parent_id
            return current

        for node in nodes:
            expected_root = resolve_root(node.id)
            if node.root_node_id != expected_root:
                node.root_node_id = expected_root
                changed = True
        if changed:
            if owns_session:
                session.commit()
            else:
                session.flush()


@dataclass(frozen=True)
class LineageStore:
    """Lineage operations with runtime-owned compatibility dependencies."""

    session_factory: Callable[[], object]
    actor_of_fn: Callable[[str], dict]
    row_to_dict_fn: Callable[[HistoryRow], dict]

    def _lineage_edge_to_dict(self, row: LineageEdgeRow) -> dict:
        try:
            metadata = json.loads(row.metadata_json or "{}")
        except json.JSONDecodeError:
            metadata = {}
        return {
            "id": row.id,
            "parent_node_id": row.parent_node_id,
            "child_node_id": row.child_node_id,
            "derivation_kind": row.derivation_kind,
            "metadata": metadata if isinstance(metadata, dict) else {},
            "at": row.at,
        }

    def _ancestor_edge_ids(self, session, actor: dict, focus_node_id: str, limit: int) -> list[str]:
        if limit <= 0:
            return []
        node_visible, params = access._readable_node_sql(actor)
        visible = f"child_node_id IN (SELECT n.id FROM lineage_nodes n WHERE {node_visible})"
        step_visible = f"edge.{visible}"
        return list(session.execute(
            text(
                f"""
            WITH RECURSIVE ancestor_edges(id, parent_node_id, child_node_id) AS (
                SELECT id, parent_node_id, child_node_id
                FROM lineage_edges
                WHERE {visible} AND child_node_id = :focus_node_id
                UNION
                SELECT edge.id, edge.parent_node_id, edge.child_node_id
                FROM lineage_edges edge
                JOIN ancestor_edges ancestor
                  ON edge.child_node_id = ancestor.parent_node_id
                WHERE {step_visible}
            )
            SELECT id FROM ancestor_edges LIMIT :limit
            """
            ),
            {**params, "focus_node_id": focus_node_id, "limit": limit},
        ).scalars())

    def _descendant_edge_ids(
        self,
        session,
        actor: dict,
        focus_node_id: str,
        depth: int,
        limit: int,
    ) -> list[str]:
        if depth <= 0 or limit <= 0:
            return []
        node_visible, params = access._readable_node_sql(actor)
        seed_visible = f"child_node_id IN (SELECT n.id FROM lineage_nodes n WHERE {node_visible})"
        step_visible = f"edge.{seed_visible}"
        return list(session.execute(
            text(
                f"""
            WITH RECURSIVE descendant_edges(id, parent_node_id, child_node_id, depth) AS (
                SELECT id, parent_node_id, child_node_id, 1
                FROM lineage_edges
                WHERE {seed_visible} AND parent_node_id = :focus_node_id
                UNION ALL
                SELECT edge.id, edge.parent_node_id, edge.child_node_id, descendant.depth + 1
                FROM lineage_edges edge
                JOIN descendant_edges descendant
                  ON edge.parent_node_id = descendant.child_node_id
                WHERE {step_visible} AND descendant.depth < :depth
            )
            SELECT id
            FROM descendant_edges
            ORDER BY depth ASC, id ASC
            LIMIT :limit
            """
            ),
            {
                **params,
                "focus_node_id": focus_node_id,
                "depth": depth,
                "limit": limit,
            },
        ).scalars())

    def _lineage_node_payload(
        self,
        node: LineageNodeRow,
        readable: bool,
        child_counts: dict,
        history_by_id: dict,
        generations: dict,
        svg_bytes_by_id: dict | None = None,
        *,
        max_by_root: dict | None = None,
    ) -> dict:
        """One node as the lineage answer carries it.

        Three states, told apart by `redacted`, because "gone" and "not yours" mean
        different things to whoever is looking: a deleted parent is never coming
        back, an unreadable one comes back the moment its owner says so. Rendered
        the same way -- dashed card, dashed arrow -- but labelled differently, so
        nobody stops asking.

        A redacted node withholds one thing a tombstone does not: `child_count`. How
        many times somebody else's work has been derived from is itself information
        about that work, and a tombstone has no owner left to keep it from.
        """
        payload = {
            "id": node.id,
            "state": node.state,
            "at": node.at,
            "deleted_at": node.deleted_at,
        }
        if node.state == "tombstone":
            payload["redacted"] = "deleted"
            payload["child_count"] = int(child_counts.get(node.id, 0))
            return payload
        if not readable:
            payload["redacted"] = "not_permitted"
            return payload
        payload["redacted"] = None
        payload["child_count"] = int(child_counts.get(node.id, 0))
        payload["description_hash"] = node.description_hash
        payload["render_hash"] = node.render_hash
        history = history_by_id.get(node.history_id or "")
        if history is not None:
            if svg_bytes_by_id is None:
                payload["history"] = self.row_to_dict_fn(history)
            else:
                payload["history"] = self.row_to_dict_fn(
                    history, include_svg=False, svg_bytes=svg_bytes_by_id.get(history.id, 0)
                )
            payload["history"]["lineage_generation"] = generations.get(node.id)
            if max_by_root is not None:
                payload["history"]["lineage_max_generation"] = max_by_root.get(node.root_node_id or node.id)
        return payload

    def _lineage_generations(self, session, actor: dict, node_ids: list[str]) -> dict[str, int]:
        """Compute generations (root=1, +1 per primary-parent edge) for the nodes.

        This has the same semantics as the history-list side
        (`_rows_to_dicts_with_lineage`). `lineage_generation` is calculated rather
        than stored in a database column, so this remains its single source of truth
        when it is included in lineage responses.
        """
        from .ancestry import ancestors, generations
        _, edges, readable = ancestors(session, node_ids, actor)
        return generations(node_ids, edges, readable)

    def get_lineage(
        self,
        user_id: str,
        focus_node_id: str,
        descendant_depth: int = 2,
        node_limit: int = 200,
        include_svg: bool = True,
    ) -> dict | None:
        descendant_depth = max(0, min(descendant_depth, 200))
        node_limit = max(1, min(node_limit, 200))
        actor = self.actor_of_fn(user_id)
        with self.session_factory() as session:
            focus = session.query(LineageNodeRow).filter(
                LineageNodeRow.id == focus_node_id,
                access._readable_node(actor),
            ).first()
            if focus is None:
                return None

            readable_edges = session.query(LineageEdgeRow).filter(access._readable_edge(actor)).all()
            window = _lineage_window(focus.id, [
                {"id": edge.id, "parent": edge.parent_node_id, "child": edge.child_node_id}
                for edge in readable_edges
            ], descendant_depth, node_limit)
            selected_edge_ids = {edge["id"] for edge in window["edges"]}
            selected_edges = [edge for edge in readable_edges if edge.id in selected_edge_ids]
            edges = {edge.id: edge for edge in selected_edges}
            node_ids = {focus.id}
            for edge in selected_edges:
                node_ids.add(edge.parent_node_id)
                node_ids.add(edge.child_node_id)

            # Every node an edge reaches, readable or not. A lineage may now cross
            # owners, so dropping the ones the caller cannot read would cut the chain
            # and the child would appear to have no parent at all. They come back
            # redacted instead -- present, connected, empty.
            nodes = session.query(LineageNodeRow).filter(LineageNodeRow.id.in_(node_ids)).all()
            readable_ids = {
                node_id for node_id, in
                session.query(LineageNodeRow.id).filter(
                    access._readable_node(actor), LineageNodeRow.id.in_(node_ids)
                )
            }
            history_ids = [node.history_id for node in nodes if node.history_id and node.id in readable_ids]
            histories = session.query(HistoryRow).filter(
                access._readable_by(actor, HistoryRow.user_id, HistoryRow.id),
                HistoryRow.id.in_(history_ids),
            )
            svg_bytes_by_id: dict[str, int] | None = None
            if include_svg:
                history_by_id = {row.id: row for row in histories.all()}
            else:
                # The panel draws its cards from thumbnails and the canvas reads
                # the one SVG it opens: a lineage of 24 works sent 12 MB of SVG
                # and took about a second on production.
                projected = histories.options(defer(HistoryRow.svg)).add_columns(
                    func.length(func.cast(HistoryRow.svg, LargeBinary)).label("svg_bytes")
                ).all()
                history_by_id = {row.id: row for row, _svg_bytes in projected}
                svg_bytes_by_id = {row.id: int(svg_bytes or 0) for row, svg_bytes in projected}
            child_counts = dict(
                session.query(LineageEdgeRow.parent_node_id, func.count(LineageEdgeRow.id))
                .filter(
                    access._readable_edge(actor),
                    LineageEdgeRow.parent_node_id.in_(node_ids),
                )
                .group_by(LineageEdgeRow.parent_node_id)
                .all()
            )
            generations = self._lineage_generations(session, actor, sorted(readable_ids))
            max_by_root = max_generations_by_root(session, (node for node in nodes if node.id in readable_ids), actor)
            node_payloads = [
                self._lineage_node_payload(
                    node, node.id in readable_ids, child_counts, history_by_id, generations, svg_bytes_by_id,
                    max_by_root=max_by_root,
                )
                for node in nodes
            ]
            _attach_position_notation(session, node_payloads, history_by_id)
            for payload in node_payloads:
                work = history_by_id.get((payload.get("history") or {}).get("id"))
                if work is not None and work.user_id != actor["id"]:
                    payload["history"]["shared"] = True  # as the listing marks another's work
            return {
                "focus_node_id": focus.id,
                "truncated": window["truncated"],
                "nodes": sorted(node_payloads, key=lambda item: (item["at"], item["id"])),
                "edges": [
                    self._lineage_edge_to_dict(edge)
                    for edge in sorted(edges.values(), key=lambda item: (item.at, item.id))
                ],
            }

    def get_lineage_branch(self, user_id: str, target_node_id: str) -> dict | None:
        """Return the single primary-parent path from root through target."""
        actor = self.actor_of_fn(user_id)
        with self.session_factory() as session:
            target = session.query(LineageNodeRow).filter(
                LineageNodeRow.id == target_node_id,
                access._readable_node(actor),
            ).first()
            if target is None:
                return None
            readable_edges = session.query(LineageEdgeRow).filter(access._readable_edge(actor)).all()
            window = _lineage_window(target.id, [
                {"id": edge.id, "parent": edge.parent_node_id, "child": edge.child_node_id}
                for edge in readable_edges
            ], 0, 200, path_only=True)
            edge_by_id = {edge.id: edge for edge in readable_edges}
            edges_by_child = {edge_by_id[edge["id"]].child_node_id: edge_by_id[edge["id"]] for edge in window["edges"]}
            edges = [edges_by_child[node_id] for node_id in window["nodes"][1:] if node_id in edges_by_child]
            node_by_id = {node.id: node for node in session.query(LineageNodeRow).filter(LineageNodeRow.id.in_(window["nodes"])).all()}
            nodes = [node_by_id[node_id] for node_id in window["nodes"] if node_id in node_by_id]
            node_ids = [node.id for node in nodes]
            readable_ids = {
                node_id for node_id, in
                session.query(LineageNodeRow.id).filter(
                    access._readable_node(actor), LineageNodeRow.id.in_(node_ids)
                )
            }
            history_ids = [node.history_id for node in nodes if node.history_id and node.id in readable_ids]
            histories = {
                row.id: row
                for row in session.query(HistoryRow).filter(
                    access._readable_by(actor, HistoryRow.user_id, HistoryRow.id),
                    HistoryRow.id.in_(history_ids),
                ).all()
            } if history_ids else {}
            child_counts = dict(
                session.query(LineageEdgeRow.parent_node_id, func.count(LineageEdgeRow.id))
                .filter(
                    access._readable_edge(actor),
                    LineageEdgeRow.parent_node_id.in_(node_ids),
                )
                .group_by(LineageEdgeRow.parent_node_id)
                .all()
            )
            generations = self._lineage_generations(session, actor, sorted(readable_ids))
            max_by_root = max_generations_by_root(session, (node for node in nodes if node.id in readable_ids), actor)
            payload_nodes = [
                self._lineage_node_payload(
                    node, node.id in readable_ids, child_counts, histories, generations, max_by_root=max_by_root
                )
                for node in nodes
            ]
            _attach_position_notation(session, payload_nodes, histories)
            return {
                "target_node_id": target.id,
                "truncated": window["truncated"],
                "nodes": payload_nodes,
                "edges": [self._lineage_edge_to_dict(edge) for edge in edges],
            }

    def lineage_node_readable(self, user_id: str, node_id: str) -> bool:
        """Whether the caller may read this one lineage node.

        The colophon list asks only this; building the whole branch for it read
        every work on the path with its SVG and threw it away (11-28 review D1).
        """
        actor = self.actor_of_fn(user_id)
        with self.session_factory() as session:
            return session.query(LineageNodeRow.id).filter(
                LineageNodeRow.id == node_id,
                access._readable_node(actor),
            ).first() is not None

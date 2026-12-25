"""Which works are held by their DDL rather than by their description.

A work whose DDL was edited no longer follows its description: drawing it again
from the description would throw the edits away. Such a work is
"description-locked". It is locked when

- its authoring variation is DDL-authoritative, or
- it carries the input record of a work written from an image, or
- it was made by a DDL edit (`ddl_edit`, which also covers works saved before
  the pipeline kept an authority), or
- its things were moved by hand (a `layout_change` whose edge keeps the
  `moves`), which a child of a work without a saved context records only there,
  or
- it was derived from a locked work by an operation that keeps the parent's DDL
  (touch, color, layout, variation, replay and the like).

A work derived by reading the description again is not locked: that is where
the lineage went back to the words. The kinds below are those readings.

A `replay` is judged by its DDL, not by its kind or its variation. The Describe
tab saved an unchanged description drawn again as a replay, though it read the
words again: a replay whose DDL differs from its parent's is such a reading.
One whose DDL is the parent's is the parent's DDL drawn again; drawing from DDL
starts a DDL-authoritative variation, but no edit was made, so it is held
exactly when its parent is.

A permanent deletion takes what the walk reads of a work: its authority, its
record and its DDL. The nearest works left below it that the walk would then
answer otherwise keep the answer on their own edge (`keep_holds_below`), and
the walk reads it there while the edge's parent is deleted.
"""

from __future__ import annotations

import json
from collections.abc import Callable, Iterable
from itertools import batched
from sqlalchemy import tuple_

from .composition_rules import ask, kinds_with
from .ddl_source import LEGACY_EXPANDED_ORIGIN
from .schema import HistoryRow, LineageEdgeRow, LineageNodeRow, PipelineHistoryLinkRow, VariationAuthorityRow

# Derivations that draw from the description again. A child made this way
# follows its words, whatever its parent was.
DESCRIPTION_READING_KINDS = kinds_with("reads_description")

# A statement holds a limited number of variables; a permanent deletion can
# leave thousands of works below it.
_AT_ONCE = 500


def _rows_in(query, column, values: Iterable) -> list:
    """The query's rows whose `column` is one of `values`, asked a few hundred at a time."""
    return [row for some in batched(values, _AT_ONCE) for row in query.filter(column.in_(some)).all()]


def moves_by_hand(edge) -> list | None:
    """The things moved by hand that made the edge's child (`/grab/save`, and the
    phones' grab), or None when it was not made so."""
    text = edge.metadata_json or ""
    if edge.derivation_kind != "layout_change" or '"moves"' not in text:
        return None
    try:
        moves = json.loads(text).get("moves")
    except (ValueError, AttributeError):
        return None
    made = isinstance(moves, list) and any(
        isinstance(move, dict) and "dx" in move and "dy" in move for move in moves)
    return moves if made else None


def _kept_hold(edge) -> bool | None:
    """Whether the edge's child was held when its parent was deleted, when the deletion kept that."""
    text = edge.metadata_json or ""
    if '"description_locked"' not in text:
        return None
    try:
        kept = json.loads(text).get("description_locked")
    except (ValueError, AttributeError):
        return None
    return kept if isinstance(kept, bool) else None


def keep_holds_below(session, node_ids: Iterable[str]) -> Callable[[], None]:
    """Read which works below the nodes are held, before their works are deleted for good.

    The answer is called after the nodes' works are taken from the lineage, in
    the same transaction: it writes, on the edge of each nearest work that is
    left, whether that work was held, where the lineage no longer tells it."""
    gone, above, heirs = set(node_ids), set(node_ids), {}
    while above:
        below = _rows_in(session.query(LineageEdgeRow, LineageNodeRow.history_id).join(
            LineageNodeRow, LineageNodeRow.id == LineageEdgeRow.child_node_id,
        ), LineageEdgeRow.parent_node_id, above)
        above = set()
        for edge, history_id in below:
            if edge.child_node_id in gone:
                continue
            if history_id:
                heirs[history_id] = edge
            else:  # Deleted earlier: the works below it still read through it.
                gone.add(edge.child_node_id)
                above.add(edge.child_node_id)

    def held_now() -> set[str]:
        return {held for some in batched(heirs, _AT_ONCE) for held in locked_history_ids(session, some)}

    held = held_now()

    def keep() -> None:
        session.flush()
        for history_id in held ^ held_now():
            edge = heirs[history_id]
            edge.metadata_json = json.dumps(
                {**json.loads(edge.metadata_json or "{}"), "description_locked": history_id in held},
                ensure_ascii=False, sort_keys=True, separators=(",", ":"))

    return keep


def replay_ddls(session, ancestry) -> dict[str, str]:
    """The DDL, spacing aside, of each work on either end of a `replay` edge in
    `ancestry`: what tells a replay of the same DDL from a reading."""
    nodes, edges, _ = ancestry
    ends = {node for child, edge in edges.items() if edge.derivation_kind == "replay"
            for node in (child, edge.parent_node_id)}
    return _ddl_of_histories(session, [nodes[node].history_id for node in ends if node in nodes])


def locked_history_ids(session, history_ids: Iterable[str], *, ancestry=None, links=None, ddls=None) -> set[str]:
    """The subset of `history_ids` that is description-locked.

    `ddls` is `replay_ddls(session, ancestry)` when the caller has read it."""
    starts = [history_id for history_id in dict.fromkeys(history_ids) if history_id]
    if not starts:
        return set()
    node_of_history: dict[str, str] = {}
    history_of_node: dict[str, str | None] = {}
    for node in session.query(LineageNodeRow).filter(LineageNodeRow.history_id.in_(starts)).all():
        node_of_history[node.history_id] = node.id
        history_of_node[node.id] = node.history_id
    if ancestry is None:
        from .ancestry import ancestors
        ancestry = ancestors(session, list(node_of_history.values()))
    nodes, edges, _ = ancestry
    history_of_node.update({node.id: node.history_id for node in nodes.values()})
    kept = {child: _kept_hold(edge) for child, edge in edges.items() if not history_of_node.get(edge.parent_node_id)}
    # A work that was not held when its parent was deleted has nothing above it to read.
    edge_of_child = {child: (edge.parent_node_id, edge.derivation_kind) for child, edge in edges.items()
                     if kept.get(child) is not False}
    histories = list({*starts, *(history for history in history_of_node.values() if history)})
    if links is None:
        pairs = {(node.user_id, node.history_id) for node in nodes.values() if node.user_id and node.history_id}
        pairs.update((owner, history_id) for history_id, owner in _rows_in(
            session.query(HistoryRow.id, HistoryRow.user_id), HistoryRow.id, histories) if owner)
        links = _rows_in(session.query(PipelineHistoryLinkRow),
                         tuple_(PipelineHistoryLinkRow.owner_id, PipelineHistoryLinkRow.history_id), pairs)
    ddl_authoritative = (_ddl_authoritative_histories(session, histories, links=links) | {
        history_of_node[child] for child, edge in edges.items()
        if history_of_node.get(child) and (kept.get(child) or moves_by_hand(edge))
    }) - {history_of_node.get(child) for child, hold in kept.items() if hold is False}
    ddl_of_history = ddls if ddls is not None else _ddl_of_histories(session, [
        history_of_node.get(node) for node in {
            node for child, (parent, kind) in edge_of_child.items() if kind == "replay" for node in (child, parent)
        }
    ])

    request = {
        "action": "description_lock",
        "complete": True,
        "starts": [
            {"history_id": history_id, "node_id": node_of_history.get(history_id),
             "variation_authority": "ddl_authoritative" if history_id in ddl_authoritative else None}
            for history_id in starts
        ],
        "nodes": [
            {"node_id": node_id, "history_id": history_id,
             "parent_node_id": edge_of_child[node_id][0] if node_id in edge_of_child else None,
             "derivation_kind": edge_of_child[node_id][1] if node_id in edge_of_child else None,
             "ddl": ddl_of_history.get(history_id or ""),
             "variation_authority": "ddl_authoritative" if history_id in ddl_authoritative else None}
            for node_id, history_id in history_of_node.items()
        ],
    }
    answers = ask(request)["locked"]
    return {history_id for history_id, value in answers.items() if value is True}


def _ddl_of_histories(session, history_ids: list[str | None]) -> dict[str, str]:
    """Each work's DDL, spacing aside, for telling a replay from a reading."""
    wanted = [history_id for history_id in history_ids if history_id]
    if not wanted:
        return {}
    rows = _rows_in(session.query(HistoryRow.id, HistoryRow.ddl, HistoryRow.ddl_source_origin), HistoryRow.id, wanted)
    # A transferred expanded text says nothing about the historical input DDL.
    return {
        row.id: " ".join(row.ddl.split()) for row in rows
        if row.ddl and row.ddl_source_origin != LEGACY_EXPANDED_ORIGIN
    }


def _ddl_authoritative_histories(session, history_ids: list[str], *, links) -> set[str]:
    if not history_ids:
        return set()
    # An exported image work can be imported without its pipeline sidecars.
    # Its input record still says that its DDL, not prose, defines the work.
    image_histories = {
        history_id for history_id, in _rows_in(
            session.query(HistoryRow.id).filter(HistoryRow.image_ddl.is_not(None)), HistoryRow.id, history_ids)
    }
    if not links:
        return image_histories
    variations = {
        (owner, variation): authority
        for owner, variation, authority in _rows_in(
            session.query(VariationAuthorityRow.owner_id, VariationAuthorityRow.variation_id, VariationAuthorityRow.authority),
            tuple_(VariationAuthorityRow.owner_id, VariationAuthorityRow.variation_id),
            {(link.owner_id, link.variation_id) for link in links})
    }
    return image_histories | {
        link.history_id for link in links
        if variations.get((link.owner_id, link.variation_id)) == "ddl_authoritative"
    }


def node_is_locked(session, node_id: str) -> bool:
    """Whether the work at a lineage node is description-locked."""
    node = session.query(LineageNodeRow).filter(LineageNodeRow.id == node_id).first()
    if node is None or not node.history_id:
        return False
    return node.history_id in locked_history_ids(session, [node.history_id])

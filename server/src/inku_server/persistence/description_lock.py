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
"""

from __future__ import annotations

import json
from collections.abc import Iterable
from sqlalchemy import tuple_

from .composition_rules import ask, kinds_with
from .ddl_source import LEGACY_EXPANDED_ORIGIN
from .schema import HistoryRow, LineageNodeRow, PipelineHistoryLinkRow, VariationAuthorityRow

# Derivations that draw from the description again. A child made this way
# follows its words, whatever its parent was.
DESCRIPTION_READING_KINDS = kinds_with("reads_description")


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
    edge_of_child = {child: (edge.parent_node_id, edge.derivation_kind) for child, edge in edges.items()}
    histories = list({*starts, *(history for history in history_of_node.values() if history)})
    if links is None:
        pairs = {(node.user_id, node.history_id) for node in nodes.values() if node.user_id and node.history_id}
        pairs.update((owner, history_id) for history_id, owner in session.query(HistoryRow.id, HistoryRow.user_id)
                     .filter(HistoryRow.id.in_(histories)).all() if owner)
        links = session.query(PipelineHistoryLinkRow).filter(
            tuple_(PipelineHistoryLinkRow.owner_id, PipelineHistoryLinkRow.history_id).in_(pairs)).all() if pairs else []
    ddl_authoritative = _ddl_authoritative_histories(session, histories, links=links) | {
        history_of_node[child] for child, edge in edges.items()
        if history_of_node.get(child) and moves_by_hand(edge)}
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
    rows = session.query(
        HistoryRow.id, HistoryRow.ddl, HistoryRow.ddl_source_origin,
    ).filter(HistoryRow.id.in_(wanted)).all()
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
        history_id for history_id, in session.query(HistoryRow.id).filter(
            HistoryRow.id.in_(history_ids), HistoryRow.image_ddl.is_not(None),
        ).all()
    }
    if not links:
        return image_histories
    variations = {
        (owner, variation): authority
        for owner, variation, authority in session.query(VariationAuthorityRow.owner_id, VariationAuthorityRow.variation_id,
                                                          VariationAuthorityRow.authority).filter(
            tuple_(VariationAuthorityRow.owner_id, VariationAuthorityRow.variation_id).in_(
                {(link.owner_id, link.variation_id) for link in links})
        ).all()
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

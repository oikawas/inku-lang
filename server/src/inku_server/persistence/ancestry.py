"""Shared ancestor traversal for history and lineage projections."""

import json

from sqlalchemy import and_, literal, or_, select

from . import access
from .schema import LineageEdgeRow, LineageNodeRow


def ancestors(session, node_ids, actor=None):
    if not node_ids:
        return {}, {}, set()
    path = select(LineageNodeRow.id.label("id")).where(LineageNodeRow.id.in_(node_ids)).cte("ancestors", recursive=True)
    path = path.union(select(LineageEdgeRow.parent_node_id).join(path, LineageEdgeRow.child_node_id == path.c.id))
    visible = literal(True) if actor is None else access._readable_edge(actor)
    rows = (session.query(LineageNodeRow, LineageEdgeRow, visible.label("readable"))
            .outerjoin(LineageEdgeRow, LineageEdgeRow.child_node_id == LineageNodeRow.id)
            .filter(LineageNodeRow.id.in_(select(path.c.id))).all())
    nodes = {node.id: node for node, _, _ in rows}
    edges = {edge.child_node_id: edge for _, edge, _ in rows if edge is not None}
    readable = {edge.id for _, edge, allowed in rows if edge is not None and allowed}
    return nodes, edges, readable


def _count_generations(node_ids, edges, *, trees=None):
    from inku_render import pipeline_lineage_generations

    payload = {
        "action": "generations",
        "nodes": list(node_ids),
        "edges": [{"child": child, "parent": edge.parent_node_id} for child, edge in edges],
    }
    if trees is not None:
        payload["trees"] = [{"root": root, "nodes": members} for root, members in trees.items()]
    reply = json.loads(pipeline_lineage_generations(json.dumps(payload).encode("utf-8")))
    if reply["outcome"] != "ok":
        raise RuntimeError(f"Core refused lineage generations: {reply['code']} ({reply['reason']})")
    return reply


def generations(node_ids, edges, readable):
    readable_edges = ((child, edge) for child, edge in edges.items() if edge.id in readable)
    return _count_generations(node_ids, readable_edges)["generations"]


def max_generations_by_root(session, nodes, actor=None):
    """Read each requested tree once, in one query for the whole projection."""
    roots = {node.root_node_id or node.id for node in nodes}
    if not roots:
        return {}
    query = (
        session.query(LineageNodeRow.id, LineageNodeRow.root_node_id, LineageEdgeRow)
        .outerjoin(LineageEdgeRow, LineageEdgeRow.child_node_id == LineageNodeRow.id)
        .filter(or_(
            LineageNodeRow.root_node_id.in_(roots),
            and_(LineageNodeRow.root_node_id.is_(None), LineageNodeRow.id.in_(roots)),
        ))
    )
    if actor is not None:
        query = query.filter(access._readable_node(actor))
    rows = query.all()
    # The table enforces exactly one primary parent per child. Edges of
    # unreadable children are absent, as in the ordinary generation count.
    edges = ((node_id, edge) for node_id, _, edge in rows if edge is not None)
    trees = {}
    for node_id, root_id, _ in rows:
        trees.setdefault(root_id or node_id, []).append(node_id)
    return _count_generations((node_id for node_id, _, _ in rows), edges, trees=trees)["max_generations"]

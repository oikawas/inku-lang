//! Select the path to a focus and its bounded descendants, independent of storage.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

#[derive(Deserialize)]
struct Request {
    focus: String,
    edges: Vec<Edge>,
    descendant_depth: i64,
    node_limit: i64,
    path_only: bool,
}

#[derive(Deserialize, Serialize)]
struct Edge {
    id: String,
    parent: String,
    child: String,
}

pub(crate) fn answer(request: &Map<String, Value>) -> Result<Value, &'static str> {
    let request: Request = serde_json::from_value(Value::Object(request.clone()))
        .map_err(|_| "lineage_window request")?;
    if request.focus.is_empty() {
        return Err("empty focus");
    }
    let mut by_child = HashMap::new();
    let mut by_parent: HashMap<&str, Vec<&Edge>> = HashMap::new();
    let mut edge_ids = HashSet::new();
    for edge in &request.edges {
        if edge.id.is_empty()
            || edge.parent.is_empty()
            || edge.child.is_empty()
            || !edge_ids.insert(edge.id.as_str())
            || by_child.insert(edge.child.as_str(), edge).is_some()
        {
            return Err("invalid lineage edges");
        }
        by_parent.entry(&edge.parent).or_default().push(edge);
    }
    let depth = request.descendant_depth.clamp(0, 200) as usize;
    let limit = request.node_limit.clamp(1, 200) as usize;
    let mut selected = HashSet::from([request.focus.as_str()]);
    let mut ancestors = vec![request.focus.as_str()];
    let mut edges = Vec::new();
    let mut current = request.focus.as_str();
    let mut truncated = false;
    while let Some(edge) = by_child.get(current) {
        if selected.contains(edge.parent.as_str()) {
            break;
        }
        if !request.path_only && selected.len() >= limit {
            truncated = true;
            break;
        }
        edges.push(*edge);
        current = &edge.parent;
        selected.insert(current);
        ancestors.push(current);
    }
    if !request.path_only {
        let mut frontier = vec![request.focus.as_str()];
        for level in 0..depth {
            let mut candidates: Vec<&Edge> = frontier
                .iter()
                .flat_map(|parent| by_parent.get(parent).into_iter().flatten().copied())
                .collect();
            candidates.sort_unstable_by(|a, b| a.id.cmp(&b.id));
            let mut next = Vec::new();
            for edge in candidates {
                if selected.contains(edge.child.as_str()) {
                    continue;
                }
                if selected.len() >= limit {
                    truncated = true;
                    break;
                }
                edges.push(edge);
                selected.insert(&edge.child);
                next.push(edge.child.as_str());
            }
            frontier = next;
            if frontier.is_empty() {
                break;
            }
            if level + 1 == depth
                && frontier
                    .iter()
                    .any(|id| by_parent.get(id).is_some_and(|edges| !edges.is_empty()))
            {
                truncated = true;
            }
        }
    }
    let nodes = if request.path_only {
        ancestors.into_iter().rev().collect::<Vec<_>>()
    } else {
        let mut nodes = selected.into_iter().collect::<Vec<_>>();
        nodes.sort_unstable();
        nodes
    };
    edges.sort_unstable_by(|a, b| a.id.cmp(&b.id));
    Ok(
        json!({"outcome": "ok", "nodes": nodes, "edges": edges, "truncated": truncated,
        "descendant_depth": depth, "node_limit": limit, "path_only": request.path_only}),
    )
}

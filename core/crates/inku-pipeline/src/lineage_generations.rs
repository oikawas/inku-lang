//! Generation counts for an ordered set of works and their primary parent edges.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
enum Request {
    Generations {
        nodes: Vec<String>,
        edges: Vec<Edge>,
        trees: Option<Vec<Tree>>,
    },
}

#[derive(Deserialize)]
struct Edge {
    child: String,
    parent: String,
}

#[derive(Deserialize)]
struct Tree {
    root: String,
    nodes: Vec<String>,
}

#[derive(Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
enum Outcome<'a> {
    Ok {
        generations: BTreeMap<&'a str, usize>,
        #[serde(skip_serializing_if = "Option::is_none")]
        max_generations: Option<BTreeMap<&'a str, usize>>,
    },
    Refused {
        code: &'static str,
        reason: &'static str,
    },
}

/// Count generations from a JSON request and return a JSON outcome.
pub fn lineage_generations(input: &[u8]) -> Vec<u8> {
    let Ok(Request::Generations {
        nodes,
        edges,
        trees,
    }) = serde_json::from_slice(input)
    else {
        return encode(Outcome::Refused {
            code: "invalid",
            reason: "invalid_request",
        });
    };
    encode(count(&nodes, &edges, trees.as_deref()))
}

fn encode(outcome: Outcome<'_>) -> Vec<u8> {
    serde_json::to_vec(&outcome).unwrap_or_else(|_| {
        br#"{"outcome":"refused","code":"invalid","reason":"internal_invariant"}"#.to_vec()
    })
}

fn count<'a>(nodes: &'a [String], edges: &'a [Edge], trees: Option<&'a [Tree]>) -> Outcome<'a> {
    if nodes.iter().any(String::is_empty)
        || edges
            .iter()
            .any(|edge| edge.child.is_empty() || edge.parent.is_empty())
        || trees
            .iter()
            .flat_map(|trees| trees.iter())
            .any(|tree| tree.root.is_empty() || tree.nodes.iter().any(String::is_empty))
    {
        return Outcome::Refused {
            code: "invalid",
            reason: "empty_id",
        };
    }

    let mut parents = HashMap::with_capacity(edges.len());
    for edge in edges {
        if parents
            .insert(edge.child.as_str(), edge.parent.as_str())
            .is_some()
        {
            return Outcome::Refused {
                code: "duplicate_child",
                reason: "duplicate_child",
            };
        }
    }

    let mut generations = BTreeMap::new();
    let mut chain = Vec::new();
    let mut seen = HashSet::new();
    for node in nodes {
        chain.clear();
        seen.clear();
        let mut current = node.as_str();
        while !generations.contains_key(current) && seen.insert(current) {
            chain.push(current);
            let Some(&parent) = parents.get(current) else {
                break;
            };
            current = parent;
        }
        let base = generations.get(current).copied().unwrap_or(0);
        for (offset, node) in chain.iter().rev().enumerate() {
            generations.insert(*node, base + offset + 1);
        }
    }

    let max_generations = if let Some(trees) = trees {
        let mut maxima = BTreeMap::new();
        for tree in trees {
            let mut maximum = 1;
            for node in &tree.nodes {
                let Some(&generation) = generations.get(node.as_str()) else {
                    return Outcome::Refused {
                        code: "unknown_tree_node",
                        reason: "unknown_tree_node",
                    };
                };
                maximum = maximum.max(generation);
            }
            if maxima.insert(tree.root.as_str(), maximum).is_some() {
                return Outcome::Refused {
                    code: "invalid",
                    reason: "duplicate_root",
                };
            }
        }
        Some(maxima)
    } else {
        None
    };
    Outcome::Ok {
        generations,
        max_generations,
    }
}

//! Host-neutral composition ancestry and derivation decisions.
use std::collections::{BTreeMap, HashMap, HashSet};

use serde::Deserialize;
use serde_json::{Value, json};

/// Whether a derivation draws from the description again.
#[derive(Clone, Copy, Eq, PartialEq)]
enum Reads {
    /// It keeps its parent's description (the child of an operation on the DDL).
    No,
    /// It reads the description again: the lineage goes back to the words.
    Yes,
    /// A `replay` reads it again only when its DDL differs from the parent's.
    ByDdl,
    /// A `ddl_edit` holds the work by its DDL.
    Locks,
}

/// One kind of lineage edge and what each host asks of it.
struct DerivationKind {
    kind: &'static str,
    /// The child keeps the parent's DDL (the walk through ancestry passes it).
    keeps_ddl: bool,
    reads_description: Reads,
    /// Redraws from the description even when its words are unchanged.
    rereads_unchanged: bool,
    /// The child keeps the parent's laws record on its lineage edge (the
    /// Server's `LAWS_RECORD_DERIVATIONS`).
    carries_laws_record: bool,
    /// The child's description-DDL composition record is a copy of its
    /// parent's, not its own execution (Android and Swift `COPIED_KINDS`).
    /// Not the same set as `carries_laws_record`: a layout change carries a
    /// laws record on its edge and has a composition record of its own.
    copies_composition_record: bool,
    /// A new edge of this kind may be written. `touch_change` is read only
    /// (the touch refinement was removed 2026-10-14).
    writable: bool,
    /// A save with this kind is accepted (the Server's
    /// `LINEAGE_DERIVATION_KINDS`).
    saveable: bool,
}

const fn kind(
    kind: &'static str,
    keeps_ddl: bool,
    reads_description: Reads,
    carries_laws_record: bool,
    copies_composition_record: bool,
    writable: bool,
    saveable: bool,
) -> DerivationKind {
    DerivationKind {
        kind,
        keeps_ddl,
        reads_description,
        rereads_unchanged: false,
        carries_laws_record,
        copies_composition_record,
        writable,
        saveable,
    }
}

impl DerivationKind {
    const fn rereads_unchanged(mut self) -> Self {
        self.rereads_unchanged = true;
        self
    }
}

/// The kinds that keep the DDL come first, in the order a walk names them.
const KINDS: &[DerivationKind] = &[
    kind("replay", true, Reads::ByDdl, true, true, true, true),
    kind("tool_change", true, Reads::No, true, true, true, true),
    kind("ground_change", true, Reads::No, true, true, true, true),
    kind("catalog_change", true, Reads::No, true, true, true, true),
    kind(
        "color_arrangement_change",
        true,
        Reads::No,
        true,
        true,
        true,
        true,
    ),
    kind("canvas_fit", true, Reads::No, true, true, true, true),
    kind("layout_change", true, Reads::No, true, false, true, true),
    kind("chunk_move", true, Reads::No, false, false, false, true),
    kind("touch_change", true, Reads::No, false, false, false, true),
    kind(
        "reinterpretation",
        false,
        Reads::Yes,
        false,
        false,
        true,
        true,
    ),
    kind(
        "description_edit",
        false,
        Reads::Yes,
        false,
        false,
        true,
        true,
    ),
    kind(
        "sketch_grain_change",
        false,
        Reads::Yes,
        false,
        false,
        true,
        true,
    ),
    kind(
        "model_comparison",
        false,
        Reads::Yes,
        false,
        false,
        true,
        true,
    )
    .rereads_unchanged(),
    kind(
        "language_comparison",
        false,
        Reads::Yes,
        false,
        false,
        true,
        true,
    ),
    kind(
        "canvas_aspect_change",
        false,
        Reads::Yes,
        false,
        false,
        true,
        true,
    ),
    kind(
        "composition_form_change",
        false,
        Reads::Yes,
        false,
        false,
        true,
        true,
    )
    .rereads_unchanged(),
    kind("ddl_edit", false, Reads::Locks, false, true, true, true),
    kind("placement_change", false, Reads::No, true, true, true, true),
    kind("laws_change", false, Reads::No, false, false, false, true),
    kind("age_change", false, Reads::No, false, false, false, true),
    kind("hacho_change", false, Reads::No, false, false, false, true),
    kind("renga_reply", false, Reads::No, false, false, false, true),
    kind(
        "external_seed_change",
        false,
        Reads::No,
        false,
        false,
        false,
        true,
    ),
    kind(
        "render_engine_change",
        false,
        Reads::No,
        false,
        false,
        false,
        true,
    ),
    // The retired variation edge: no host saves it, and the Server refuses it.
    kind("variation", false, Reads::No, false, false, false, false),
];

fn kind_info(name: &str) -> Option<&'static DerivationKind> {
    KINDS.iter().find(|info| info.kind == name)
}

/// The kinds whose child keeps the parent's DDL, in table order.
pub(crate) fn keeping_kinds() -> Vec<&'static str> {
    KINDS
        .iter()
        .filter(|info| info.keeps_ddl)
        .map(|info| info.kind)
        .collect()
}

fn kinds_table() -> Value {
    let kinds: Vec<Value> = KINDS
        .iter()
        .map(|info| {
            let reads = match info.reads_description {
                Reads::No => json!(false),
                Reads::Yes => json!(true),
                Reads::ByDdl => json!("by_ddl"),
                Reads::Locks => json!("locks"),
            };
            json!({
                "kind": info.kind,
                "keeps_ddl": info.keeps_ddl,
                "reads_description": reads,
                "rereads_unchanged": info.rereads_unchanged,
                "carries_laws_record": info.carries_laws_record,
                "copies_composition_record": info.copies_composition_record,
                "writable": info.writable,
                "saveable": info.saveable,
            })
        })
        .collect();
    json!({"kinds": kinds})
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Node {
    node_id: String,
    history_id: Option<String>,
    #[serde(default)]
    at: Value,
    #[serde(default)]
    state: Option<String>,
    readable: bool,
    edge_readable: bool,
    #[serde(default)]
    parent_node_id: Option<String>,
    #[serde(default)]
    derivation_kind: Option<String>,
    #[serde(default)]
    ddl: Option<String>,
    #[serde(default)]
    composition: Option<Value>,
    #[serde(default)]
    metadata: Value,
}
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    KeepingKinds,
    DerivationKinds,
    DescriptionLock {
        starts: Vec<LockStart>,
        nodes: Vec<LockNode>,
        /// False when the host's read of the ancestors may have stopped
        /// short; a walk that reaches a missing node then answers unknown.
        #[serde(default = "complete_by_default")]
        complete: bool,
    },
    Walk {
        start: String,
        nodes: Vec<Node>,
    },
    DeclaredCanvasRatio {
        source: String,
        language: inku_ddl::ResolvedInstructionLanguage,
    },
    Metadata {
        derivation_kind: String,
        settings: Value,
        parent_answer: Value,
        fork_kind: Option<String>,
        candidate: CandidateFacts,
    },
}

/// Host-supplied facts: I/O and ownership remain the host's responsibility.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CandidateFacts {
    ready: bool,
    parent_matches: bool,
    history_found: bool,
    description_locked: bool,
    requested_parent_node_id: String,
}

fn walk(start: &str, nodes: &[Node]) -> Value {
    let by_id: HashMap<&str, &Node> = nodes.iter().map(|n| (n.node_id.as_str(), n)).collect();
    if by_id
        .get(start)
        .and_then(|node| node.composition.as_ref())
        .is_some_and(Value::is_object)
    {
        return json!({"composition_inherited": null, "places": []});
    }
    let mut seen = HashSet::new();
    let mut places: BTreeMap<i128, (Value, String)> = BTreeMap::new();
    let mut moved_away: HashSet<i128> = HashSet::new();
    let mut current = start;
    let mut via: Vec<&str> = Vec::new();
    while seen.insert(current) {
        let Some(child) = by_id.get(current) else {
            break;
        };
        let Some(kind) = child.derivation_kind.as_deref() else {
            break;
        };
        if !child.edge_readable || !kind_info(kind).is_some_and(|info| info.keeps_ddl) {
            break;
        }
        let Some(parent) = child.parent_node_id.as_deref().and_then(|id| by_id.get(id)) else {
            break;
        };
        let Some(history_id) = parent.history_id.as_ref().filter(|id| !id.is_empty()) else {
            break;
        };
        if parent.state.as_deref() == Some("tombstone") || !parent.readable {
            break;
        }
        if kind == "replay" {
            let normalized = |s: &str| {
                s.split(crate::identity::is_python_space)
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            let child_ddl = child
                .ddl
                .as_deref()
                .map(normalized)
                .filter(|s| !s.is_empty());
            let parent_ddl = parent
                .ddl
                .as_deref()
                .map(normalized)
                .filter(|s| !s.is_empty());
            if child_ddl.is_none() || child_ddl != parent_ddl {
                break;
            }
        }
        if kind == "layout_change" {
            let thing_of = |number: &Value| {
                number
                    .as_i64()
                    .map(i128::from)
                    .or_else(|| number.as_u64().map(i128::from))
                    .or_else(|| number.as_bool().map(i128::from))
            };
            let place = &child.metadata["place"];
            let number = &place["thing"];
            if let (Some(thing), Some(at)) = (thing_of(number), place["at"].as_str())
                && !moved_away.contains(&thing)
            {
                places
                    .entry(thing)
                    .or_insert_with(|| (number.clone(), at.to_owned()));
            }
            // A thing moved by hand since is no longer at an older place.
            for step in child.metadata["moves"].as_array().into_iter().flatten() {
                let things = step["things"].as_array().into_iter().flatten();
                moved_away.extend(things.filter_map(thing_of));
            }
        }
        via.push(kind);
        if let Some(record) = parent.composition.as_ref().filter(|v| v.is_object()) {
            let Some(answer) = record.get("answer").filter(|v| v.is_object()) else {
                break;
            };
            let mut inherited =
                json!({"history_id": history_id, "at": parent.at, "via": via, "answer": answer});
            for name in ["requested_form", "requested_main_law", "requested_thesis"] {
                if let Some(value) = record.get(name).filter(|v| !v.is_null()) {
                    inherited[name] = value.clone();
                }
            }
            let moved: Vec<Value> = places
                .values()
                .map(|(thing, at)| json!({"thing": thing, "at": at}))
                .collect();
            if !moved.is_empty() {
                inherited["places"] = json!(moved);
            }
            return json!({"composition_inherited": inherited, "places": moved});
        }
        current = &parent.node_id;
    }
    json!({"composition_inherited": null, "places": []})
}

const fn complete_by_default() -> bool {
    true
}

/// A work asked about: its history id, its lineage node (none when it has
/// none), and the facts the node's own record gives.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LockStart {
    history_id: String,
    #[serde(default)]
    node_id: Option<String>,
    #[serde(default)]
    image_ddl: bool,
    #[serde(default)]
    variation_authority: Option<String>,
}

/// One lineage node of the ancestry, with the edge to its parent.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LockNode {
    node_id: String,
    #[serde(default)]
    history_id: Option<String>,
    #[serde(default)]
    parent_node_id: Option<String>,
    #[serde(default)]
    derivation_kind: Option<String>,
    #[serde(default)]
    ddl: Option<String>,
    #[serde(default)]
    ddl_source_origin: Option<String>,
    #[serde(default)]
    image_ddl: bool,
    #[serde(default)]
    variation_authority: Option<String>,
}

impl LockNode {
    /// The DDL with its spacing folded, for telling a replay of the same DDL
    /// from a reading. A transferred expanded text says nothing about the
    /// historical input DDL, so it counts as none.
    fn folded_ddl(&self) -> Option<String> {
        if self.history_id.as_deref().is_none_or(str::is_empty)
            || self.ddl_source_origin.as_deref() == Some("legacy_expanded")
        {
            return None;
        }
        let folded = self
            .ddl
            .as_deref()?
            .split(crate::identity::is_python_space)
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        (!folded.is_empty()).then_some(folded)
    }

    fn ddl_authoritative(&self) -> bool {
        self.image_ddl || self.variation_authority.as_deref() == Some("ddl_authoritative")
    }
}

/// Whether each start work is description-locked: held by its DDL rather than
/// by its description (the Server's `locked_history_ids`). `true`, `false`, or
/// `null` when the walk met a node the host did not give and `complete` is
/// false.
fn description_lock(starts: &[LockStart], nodes: &[LockNode], complete: bool) -> Value {
    let by_id: HashMap<&str, &LockNode> = nodes.iter().map(|n| (n.node_id.as_str(), n)).collect();
    let mut locked = serde_json::Map::new();
    for start in starts {
        let answer = match start.node_id.as_deref() {
            Some(node_id) => lock_of(node_id, &by_id, complete),
            // A work with no lineage node is held when its record says so.
            None => Some(
                start.image_ddl
                    || start.variation_authority.as_deref() == Some("ddl_authoritative"),
            ),
        };
        locked.insert(
            start.history_id.clone(),
            answer.map_or(Value::Null, Value::Bool),
        );
    }
    json!({"locked": locked})
}

fn lock_of(start: &str, by_id: &HashMap<&str, &LockNode>, complete: bool) -> Option<bool> {
    let mut seen: HashSet<&str> = HashSet::new();
    let mut current = start;
    while seen.insert(current) {
        let Some(node) = by_id.get(current) else {
            // The node was not given: a cut chain is unknown, a whole one ends here.
            return if complete { Some(false) } else { None };
        };
        let kind = node.derivation_kind.as_deref();
        let parent = node
            .parent_node_id
            .as_deref()
            .filter(|_| kind.is_some())
            .and_then(|id| by_id.get(id).map(|parent| (id, *parent)));
        if kind == Some("replay")
            && let Some((parent_id, parent)) = parent
            && let (Some(child_ddl), Some(parent_ddl)) = (node.folded_ddl(), parent.folded_ddl())
        {
            if child_ddl != parent_ddl {
                return Some(false);
            }
            current = parent_id;
            continue;
        }
        if node.ddl_authoritative() {
            return Some(true);
        }
        let Some(kind) = kind else {
            return Some(false);
        };
        if kind == "ddl_edit" {
            return Some(true);
        }
        if kind_info(kind).is_some_and(|info| info.reads_description == Reads::Yes) {
            return Some(false);
        }
        match node.parent_node_id.as_deref() {
            Some(parent_id) => current = parent_id,
            None => return Some(false),
        }
    }
    Some(false)
}

/// The first sentence of the source that is a whole canvas ratio declaration
/// in the document's language, as `{"declared": {width_units, height_units}}`
/// or `{"declared": null}`. Sentences end at `。 . ！ ! ？ ?` and line breaks.
fn declared_ratio(source: &str, language: inku_ddl::ResolvedInstructionLanguage) -> Value {
    let masked = inku_ddl::numeric_range::placement_phrase::masked(source, language);
    let mut start = 0;
    let declared = masked
        .match_indices(['。', '.', '！', '!', '？', '?', '\n'])
        .chain(std::iter::once((source.len(), "")))
        .find_map(|(end, separator)| {
            let fragment = &source[start..end];
            start = end + separator.len();
            inku_ddl::declared_canvas_ratio(fragment, language)
        });
    match declared {
        Some(ratio) => {
            json!({"declared": {"width_units": ratio.width_units, "height_units": ratio.height_units}})
        }
        None => json!({"declared": null}),
    }
}

#[test]
fn a_place_older_than_a_move_by_hand_is_not_inherited() {
    let node = |id: &str, parent: Option<&str>, metadata: Value, composition: Value| {
        serde_json::from_value::<Node>(json!({"node_id": id, "history_id": id, "readable": true,
            "edge_readable": true, "parent_node_id": parent,
            "derivation_kind": parent.map(|_| "layout_change"), "metadata": metadata,
            "composition": composition}))
        .unwrap()
    };
    let place = |thing: u64, at: &str| json!({"place": {"thing": thing, "at": at}});
    let nodes = [
        node("a", None, Value::Null, json!({"answer": {"things": []}})),
        node("b", Some("a"), place(1, "center"), Value::Null),
        node("c", Some("b"), place(2, "third_left"), Value::Null),
        node(
            "d",
            Some("c"),
            json!({"moves": [{"titles": ["x"], "things": [1], "dx": 0.1, "dy": 0.0}]}),
            Value::Null,
        ),
        node("e", Some("d"), place(1, "third_top"), Value::Null),
    ];
    let left = json!({"thing": 2, "at": "third_left"});
    let places = |start| walk(start, &nodes)["places"].clone();
    assert_eq!(places("c"), json!([{"thing": 1, "at": "center"}, left]));
    assert_eq!(places("d"), json!([left]));
    assert_eq!(places("e"), json!([{"thing": 1, "at": "third_top"}, left]));
}

#[test]
fn ratio_ignores_titles_and_placement_words() {
    use inku_ddl::ResolvedInstructionLanguage::{En, Ja};
    for (lang, source, declaration) in [
        (
            Ja,
            "「題。画面比2:1。」\n「遠く。画面比2:1。月」（）に、赤い円を1個置く。",
            "画面比3:2。",
        ),
        (
            En,
            r#"place one red circle at "moon. aspect ratio 2:1. blue" (horizontal 0.4, vertical 0.6)."#,
            "Aspect ratio 3:2.",
        ),
    ] {
        assert_eq!(declared_ratio(source, lang), json!({"declared":null}));
        assert_eq!(
            declared_ratio(&format!("{source} {declaration}"), lang),
            json!({"declared":{"width_units":3,"height_units":2}})
        );
    }
}

fn metadata(
    kind: &str,
    settings: &Value,
    parent: &Value,
    fork_kind: Option<&str>,
    facts: &CandidateFacts,
) -> Result<Value, &'static str> {
    let get = |name: &str| settings.get(name).cloned().unwrap_or(Value::Null);
    if get("save_history") != Value::Bool(false) {
        return Err("execution_already_saved");
    }
    if !facts.ready {
        return Err("candidate_not_ready");
    }
    if get("derivation_kind").as_str() != Some(kind) {
        return Err("invalid_candidate");
    }
    if kind == "layout_change" {
        let place = get("derivation_metadata")
            .get("place")
            .cloned()
            .unwrap_or(Value::Null);
        if !matches!(fork_kind, Some("variation_ddl_fork" | "legacy_ddl_fork"))
            || !place.is_object()
        {
            return Err("invalid_candidate");
        }
    }
    if kind == "composition_form_change"
        && get("composition_form").is_null()
        && get("composition_main_law").is_null()
        && get("composition_thesis").is_null()
    {
        return Err("invalid_candidate");
    }
    if get("lineage_parent_node_id").as_str() != Some(facts.requested_parent_node_id.as_str()) {
        return Err("candidate_parent_mismatch");
    }
    if !facts.history_found {
        return Err("history_not_found");
    }
    if !facts.parent_matches {
        return Err("candidate_parent_mismatch");
    }
    if kind != "layout_change" && facts.description_locked {
        return Err("description_locked");
    }
    if kind == "layout_change" {
        let place = get("derivation_metadata")
            .get("place")
            .cloned()
            .unwrap_or(Value::Null);
        return Ok(
            json!({"place": {"title": place["title"], "thing": place["thing"], "at_from": place["at_from"], "at": place["at"]}}),
        );
    }
    if kind == "model_comparison" {
        return Ok(model_comparison_metadata(
            &get("stage1_model"),
            &get("stage2_model"),
        ));
    }
    if kind != "composition_form_change"
        || (get("composition_form").is_null()
            && get("composition_main_law").is_null()
            && get("composition_thesis").is_null())
    {
        return Err("invalid_candidate");
    }
    if !get("composition_thesis").is_null() {
        let source = settings
            .get("composition_thesis_source")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .unwrap_or("author");
        let mut result = json!({"thesis_from": parent["thesis"], "thesis_to": get("composition_thesis"), "thesis_source": source});
        if source == "proposed" {
            result["thesis_prompt_digest"] = get("composition_thesis_prompt_digest");
        }
        return Ok(result);
    }
    if !get("composition_main_law").is_null() {
        return Ok(
            json!({"main_law_from": parent["main_law"], "main_law_to": get("composition_main_law"), "form": get("composition_form")}),
        );
    }
    Ok(json!({"form_from": parent["form"], "form_to": get("composition_form")}))
}

/// JSON entry for ancestry walks and candidate derivation metadata.
/// `derivation_kinds` includes `rereads_unchanged` for kinds that redraw from
/// the description even when its words are unchanged; hosts can use it to
/// refuse those operations on description-locked works.
#[must_use]
pub fn composition_rules_json(input: &[u8]) -> Vec<u8> {
    let Ok(request) = serde_json::from_slice::<Request>(input) else {
        return br#"{"error":"invalid_request"}"#.to_vec();
    };
    let result = match request {
        Request::KeepingKinds => Ok(json!({"kinds": keeping_kinds()})),
        Request::DerivationKinds => Ok(kinds_table()),
        Request::DescriptionLock {
            starts,
            nodes,
            complete,
        } => Ok(description_lock(&starts, &nodes, complete)),
        Request::Walk { start, nodes } => Ok(walk(&start, &nodes)),
        Request::DeclaredCanvasRatio { source, language } => Ok(declared_ratio(&source, language)),
        Request::Metadata {
            derivation_kind,
            settings,
            parent_answer,
            fork_kind,
            candidate,
        } => metadata(
            &derivation_kind,
            &settings,
            &parent_answer,
            fork_kind.as_deref(),
            &candidate,
        )
        .map(|metadata| json!({"metadata": metadata})),
    };
    match result {
        Ok(value) => {
            json!({"schema": "inku.composition-rules.v1", "outcome": "ok", "result": value})
                .to_string()
                .into_bytes()
        }
        Err(reason) => {
            json!({"schema": "inku.composition-rules.v1", "outcome": "refused", "reason": reason})
                .to_string()
                .into_bytes()
        }
    }
}

/// The metadata of a model comparison edge: the one model the work was drawn with
/// again, under `compared_model`. Every host writes these four members.
pub fn model_comparison_metadata(stage1_model: &Value, stage2_model: &Value) -> Value {
    json!({"comparison_mode": "common", "compared_model": stage1_model, "stage1_model": stage1_model, "stage2_model": stage2_model})
}

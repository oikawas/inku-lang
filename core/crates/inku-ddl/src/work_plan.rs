//! Structured Stage 1 work plan.
//!
//! A work plan is a flat list of standalone drawing sentences typed as closed
//! values. It is not a second meaning model: every accepted plan prints to
//! visible DDL in the existing grammar, and that DDL remains the only authority.
//! Every value is projected from the Saijiki asset, the parser's finite
//! modifier forms, the fluctuation classifier, or the Score schema, and the
//! per-form capability matrix is generated from the compiler itself. Values a
//! provider returns outside that projection become unspecified with a
//! diagnostic, so a readable plan never stops a drawing.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::ResolvedInstructionLanguage;
use crate::fluctuation::{FluctuationDimension, classify_fluctuation_dimension};
use crate::grammar_markers::MarkerId;
use crate::macro_definition::project_macro_semantic_ref_in;
use crate::parser::{CoreModifierSurfaceForms, CoreModifierValue, core_modifier_surface_forms_in};
use crate::saijiki::{SaijikiEdition, canonical_wire_id, saijiki_asset};

/// The modifier forms of the edition a plan is written in. The plan vocabulary and its tables
/// are built once for the process, so they never follow the thread's reader (the v4 migration
/// switches it): they read the current edition.
fn current_modifier_forms(language: ResolvedInstructionLanguage) -> CoreModifierSurfaceForms {
    core_modifier_surface_forms_in(SaijikiEdition::CURRENT, language)
}

pub const WORK_PLAN_CAPABILITIES_ASSET_ID: &str = "inku.work-plan-capabilities.v5";
pub const WORK_PLAN_CAPABILITIES_ASSET_BYTES: &[u8] =
    include_bytes!("../assets/work-plan-capabilities-v5.json");
pub const UNSPECIFIED: &str = "unspecified";
/// One layer draws this many marks at most (the shipping hard policy's marks
/// per instruction).
pub const MAX_WORK_PLAN_COUNT: u32 = 240;
pub const MAX_WORK_PLAN_PLUGINS: usize = 4;

/// One closed plan slot. Slot names are the plan's JSON field names, and each
/// names what its words mean (the Saijiki's one word, one meaning).
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkPlanSlot {
    Shape,
    Proportion,
    Action,
    Position,
    Size,
    Color,
    Tool,
    Thinness,
    Continuity,
    Surface,
    Handling,
    /// The size of a named texture's dots or lines (きめ: 細かい・粗い).
    Fineness,
    /// The packing of a named texture's dots or lines (きめ: 密な・疎な; Saijiki v4).
    Density,
    Underlayer,
    Angle,
    LineUpDirection,
    MotionQuality,
    MotionAmplitude,
    MotionSpacing,
    Bleeding,
    Ground,
}

impl WorkPlanSlot {
    pub const LAYER_ATTRIBUTES: [Self; 18] = [
        Self::Position,
        Self::Size,
        Self::Color,
        Self::Tool,
        Self::Thinness,
        Self::Continuity,
        Self::Surface,
        Self::Handling,
        Self::Fineness,
        Self::Density,
        Self::Underlayer,
        Self::Angle,
        Self::LineUpDirection,
        Self::MotionQuality,
        Self::MotionAmplitude,
        Self::MotionSpacing,
        Self::Bleeding,
        Self::Action,
    ];

    #[must_use]
    pub const fn field(self) -> &'static str {
        match self {
            Self::Shape => "shape",
            Self::Proportion => "proportion",
            Self::Action => "action",
            Self::Position => "position",
            Self::Size => "size",
            Self::Color => "color",
            Self::Tool => "tool",
            Self::Thinness => "thinness",
            Self::Continuity => "continuity",
            Self::Surface => "surface",
            Self::Handling => "handling",
            Self::Fineness => "fineness",
            Self::Density => "density",
            Self::Underlayer => "underlayer",
            Self::Angle => "angle",
            Self::LineUpDirection => "line_up_direction",
            Self::MotionQuality => "motion_quality",
            Self::MotionAmplitude => "motion_amplitude",
            Self::MotionSpacing => "motion_spacing",
            Self::Bleeding => "bleeding",
            Self::Ground => "ground",
        }
    }
}

/// One closed value with its visible surfaces. The value a provider reads and
/// writes is the word's own English, so a word that keeps one meaning in the
/// Saijiki keeps it in the plan too.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorkPlanTerm {
    pub id: String,
    pub ja: String,
    pub en: String,
}

/// The finite vocabulary a work plan may use, projected once from shared owners.
#[derive(Clone, Debug, Default)]
pub struct WorkPlanVocabulary {
    terms: BTreeMap<WorkPlanSlot, Vec<WorkPlanTerm>>,
}

impl WorkPlanVocabulary {
    #[must_use]
    pub fn terms(&self, slot: WorkPlanSlot) -> &[WorkPlanTerm] {
        self.terms.get(&slot).map_or(&[], Vec::as_slice)
    }

    #[must_use]
    pub fn term(&self, slot: WorkPlanSlot, id: &str) -> Option<&WorkPlanTerm> {
        self.terms(slot).iter().find(|term| term.id == id)
    }

    fn push(&mut self, slot: WorkPlanSlot, term: WorkPlanTerm) {
        self.terms.entry(slot).or_default().push(term);
    }
}

/// Each prompt word of one category with its canonical semantic ID, which
/// decides the slot of a word whose category spans several slots. A word Saijiki v4
/// moved to the category keeps the slot it had (`moved_terms`).
fn saijiki_terms(category_key: &str) -> Vec<(String, WorkPlanTerm)> {
    let Some(category) = saijiki_asset()
        .categories
        .iter()
        .find(|category| category.key == category_key)
    else {
        return Vec::new();
    };
    category
        .words
        .iter()
        .filter(|word| word.prompt && word.semantic_category.is_none())
        .filter_map(|word| plan_term(category_key, word))
        .collect()
}

fn plan_term(category_key: &str, word: &crate::SaijikiWordAsset) -> Option<(String, WorkPlanTerm)> {
    let canonical =
        project_macro_semantic_ref_in(SaijikiEdition::CURRENT, category_key, &word.surface_ja)?
            .canonical_id;
    let en = word.surface_en.clone()?;
    Some((
        canonical,
        WorkPlanTerm {
            id: canonical_wire_id(&en),
            ja: word.surface_ja.clone(),
            en,
        },
    ))
}

/// Whether a layer's mark has neither a fill nor a textured face, as the compiler lowers it:
/// an explicitly empty surface, or a line, a free line or an open arc whose surface is not
/// one of the marks a stroke keeps (粒・刷き). A closed shape without a surface is filled.
fn digital_mark_is_bare(layer: &WorkPlanLayer) -> bool {
    let surface = layer.attribute(WorkPlanSlot::Surface);
    if surface == Some("empty") {
        return true;
    }
    let open = match layer.shape.as_str() {
        "line" | "free_line" => true,
        "arc" => !matches!(
            layer.attribute(WorkPlanSlot::Proportion),
            Some("semicircle" | "crescent")
        ),
        _ => false,
    };
    open && !matches!(surface, Some("grain" | "sweep"))
        && !(layer.shape == "arc" && surface == Some("flat"))
}

/// Whether the printer leaves out a layer's handling: a digital mark with neither a fill nor
/// a textured face does not show it (Saijiki v4), and the compiler would leave it out.
fn handling_unseen(layer: &WorkPlanLayer, slot: WorkPlanSlot) -> bool {
    slot == WorkPlanSlot::Handling
        && layer.attribute(WorkPlanSlot::Tool) == Some("digital")
        && digital_mark_is_bare(layer)
}

/// The plan slot of a きめ word: the size (細かい・粗い) or the packing (密な・疎な) of a
/// named texture, two slots in Saijiki v4.
fn kime_slot(slot: WorkPlanSlot, canonical: &str) -> WorkPlanSlot {
    if slot == WorkPlanSlot::Fineness && matches!(canonical, "packed" | "sparse") {
        WorkPlanSlot::Density
    } else {
        slot
    }
}

/// The words Saijiki v4 moved to another category (半円・三日月 to かたち, にじみ to
/// さばき, 下塗り to きめ), in the plan slot they had: the plan keeps its slots.
fn moved_terms() -> Vec<(WorkPlanSlot, String, WorkPlanTerm)> {
    saijiki_asset()
        .categories
        .iter()
        .flat_map(|category| {
            category.words.iter().filter_map(move |word| {
                let slot = match word.semantic_category.as_deref()? {
                    "ratio" => WorkPlanSlot::Proportion,
                    "variation" => WorkPlanSlot::Bleeding,
                    "underlayer" => WorkPlanSlot::Underlayer,
                    _ => return None,
                };
                if !word.prompt {
                    return None;
                }
                let (canonical, term) = plan_term(&category.key, word)?;
                Some((slot, canonical, term))
            })
        })
        .collect()
}

fn core_terms(dimension: fn(CoreModifierValue) -> bool) -> Vec<WorkPlanTerm> {
    let ja = current_modifier_forms(ResolvedInstructionLanguage::Ja);
    let en = current_modifier_forms(ResolvedInstructionLanguage::En);
    let first = |forms: &[(&'static str, CoreModifierValue)], value: CoreModifierValue| {
        forms
            .iter()
            .find(|(_, candidate)| *candidate == value)
            .map(|(surface, _)| (*surface).to_owned())
    };
    let mut out: Vec<WorkPlanTerm> = Vec::new();
    let mut seen: Vec<CoreModifierValue> = Vec::new();
    for (_, value) in ja.thinness.iter().chain(ja.relative_scale) {
        let value = *value;
        if !dimension(value) || seen.contains(&value) {
            continue;
        }
        seen.push(value);
        let forms_ja = if matches!(
            value,
            CoreModifierValue::Fine
                | CoreModifierValue::ExtraFine
                | CoreModifierValue::Thick
                | CoreModifierValue::ExtraThick
        ) {
            ja.thinness
        } else {
            ja.relative_scale
        };
        let forms_en = if matches!(
            value,
            CoreModifierValue::Fine
                | CoreModifierValue::ExtraFine
                | CoreModifierValue::Thick
                | CoreModifierValue::ExtraThick
        ) {
            en.thinness
        } else {
            en.relative_scale
        };
        if let (Some(ja), Some(en)) = (first(forms_ja, value), first(forms_en, value)) {
            out.push(WorkPlanTerm {
                id: canonical_wire_id(&en),
                ja,
                en,
            });
        }
    }
    out
}

/// Project the closed plan vocabulary from the Saijiki asset and parser owners.
#[must_use]
pub fn work_plan_vocabulary() -> &'static WorkPlanVocabulary {
    static VOCABULARY: OnceLock<WorkPlanVocabulary> = OnceLock::new();
    VOCABULARY.get_or_init(|| {
        let mut vocabulary = WorkPlanVocabulary::default();
        for (slot, key) in [
            (WorkPlanSlot::Shape, "katachi"),
            (WorkPlanSlot::Proportion, "wariai"),
            (WorkPlanSlot::Action, "ugoki"),
            (WorkPlanSlot::Position, "basho"),
            (WorkPlanSlot::Color, "iro"),
            (WorkPlanSlot::Tool, "tezawari"),
            (WorkPlanSlot::Continuity, "tsuranari"),
            (WorkPlanSlot::Angle, "katamuki"),
            (WorkPlanSlot::LineUpDirection, "katamuki"),
            (WorkPlanSlot::Ground, "ji"),
            (WorkPlanSlot::Surface, "omote"),
            (WorkPlanSlot::Handling, "sabaki"),
            (WorkPlanSlot::Fineness, "kime"),
        ] {
            for (canonical, term) in saijiki_terms(key) {
                vocabulary.push(kime_slot(slot, &canonical), term);
            }
        }
        // Each moved word was the last of its v3 slot, so the slot keeps its order.
        for (slot, _, term) in moved_terms() {
            vocabulary.push(slot, term);
        }
        for (canonical, term) in saijiki_terms("yuragi") {
            let slot = match classify_fluctuation_dimension(&canonical) {
                Some(FluctuationDimension::Amplitude) => WorkPlanSlot::MotionAmplitude,
                Some(FluctuationDimension::Frequency) => WorkPlanSlot::MotionSpacing,
                Some(FluctuationDimension::Quality) => WorkPlanSlot::MotionQuality,
                Some(FluctuationDimension::Spread) => WorkPlanSlot::Bleeding,
                None => continue,
            };
            vocabulary.push(slot, term);
        }
        for term in core_terms(|value| {
            matches!(
                value,
                CoreModifierValue::Fine
                    | CoreModifierValue::ExtraFine
                    | CoreModifierValue::Thick
                    | CoreModifierValue::ExtraThick
            )
        }) {
            vocabulary.push(WorkPlanSlot::Thinness, term);
        }
        for term in core_terms(|value| {
            !matches!(
                value,
                CoreModifierValue::Fine
                    | CoreModifierValue::ExtraFine
                    | CoreModifierValue::Thick
                    | CoreModifierValue::ExtraThick
                    | CoreModifierValue::Regular
                    | CoreModifierValue::Sides(_)
            )
        }) {
            vocabulary.push(WorkPlanSlot::Size, term);
        }
        vocabulary
    })
}

/// Accepted values per form (`shape` or `shape/proportion`) and slot.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub struct WorkPlanCapabilities {
    #[serde(default)]
    pub placement_kinds: BTreeMap<String, Vec<String>>,
    pub asset_id: String,
    pub forms: BTreeMap<String, BTreeMap<WorkPlanSlot, Vec<String>>>,
}

impl WorkPlanCapabilities {
    #[must_use]
    pub fn accepts(&self, form: &str, slot: WorkPlanSlot, id: &str) -> bool {
        self.forms
            .get(form)
            .and_then(|slots| slots.get(&slot))
            .is_some_and(|values| values.iter().any(|value| value == id))
    }
}

/// The embedded capability matrix generated by `examples/work-plan-capabilities.rs`.
#[must_use]
pub fn work_plan_capabilities() -> &'static WorkPlanCapabilities {
    static CAPABILITIES: OnceLock<WorkPlanCapabilities> = OnceLock::new();
    CAPABILITIES.get_or_init(|| {
        serde_json::from_slice(WORK_PLAN_CAPABILITIES_ASSET_BYTES)
            .expect("embedded work plan capability asset must remain valid JSON")
    })
}

/// Retired vocabulary is used only to read historical plan responses.
#[must_use]
pub fn legacy_work_plan_capabilities() -> &'static WorkPlanCapabilities {
    static LEGACY: OnceLock<WorkPlanCapabilities> = OnceLock::new();
    LEGACY.get_or_init(|| {
        serde_json::from_slice(include_bytes!("../assets/work-plan-capabilities-v3.json"))
            .expect("archived capability matrix")
    })
}
/// One drawing layer: a single standalone DDL sentence.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct WorkPlanLayer {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<crate::work_plan_phrase::PlanPhrase>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn: Option<serde_json::Number>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card: Option<String>,
    pub shape: String,
    pub proportion: Option<String>,
    pub action: String,
    pub count: u32,
    /// Accepted optional attributes keyed by slot.
    pub attributes: BTreeMap<WorkPlanSlot, String>,
}

impl WorkPlanLayer {
    #[must_use]
    pub fn form(&self) -> String {
        match &self.proportion {
            Some(proportion) => format!("{}/{proportion}", self.shape),
            None => self.shape.clone(),
        }
    }

    fn attribute(&self, slot: WorkPlanSlot) -> Option<&str> {
        self.attributes.get(&slot).map(String::as_str)
    }

    /// Give the layer a surface that is not a texture (`empty` or `flat`),
    /// leaving out the fineness and underlayer words that only a named texture
    /// takes (DDL 24).
    pub fn set_untextured_surface(&mut self, surface: &str) {
        self.attributes
            .insert(WorkPlanSlot::Surface, surface.to_owned());
        self.attributes.remove(&WorkPlanSlot::Fineness);
        self.attributes.remove(&WorkPlanSlot::Density);
        self.attributes.remove(&WorkPlanSlot::Underlayer);
    }
}

/// One installed plugin a plan may choose: its canonical qualified name, its
/// qualified aliases (the first alias is the Japanese display name), and, when
/// its definition receives the word's count, what that count counts.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct WorkPlanPlugin {
    pub name: String,
    pub aliases: Vec<String>,
    pub counter: Option<crate::CountCounter>,
    pub name_ja: String,
    pub name_en: String,
    pub object: bool,
    pub aspect: Option<String>,
    pub appearance_slots: Vec<WorkPlanSlot>,
    pub primary_color: Option<String>,
}

impl WorkPlanPlugin {
    fn answers_to(&self, value: &str) -> bool {
        self.name == value
            || self.name_ja == value
            || self.name_en == value
            || self.aliases.iter().any(|alias| alias == value)
    }

    /// The name a sentence in `language` is written with.
    fn written(&self, language: ResolvedInstructionLanguage) -> &str {
        match language {
            ResolvedInstructionLanguage::Ja if !self.name_ja.is_empty() => &self.name_ja,
            ResolvedInstructionLanguage::En if !self.name_en.is_empty() => &self.name_en,
            ResolvedInstructionLanguage::Ja => self.aliases.first().unwrap_or(&self.name),
            ResolvedInstructionLanguage::En => &self.name,
        }
    }
}

/// A normalized plan. Background and ground are optional document sentences.
/// Plugins are installed qualified macro names, each printed as its own sentence.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct WorkPlan {
    pub ground: Option<String>,
    pub background: Option<String>,
    pub plugins: Vec<WorkPlanPluginCall>,
    pub layers: Vec<WorkPlanLayer>,
}

/// One chosen plugin and the count the description wrote for it. A count is
/// kept only for a plugin whose definition receives it.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct WorkPlanPluginCall {
    pub name: String,
    pub count: Option<u64>,
}

/// A provider value that normalization replaced by unspecified or dropped.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct WorkPlanDiagnostic {
    pub layer: Option<usize>,
    pub field: String,
    pub value: String,
    pub reason: &'static str,
}

fn enum_schema(values: impl IntoIterator<Item = String>) -> Value {
    let mut all = vec![UNSPECIFIED.to_owned()];
    all.extend(values);
    json!({"type": "string", "enum": all})
}

fn ids(slot: WorkPlanSlot) -> Vec<String> {
    work_plan_vocabulary()
        .terms(slot)
        .iter()
        .map(|term| term.id.clone())
        .collect()
}

/// The support a plan's `ground` value names: the Score value of the Saijiki
/// じ word the value was projected from. `None` for `unspecified` and for any
/// value no word gives.
#[must_use]
pub fn work_plan_ground_material(value: &str) -> Option<inku_score::GroundMaterial> {
    saijiki_asset()
        .categories
        .iter()
        .find(|category| category.key == "ji")?
        .words
        .iter()
        .filter(|word| word.prompt)
        .find(|word| word.surface_en.as_deref().map(canonical_wire_id).as_deref() == Some(value))?
        .score_value
        .as_deref()
        .and_then(|score| serde_json::from_value(Value::String(score.to_owned())).ok())
}

/// The plan's surface values that name a texture: the おもて words whose Score
/// value is neither empty nor flat (刷き・刷毛目・粒・点描・平行線・交差線・アクアチント).
/// A fineness or underlayer word (DDL 24) is read only on one of them.
fn texture_surfaces() -> &'static [String] {
    static TEXTURES: OnceLock<Vec<String>> = OnceLock::new();
    TEXTURES.get_or_init(|| {
        saijiki_asset()
            .categories
            .iter()
            .filter(|category| category.key == "omote")
            .flat_map(|category| &category.words)
            .filter(|word| word.prompt)
            .filter(|word| {
                word.score_value
                    .as_deref()
                    .is_some_and(|value| !matches!(value, "none" | "solid"))
            })
            .filter_map(|word| word.surface_en.as_deref().map(canonical_wire_id))
            .collect()
    })
}

/// The provider response schema. It uses only object, array, string enum, and
/// numbers so every structured-output transport can carry it unchanged.
#[must_use]
pub fn work_plan_response_schema() -> Value {
    work_plan_response_schema_with_plugins(&[])
}

/// The response schema with an optional `plugins` list closed over the
/// installed qualified names. Each entry also carries the count the
/// description wrote, 0 when it wrote none. Without installed plugins it equals
/// [`work_plan_response_schema`] byte for byte.
#[must_use]
pub fn work_plan_response_schema_with_plugins(plugins: &[String]) -> Value {
    let mut layer = Map::new();
    let capabilities = work_plan_capabilities();
    let shapes: Vec<String> = ids(WorkPlanSlot::Shape)
        .into_iter()
        .filter(|shape| capabilities.forms.contains_key(shape))
        .collect();
    layer.insert("shape".into(), json!({"type": "string", "enum": shapes}));
    layer.insert(
        "proportion".into(),
        enum_schema(
            ids(WorkPlanSlot::Proportion)
                .into_iter()
                .filter(|v| !matches!(v.as_str(), "tall" | "wide" | "full_width" | "half_width")),
        ),
    );
    layer.insert(
        "action".into(),
        json!({"type": "string", "enum": ids(WorkPlanSlot::Action)}),
    );
    layer.insert(
        "count".into(),
        json!({"type": "integer", "minimum": 1, "maximum": MAX_WORK_PLAN_COUNT}),
    );
    for slot in WorkPlanSlot::LAYER_ATTRIBUTES {
        if matches!(
            slot,
            WorkPlanSlot::Action
                | WorkPlanSlot::Position
                | WorkPlanSlot::Angle
                | WorkPlanSlot::LineUpDirection
        ) {
            continue;
        }
        layer.insert(slot.field().into(), enum_schema(ids(slot)));
    }
    layer.insert("place".into(),json!({"type":"object","properties":{"kind":{"type":"string","enum":["point","range","segment"]},"words":{"type":"string"},"numbers":{"type":"array","items":{"type":"string"}}},"required":["kind","words","numbers"],"propertyOrdering":["kind","words","numbers"]}));
    layer.insert(
        "turn".into(),
        json!({"type":"number","minimum":0,"maximum":359.999999}),
    );
    let mut dimensions = json!({"kind":{"type":"string","enum":["radius","diameter","width_height","side","chord_sagitta","length"]}});
    for field in [
        "radius", "diameter", "width", "height", "side", "chord", "sagitta", "length",
    ] {
        dimensions[field] = json!({"type":"number"});
    }
    layer.insert(
        "size".into(),
        json!({"type":"object","properties":dimensions,"required":["kind"]}),
    );
    // Every mark is laid with some handling, as it has a surface. Left optional,
    // providers skipped the field on about half of the layers and dropped the
    // faintness a description stated with it.
    let mut schema = json!({
        "type": "object",
        "properties": {
            "background": enum_schema(ids(WorkPlanSlot::Color)),
            "ground": enum_schema(ids(WorkPlanSlot::Ground)),
            "layers": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": layer,
                    "required": [
                        "shape", "action", "count",
                        "color", "tool", "surface", "handling", "motion_quality"
                    ]
                }
            }
        },
        "required": ["background", "ground", "layers"]
    });
    if !plugins.is_empty() {
        // The count has no maximum: a count past the word's range is left
        // to the compiler, which reports it instead of clamping it.
        schema["properties"]["plugins"] = json!({
            "type": "array",
            "items": {
                "type": "object",
                "properties": {
                    "name": {"type": "string", "enum": plugins},
                    "count": {"type": "integer", "minimum": 0}
                },
                "required": ["name", "count"]
            },
            "maxItems": MAX_WORK_PLAN_PLUGINS
        });
    }
    schema
}

/// The offered scene words occupy `plugins`; object words occupy layer shapes.
#[must_use]
pub fn work_plan_response_schema_for_plugins(
    plugins: &[WorkPlanPlugin],
    language: ResolvedInstructionLanguage,
) -> Value {
    let scenes: Vec<_> = plugins
        .iter()
        .filter(|plugin| !plugin.object)
        .map(|plugin| plugin.written(language).to_owned())
        .collect();
    let mut schema = work_plan_response_schema_with_plugins(&scenes);
    if let Some(shapes) =
        schema["properties"]["layers"]["items"]["properties"]["shape"]["enum"].as_array_mut()
    {
        shapes.extend(
            plugins
                .iter()
                .filter(|plugin| plugin.object)
                .map(|plugin| json!(plugin.written(language))),
        );
    }
    schema
}

fn text(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::String(text) if text != UNSPECIFIED && !text.is_empty() => Some(text.clone()),
        Value::Null => None,
        Value::String(_) => None,
        other => Some(other.to_string()),
    }
}

/// Normalize a provider plan. Values outside the projected vocabulary or the
/// form's accepted set become unspecified; a layer without a known shape is
/// dropped. Every change is reported, and nothing here can stop a drawing.
#[must_use]
pub fn normalize_work_plan(raw: &Value) -> (WorkPlan, Vec<WorkPlanDiagnostic>) {
    normalize_work_plan_with_plugins(raw, &[])
}

/// Normalize a provider plan against the installed plugins. A plugin named by
/// its canonical name or an alias is kept under its canonical name; one that
/// is not installed, repeated, or over the limit is dropped and reported. An
/// entry is an object with `name` and `count`, or a bare name as plans had it
/// before counts. A positive count is kept for a plugin that receives one and
/// is otherwise dropped and reported; 0 means the description wrote none.
#[must_use]
pub fn normalize_work_plan_with_plugins(
    raw: &Value,
    plugins: &[WorkPlanPlugin],
) -> (WorkPlan, Vec<WorkPlanDiagnostic>) {
    let vocabulary = work_plan_vocabulary();
    let capabilities = work_plan_capabilities();
    let mut diagnostics = Vec::new();
    let mut note = |layer: Option<usize>, field: &str, value: String, reason: &'static str| {
        diagnostics.push(WorkPlanDiagnostic {
            layer,
            field: field.to_owned(),
            value,
            reason,
        });
    };
    let mut plan = WorkPlan::default();
    for (field, slot) in [
        ("ground", WorkPlanSlot::Ground),
        ("background", WorkPlanSlot::Color),
    ] {
        if let Some(value) = text(raw.get(field)) {
            if vocabulary.term(slot, &value).is_some() {
                if field == "ground" {
                    plan.ground = Some(value);
                } else {
                    plan.background = Some(value);
                }
            } else {
                note(None, field, value, "unknown_value");
            }
        }
    }
    for value in raw
        .get("plugins")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let (written, count) = match value {
            Value::Object(entry) => (text(entry.get("name")), entry.get("count")),
            other => (text(Some(other)), None),
        };
        let Some(written) = written else {
            continue;
        };
        let Some(plugin) = plugins
            .iter()
            .find(|plugin| !plugin.object && plugin.answers_to(&written))
        else {
            note(None, "plugins", written, "unknown_plugin");
            continue;
        };
        let name = plugin.name.clone();
        let count = match count {
            None | Some(Value::Null) => None,
            Some(value) => match value.as_u64() {
                Some(0) => None,
                Some(count) => Some(count),
                None => {
                    note(
                        None,
                        "plugins",
                        format!("{name}:{value}"),
                        "invalid_plugin_count",
                    );
                    None
                }
            },
        };
        if plan.plugins.iter().any(|call| call.name == name) {
            note(None, "plugins", name, "repeated_plugin");
        } else if plan.plugins.len() >= MAX_WORK_PLAN_PLUGINS {
            note(None, "plugins", name, "over_plugin_limit");
        } else {
            plan.plugins.push(WorkPlanPluginCall { name, count });
        }
    }
    let layers = raw
        .get("layers")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    for (index, layer) in layers.iter().enumerate() {
        let object = text(layer.get("shape")).and_then(|shape| {
            plugins
                .iter()
                .find(|plugin| plugin.object && plugin.answers_to(&shape))
        });
        let Some(shape) = text(layer.get("shape"))
            .filter(|shape| capabilities.forms.contains_key(shape) || object.is_some())
        else {
            note(
                Some(index),
                "shape",
                text(layer.get("shape")).unwrap_or_default(),
                "layer_without_known_shape",
            );
            continue;
        };
        let mut proportion = text(layer.get("proportion"));
        if object.is_some()
            && let Some(value) = proportion.take()
        {
            note(Some(index), "proportion", value, "unsupported_for_form");
        }
        if let Some(value) = &proportion
            && !capabilities.forms.contains_key(&format!("{shape}/{value}"))
        {
            note(
                Some(index),
                "proportion",
                value.clone(),
                "unsupported_for_form",
            );
            proportion = None;
        }
        let form = proportion
            .as_ref()
            .map_or_else(|| shape.clone(), |value| format!("{shape}/{value}"));
        let form = if object.is_some() {
            // v5 keeps the aspect in the object definition. All aspects
            // share the square's appearance capabilities.
            "square".to_owned()
        } else {
            form
        };
        let mut out = WorkPlanLayer {
            place: layer
                .get("place")
                .and_then(|v| serde_json::from_value(v.clone()).ok()),
            turn: layer
                .get("turn")
                .and_then(Value::as_f64)
                .filter(|v| {
                    (0.0..=359.999999).contains(v)
                        && !matches!(shape.as_str(), "point" | "line" | "free_line")
                })
                .and_then(serde_json::Number::from_f64),
            shape: object.map_or(shape, |plugin| plugin.name.clone()),
            proportion,
            ..WorkPlanLayer::default()
        };
        out.action = match text(layer.get("action")) {
            Some(action) if capabilities.accepts(&form, WorkPlanSlot::Action, &action) => action,
            other => {
                let fallback = ["place", "draw"]
                    .into_iter()
                    .find(|action| capabilities.accepts(&form, WorkPlanSlot::Action, action))
                    .unwrap_or("place")
                    .to_owned();
                note(
                    Some(index),
                    "action",
                    other.unwrap_or_default(),
                    "unsupported_for_form",
                );
                fallback
            }
        };
        out.count = match layer.get("count").and_then(Value::as_u64) {
            Some(count) if count >= 1 => {
                let clamped = count.min(u64::from(MAX_WORK_PLAN_COUNT));
                if clamped != count {
                    note(Some(index), "count", count.to_string(), "over_count_limit");
                }
                u32::try_from(clamped).unwrap_or(MAX_WORK_PLAN_COUNT)
            }
            _ => {
                note(
                    Some(index),
                    "count",
                    text(layer.get("count")).unwrap_or_default(),
                    "invalid_count",
                );
                1
            }
        };
        for slot in WorkPlanSlot::LAYER_ATTRIBUTES {
            let capabilities = if matches!(
                slot,
                WorkPlanSlot::Position | WorkPlanSlot::Angle | WorkPlanSlot::LineUpDirection
            ) {
                legacy_work_plan_capabilities()
            } else {
                capabilities
            };
            if slot == WorkPlanSlot::Action || (slot.field() == "size" && layer["size"].is_object())
            {
                continue;
            }
            let Some(value) = text(layer.get(slot.field())) else {
                continue;
            };
            if slot == WorkPlanSlot::MotionQuality && value == "still" {
                continue;
            }
            if object.is_some_and(|plugin| {
                matches!(
                    slot,
                    WorkPlanSlot::Color
                        | WorkPlanSlot::Tool
                        | WorkPlanSlot::Thinness
                        | WorkPlanSlot::Continuity
                        | WorkPlanSlot::Surface
                        | WorkPlanSlot::Handling
                        | WorkPlanSlot::Fineness
                        | WorkPlanSlot::Density
                        | WorkPlanSlot::Underlayer
                        | WorkPlanSlot::MotionQuality
                        | WorkPlanSlot::MotionAmplitude
                        | WorkPlanSlot::MotionSpacing
                        | WorkPlanSlot::Bleeding
                ) && !plugin.appearance_slots.contains(&slot)
            }) {
                note(Some(index), slot.field(), value, "unsupported_for_form");
            } else if vocabulary.term(slot, &value).is_none() {
                note(Some(index), slot.field(), value, "unknown_value");
            } else if capabilities
                .forms
                .get(&form)
                .is_none_or(|slots| slots.contains_key(&slot))
                && !capabilities.accepts(&form, slot, &value)
            {
                note(Some(index), slot.field(), value, "unsupported_for_form");
            } else {
                out.attributes.insert(slot, value);
            }
        }
        if out.action != "line_up"
            && let Some(value) = out.attributes.remove(&WorkPlanSlot::LineUpDirection)
        {
            note(Some(index), "line_up_direction", value, "requires_line_up");
        }
        if out.attribute(WorkPlanSlot::MotionQuality).is_none() {
            for slot in [WorkPlanSlot::MotionAmplitude, WorkPlanSlot::MotionSpacing] {
                if let Some(value) = out.attributes.remove(&slot) {
                    note(Some(index), slot.field(), value, "requires_motion_quality");
                }
            }
        }
        // A fineness or underlayer word says how a named texture is laid
        // (DDL 24), so a layer without one takes neither.
        if out
            .attribute(WorkPlanSlot::Surface)
            .is_none_or(|surface| !texture_surfaces().iter().any(|texture| texture == surface))
        {
            for slot in [
                WorkPlanSlot::Fineness,
                WorkPlanSlot::Density,
                WorkPlanSlot::Underlayer,
            ] {
                if let Some(value) = out.attributes.remove(&slot) {
                    note(Some(index), slot.field(), value, "requires_texture");
                }
            }
        }
        // The digital tool draws a mark with neither a fill nor a textured face from grid
        // cells whose tone does not follow the handling, and the compiler leaves the word
        // out (Saijiki v4); the plan does not print it there.
        if out.attribute(WorkPlanSlot::Tool) == Some("digital")
            && digital_mark_is_bare(&out)
            && let Some(value) = out.attributes.remove(&WorkPlanSlot::Handling)
        {
            note(Some(index), "handling", value, "unsupported_for_tool");
        }
        if layer.get("turn").is_some() && out.turn.is_none() {
            note(
                Some(index),
                "turn",
                layer["turn"].to_string(),
                "unsupported_for_form",
            );
        }
        if let Some(raw) = layer.get("size").filter(|v| v.is_object()) {
            if let Some(size) = NumericSize::for_layer(raw, &out, object.is_some()) {
                out.size = Some(size);
            } else {
                note(Some(index), "size", raw.to_string(), "unsupported_for_form");
            }
        }
        plan.layers.push(out);
    }
    (plan, diagnostics)
}

fn surface(slot: WorkPlanSlot, id: &str, language: ResolvedInstructionLanguage) -> String {
    work_plan_vocabulary()
        .term(slot, id)
        .map_or_else(String::new, |term| match language {
            ResolvedInstructionLanguage::Ja => term.ja.clone(),
            ResolvedInstructionLanguage::En => term.en.clone(),
        })
}

fn ja_modifier(surface: &str) -> String {
    // Adjectival core forms attach directly; noun forms take の, which a form
    // such as 特大の already carries (I-709).
    let no = MarkerId::JaNo.surface();
    if surface.ends_with('な') || surface.ends_with('い') || surface.ends_with(no) {
        surface.to_owned()
    } else {
        format!("{surface}{no}")
    }
}

/// The mark works printed from Build 1155 to Build 1163 carry before a range the
/// composition step chose. The compiler keeps it unread with the words after it;
/// ranges are no longer printed with it (the author's decision of 2026-10-05), and
/// another composition moves every numeric range whether it carries the mark or not.
pub const COMPOSITION_MARK_JA: &str = "［構図］";
pub const COMPOSITION_MARK_EN: &str = "[composition]";

/// A range the composition step placed a layer in: the words that name it in each
/// language and its bounds (left, top, right, bottom; y = 0 at the top), each an
/// exact fraction `(numerator, denominator)`.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ComposedRange {
    pub words_ja: String,
    pub words_en: String,
    pub bounds: [(u32, u32); 4],
}

impl ComposedRange {
    /// The range as the visible DDL writes it, from its words to the closing
    /// parenthesis (the printer writes the same text; in English after `at the`).
    #[must_use]
    pub fn written(&self, language: ResolvedInstructionLanguage) -> String {
        match language {
            ResolvedInstructionLanguage::Ja => format!(
                "{}（横{}〜{}、縦{}〜{}）",
                self.words_ja,
                self.bound(0),
                self.bound(2),
                self.bound(1),
                self.bound(3)
            ),
            ResolvedInstructionLanguage::En => format!(
                "{} (horizontal {} to {}, vertical {} to {})",
                self.words_en,
                self.bound(0),
                self.bound(2),
                self.bound(1),
                self.bound(3)
            ),
        }
    }

    fn bound(&self, index: usize) -> String {
        let (numerator, denominator) = self.bounds[index];
        if denominator == 1 {
            numerator.to_string()
        } else {
            format!("{numerator}/{denominator}")
        }
    }
}

/// A place the laws stage writes in numbers (stage B-2c) instead of a place
/// word or a composed range, in canvas fractions (x from the left, y from the
/// top): a point, the two ends of a row or of one line, or a range.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NumericPlace {
    Point {
        at: [f64; 2],
    },
    Segment {
        from: [f64; 2],
        to: [f64; 2],
    },
    /// Left, top, right, bottom.
    Range {
        bounds: [f64; 4],
    },
}

impl NumericPlace {
    /// `画面の横0.382、縦0.5の位置に、`: the place with the words after it.
    fn written_ja(self) -> String {
        match self {
            Self::Point { at: [x, y] } => {
                format!("画面の横{}、縦{}の位置に、", number(x), number(y))
            }
            Self::Segment {
                from: [x0, y0],
                to: [x1, y1],
            } => format!(
                "画面の横{}、縦{}から横{}、縦{}まで、",
                number(x0),
                number(y0),
                number(x1),
                number(y1)
            ),
            Self::Range {
                bounds: [left, top, right, bottom],
            } => format!(
                "画面の横{}〜{}、縦{}〜{}の範囲に、",
                number(left),
                number(right),
                number(top),
                number(bottom)
            ),
        }
    }

    /// ` at horizontal 0.382, vertical 0.5`: the place as the sentence ends.
    fn written_en(self) -> String {
        match self {
            Self::Point { at: [x, y] } => {
                format!(" at horizontal {}, vertical {}", number(x), number(y))
            }
            Self::Segment {
                from: [x0, y0],
                to: [x1, y1],
            } => format!(
                " from horizontal {}, vertical {} to horizontal {}, vertical {}",
                number(x0),
                number(y0),
                number(x1),
                number(y1)
            ),
            Self::Range {
                bounds: [left, top, right, bottom],
            } => format!(
                " in the range horizontal {} to {}, vertical {} to {}",
                number(left),
                number(right),
                number(top),
                number(bottom)
            ),
        }
    }
}

/// A size the laws stage writes in numbers, in canvas short-edge units: before
/// the layer's words in Japanese, after its noun in English. The form is the
/// one the layer's shape reads (a circle's radius, an arc's chord and sagitta).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NumericSize {
    Width { width: f64 },
    Diameter { diameter: f64 },
    Radius { radius: f64 },
    WidthHeight { width: f64, height: f64 },
    Side { side: f64 },
    ChordSagitta { chord: f64, sagitta: f64 },
    Length { length: f64 },
}

impl NumericSize {
    // Typed responses share the same dimensions as law and color output.
    // Keep only the keys consumed by the chosen shape.
    fn for_layer(raw: &Value, layer: &WorkPlanLayer, object: bool) -> Option<Value> {
        let size: Self = serde_json::from_value(raw.clone()).ok()?;
        let valid = match size {
            Self::Radius { .. } | Self::Diameter { .. } => {
                matches!(layer.shape.as_str(), "circle" | "point" | "polygon")
            }
            Self::WidthHeight { .. } => {
                object
                    || matches!(
                        layer.shape.as_str(),
                        "square" | "triangle" | "ellipse" | "cloudform"
                    )
            }
            Self::Width { .. } => {
                layer.shape == "arc" && layer.proportion.as_deref() == Some("crescent")
            }
            Self::Side { .. } => layer.shape == "square",
            Self::Length { .. } => {
                matches!(layer.shape.as_str(), "line" | "free_line")
                    && !(layer.count == 1
                        && layer.place.as_ref().is_some_and(|p| p.kind == "segment"))
            }
            Self::ChordSagitta { chord, sagitta } => {
                layer.shape == "arc"
                    && sagitta <= chord / 2.0
                    && match layer.proportion.as_deref() {
                        Some("semicircle") => (chord - 2.0 * sagitta).abs() < 1e-9,
                        Some("crescent") => false,
                        _ => true,
                    }
            }
        };
        let value = serde_json::to_value(size).ok()?;
        (valid
            && value.as_object()?.iter().all(|(k, v)| {
                k == "kind" || v.as_f64().is_some_and(|d| number(d) != "0" && d > 0.0)
            }))
        .then_some(value)
    }

    fn written_ja(self) -> String {
        match self {
            Self::Diameter { diameter } => format!("直径{}の", number(diameter)),
            Self::Radius { radius } => format!("半径{}の", number(radius)),
            Self::WidthHeight { width, height } => {
                format!("幅{}、高さ{}の", number(width), number(height))
            }
            Self::Width { width } => format!("幅{}の", number(width)),
            Self::Side { side } => format!("一辺{}の", number(side)),
            Self::ChordSagitta { chord, sagitta } => {
                let (chord, sagitta) = written_chord_sagitta(chord, sagitta);
                format!("弦長{chord}、矢高{sagitta}の")
            }
            Self::Length { length } => format!("長さ{}の", number(length)),
        }
    }

    fn written_en(self) -> String {
        match self {
            Self::Diameter { diameter } => format!("diameter {}", number(diameter)),
            Self::Radius { radius } => format!("radius {}", number(radius)),
            Self::WidthHeight { width, height } => {
                format!("width {}, height {}", number(width), number(height))
            }
            Self::Width { width } => format!("width {}", number(width)),
            Self::Side { side } => format!("side length {}", number(side)),
            Self::ChordSagitta { chord, sagitta } => {
                let (chord, sagitta) = written_chord_sagitta(chord, sagitta);
                format!("chord {chord}, sagitta {sagitta}")
            }
            Self::Length { length } => format!("length {}", number(length)),
        }
    }
}

/// What the laws and color stages write in numbers for one layer: its place,
/// its size, its turn, the colors its marks take in turn, its fade and the
/// polygon it is drawn as. The layer's own words are edited before printing (a
/// numeric size drops the size word, a row has no line-up direction, a turn has
/// no angle word).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NumericWriting {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<NumericPlace>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<NumericSize>,
    /// The degrees the marks turn, clockwise (stage B-4a): `回転30度の` after a
    /// numeric size in Japanese, `rotated 30 degrees` after it in English.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn: Option<f64>,
    /// The colors the marks take in their order, written instead of the color
    /// word, after the place in Japanese and at the end in English: two
    /// alternate (`白と青を交互にして、`, `, alternating white and blue`), and
    /// three or more repeat in order (`白・青・灰の順に繰り返して、`,
    /// `, repeating white, blue, and gray in order`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cycle: Option<Vec<inku_score::Color>>,
    /// The colors shift once through the marks in their order instead of
    /// repeating (DDL 23): `黄・橙・赤の順に段々に移して、`,
    /// `, shifting through yellow, orange, and red in order`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shift: bool,
    /// The way the marks fade (DDL 23): `左から右へ薄れさせて、` after the
    /// colors in Japanese, and `, fading from left to right` at the end in
    /// English.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fade: Option<crate::FadeDirection>,
    /// The sides of the regular polygon the layer is drawn as (5 to 8), written
    /// as its own noun (`六角形`, `hexagon`) instead of the layer's shape word.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sides: Option<u8>,
}

/// The nouns of the regular polygons a work plan has no shape word for, from
/// five sides to eight. English reads them in the singular only.
const POLYGON_NOUNS: [(u8, &str, &str); 4] = [
    (5, "五角形", "pentagon"),
    (6, "六角形", "hexagon"),
    (7, "七角形", "heptagon"),
    (8, "八角形", "octagon"),
];

fn polygon_noun(sides: u8, language: ResolvedInstructionLanguage) -> Option<&'static str> {
    POLYGON_NOUNS
        .iter()
        .find(|(count, _, _)| *count == sides)
        .map(|(_, ja, en)| match language {
            ResolvedInstructionLanguage::Ja => *ja,
            ResolvedInstructionLanguage::En => *en,
        })
}

pub use crate::numeric_range::number_text as number;

/// An arc's chord and sagitta as the laws stage writes them. An arc's compile
/// takes a sagitta of at most half the chord, and a semicircle's sagitta, half
/// its chord, can round above the half of the written chord when each number
/// is rounded alone (chord `0.093457`, sagitta `0.046729`): the sagitta is then
/// written as that half cut to six decimals (`0.046728`).
fn written_chord_sagitta(chord: f64, sagitta: f64) -> (String, String) {
    let (chord, sagitta) = (number(chord), number(sagitta));
    match (millionths(&chord), millionths(&sagitta)) {
        (Some(whole), Some(part)) if part > whole / 2 => {
            let half = (whole / 2) as f64 / 1_000_000.0;
            (chord, number(half))
        }
        _ => (chord, sagitta),
    }
}

/// A number `number` wrote, in millionths; none for a negative one.
fn millionths(written: &str) -> Option<i64> {
    if written.starts_with('-') {
        return None;
    }
    let (whole, fraction) = written.split_once('.').unwrap_or((written, ""));
    let fraction = format!("{fraction:0<6}");
    if fraction.len() != 6 {
        return None;
    }
    whole
        .parse::<i64>()
        .ok()?
        .checked_mul(1_000_000)?
        .checked_add(fraction.parse::<i64>().ok()?)
}

fn print_layer_ja(
    layer: &WorkPlanLayer,
    range: Option<&ComposedRange>,
    numeric: Option<&NumericWriting>,
    object: Option<&WorkPlanPlugin>,
) -> String {
    let ja = ResolvedInstructionLanguage::Ja;
    let no = MarkerId::JaNo.surface();
    let mut out = String::new();
    if let Some(place) = numeric.and_then(|numeric| numeric.place) {
        out.push_str(&place.written_ja());
    } else if let Some(p) = &layer.place {
        out.push_str(&p.written(true));
    } else if let Some(range) = range {
        out.push_str(&format!(
            "{}（横{}〜{}、縦{}〜{}）",
            range.words_ja,
            range.bound(0),
            range.bound(2),
            range.bound(1),
            range.bound(3)
        ));
        out.push_str(MarkerId::JaNi.surface());
        out.push('、');
    } else if let Some(place) = layer.attribute(WorkPlanSlot::Position) {
        out.push_str(&surface(WorkPlanSlot::Position, place, ja));
        out.push_str(MarkerId::JaNi.surface());
        out.push('、');
    }
    // The colors the marks take in turn say the color of every mark, before its
    // noun phrase, and a fade follows them.
    let cycle = numeric.and_then(|numeric| numeric.cycle.as_deref());
    if let Some(colors) = cycle {
        let words = colors
            .iter()
            .map(|color| surface(WorkPlanSlot::Color, color.as_str(), ja))
            .collect::<Vec<_>>();
        out.push_str(&match (
            numeric.is_some_and(|numeric| numeric.shift),
            words.as_slice(),
        ) {
            (false, [first, second]) => format!("{first}と{second}を交互にして、"),
            (false, _) => format!("{}の順に繰り返して、", words.join("・")),
            (true, _) => format!("{}の順に段々に移して、", words.join("・")),
        });
    }
    if let Some(fade) = numeric.and_then(|numeric| numeric.fade) {
        out.push_str(fade.written_ja());
        out.push('、');
    }
    // A numeric size heads the noun phrase, before every word of the layer, and
    // a numeric angle follows it.
    if let Some(size) = numeric
        .and_then(|numeric| numeric.size)
        .or_else(|| serde_json::from_value(layer.size.clone()?).ok())
    {
        out.push_str(&size.written_ja());
    }
    if let Some(turn) = numeric
        .and_then(|numeric| numeric.turn)
        .or_else(|| layer.turn.as_ref()?.as_f64())
    {
        out.push_str(&format!("回転{}度の", number(turn)));
    }
    if let Some(quality) = layer.attribute(WorkPlanSlot::MotionQuality) {
        for slot in [WorkPlanSlot::MotionAmplitude, WorkPlanSlot::MotionSpacing] {
            if let Some(value) = layer.attribute(slot) {
                out.push_str(&surface(slot, value, ja));
            }
        }
        out.push_str(&surface(WorkPlanSlot::MotionQuality, quality, ja));
    }
    if let Some(bleeding) = layer.attribute(WorkPlanSlot::Bleeding) {
        out.push_str(&surface(WorkPlanSlot::Bleeding, bleeding, ja));
        out.push_str(no);
    }
    // The fineness and underlayer words (DDL 24) go before the texture they
    // lay, and the handling then follows the texture (「下塗りの細かい点描の薄い
    // 円」), so that two attributive adjectives do not stand in a row (「薄い細かい
    // 点描の」) and the handling is not read as the underlayer's alone.
    let lays_texture = layer.attribute(WorkPlanSlot::Fineness).is_some()
        || layer.attribute(WorkPlanSlot::Density).is_some()
        || layer.attribute(WorkPlanSlot::Underlayer).is_some();
    let order: &[WorkPlanSlot] = if lays_texture {
        &[
            WorkPlanSlot::Color,
            WorkPlanSlot::Thinness,
            WorkPlanSlot::Tool,
            WorkPlanSlot::Continuity,
            WorkPlanSlot::Underlayer,
            // 「細かい密な点描」: the size, then the packing (Saijiki v4).
            WorkPlanSlot::Fineness,
            WorkPlanSlot::Density,
            WorkPlanSlot::Surface,
            WorkPlanSlot::Handling,
            WorkPlanSlot::Angle,
        ]
    } else {
        &[
            WorkPlanSlot::Color,
            WorkPlanSlot::Thinness,
            WorkPlanSlot::Tool,
            WorkPlanSlot::Continuity,
            WorkPlanSlot::Handling,
            WorkPlanSlot::Surface,
            WorkPlanSlot::Angle,
        ]
    };
    for &slot in order {
        if slot == WorkPlanSlot::Color && cycle.is_some() || handling_unseen(layer, slot) {
            continue;
        }
        if let Some(value) = layer.attribute(slot) {
            out.push_str(&ja_modifier(&surface(slot, value, ja)));
        }
    }
    if let Some(proportion) = &layer.proportion {
        out.push_str(&surface(WorkPlanSlot::Proportion, proportion, ja));
        out.push_str(no);
    }
    if let Some(size) = layer.attribute(WorkPlanSlot::Size) {
        out.push_str(&ja_modifier(&surface(WorkPlanSlot::Size, size, ja)));
    }
    match numeric
        .and_then(|numeric| numeric.sides)
        .and_then(|sides| polygon_noun(sides, ja))
    {
        Some(polygon) => out.push_str(polygon),
        None => out.push_str(&object.map_or_else(
            || surface(WorkPlanSlot::Shape, &layer.shape, ja),
            |plugin| plugin.written(ja).to_owned(),
        )),
    }
    out.push_str(MarkerId::JaWo.surface());
    if let Some(direction) = layer.attribute(WorkPlanSlot::LineUpDirection) {
        out.push_str(&surface(WorkPlanSlot::LineUpDirection, direction, ja));
        out.push_str(MarkerId::JaNi.surface());
    }
    out.push_str(&format!(
        "{}{}",
        layer.count,
        object
            .and_then(|plugin| plugin.counter)
            .unwrap_or_default()
            .japanese()
    ));
    out.push_str(&surface(WorkPlanSlot::Action, &layer.action, ja));
    out.push('。');
    out
}

fn print_layer_en(
    layer: &WorkPlanLayer,
    range: Option<&ComposedRange>,
    numeric: Option<&NumericWriting>,
    object: Option<&WorkPlanPlugin>,
) -> String {
    let en = ResolvedInstructionLanguage::En;
    let mut words: Vec<String> = Vec::new();
    if let Some(quality) = layer.attribute(WorkPlanSlot::MotionQuality) {
        // Amplitude and wave spacing words are adverbs (narrowly, loosely).
        for slot in [WorkPlanSlot::MotionAmplitude, WorkPlanSlot::MotionSpacing] {
            if let Some(value) = layer.attribute(slot) {
                words.push(surface(slot, value, en));
            }
        }
        words.push(surface(WorkPlanSlot::MotionQuality, quality, en));
    }
    if let Some(bleeding) = layer.attribute(WorkPlanSlot::Bleeding) {
        words.push(surface(WorkPlanSlot::Bleeding, bleeding, en));
    }
    let cycle = numeric.and_then(|numeric| numeric.cycle.as_deref());
    // The underlayer and fineness words (DDL 24) stand right before the
    // texture they lay.
    for slot in [
        WorkPlanSlot::Color,
        WorkPlanSlot::Thinness,
        WorkPlanSlot::Tool,
        WorkPlanSlot::Continuity,
        WorkPlanSlot::Handling,
        WorkPlanSlot::Underlayer,
        WorkPlanSlot::Fineness,
        WorkPlanSlot::Density,
        WorkPlanSlot::Surface,
        WorkPlanSlot::Angle,
    ] {
        if slot == WorkPlanSlot::Color && cycle.is_some() || handling_unseen(layer, slot) {
            continue;
        }
        if let Some(value) = layer.attribute(slot) {
            words.push(surface(slot, value, en));
        }
    }
    if let Some(proportion) = &layer.proportion {
        words.push(surface(WorkPlanSlot::Proportion, proportion, en));
    }
    if let Some(size) = layer.attribute(WorkPlanSlot::Size) {
        words.push(surface(WorkPlanSlot::Size, size, en));
    }
    match numeric
        .and_then(|numeric| numeric.sides)
        .and_then(|sides| polygon_noun(sides, en))
    {
        // A polygon's noun is read in the singular whatever the count.
        Some(polygon) => words.push(polygon.to_owned()),
        None => {
            let head = object.map_or_else(
                || surface(WorkPlanSlot::Shape, &layer.shape, en),
                |plugin| plugin.written(en).to_owned(),
            );
            words.push(if layer.count > 1 && object.is_none() {
                format!("{head}s")
            } else {
                head
            });
        }
    }
    // A numeric size follows the noun it measures, and a numeric angle follows it.
    if let Some(size) = numeric
        .and_then(|numeric| numeric.size)
        .or_else(|| serde_json::from_value(layer.size.clone()?).ok())
    {
        words.push(size.written_en());
    }
    if let Some(turn) = numeric
        .and_then(|numeric| numeric.turn)
        .or_else(|| layer.turn.as_ref()?.as_f64())
    {
        #[allow(clippy::float_cmp)]
        let unit = if turn == 1.0 { "degree" } else { "degrees" };
        words.push(format!("rotated {} {unit}", number(turn)));
    }
    let action = surface(WorkPlanSlot::Action, &layer.action, en);
    let mut action = action.replace('-', " ");
    if let Some(first) = action.get_mut(0..1) {
        first.make_ascii_uppercase();
    }
    let count = if layer.count > 1 {
        layer.count.to_string()
    } else {
        "one".to_owned()
    };
    let mut out = format!("{action} {count} {}", words.join(" "));
    if let Some(direction) = layer.attribute(WorkPlanSlot::LineUpDirection) {
        // Line-up direction is the direction word's adverb form.
        out.push_str(&format!(
            " {}ly",
            surface(WorkPlanSlot::LineUpDirection, direction, en)
        ));
    }
    if let Some(place) = numeric.and_then(|numeric| numeric.place) {
        out.push_str(&place.written_en());
    } else if let Some(p) = &layer.place {
        out.push_str(&p.written(false));
    } else if let Some(range) = range {
        out.push_str(&format!(
            " at the {} (horizontal {} to {}, vertical {} to {})",
            range.words_en,
            range.bound(0),
            range.bound(2),
            range.bound(1),
            range.bound(3)
        ));
    } else if let Some(place) = layer.attribute(WorkPlanSlot::Position) {
        out.push_str(&format!(
            " at the {}",
            surface(WorkPlanSlot::Position, place, en)
        ));
    }
    if let Some(colors) = cycle {
        let words = colors
            .iter()
            .map(|color| surface(WorkPlanSlot::Color, color.as_str(), en))
            .collect::<Vec<_>>();
        out.push_str(&match (
            numeric.is_some_and(|numeric| numeric.shift),
            words.as_slice(),
        ) {
            (false, [first, second]) => format!(", alternating {first} and {second}"),
            (false, _) => format!(", repeating {} in order", english_series(&words)),
            (true, _) => format!(", shifting through {} in order", english_series(&words)),
        });
    }
    if let Some(fade) = numeric.and_then(|numeric| numeric.fade) {
        out.push_str(", ");
        out.push_str(fade.written_en());
    }
    // A sentence that ends in its numeric place's whole number writes it with
    // one decimal (`vertical 1.0.`): before DDL engine 71 the numeric range
    // reader took a period right after a whole number for a decimal point, and
    // a host's older core still reads the printed DDL.
    let ends_in_place = cycle.is_none()
        && numeric.is_some_and(|numeric| numeric.place.is_some() && numeric.fade.is_none());
    if ends_in_place && ends_in_whole_number(&out) {
        out.push_str(".0");
    }
    out.push('.');
    out
}

/// Whether a sentence ends in a whole number (`vertical 1`), not in a decimal
/// (`0.5`) or a fraction.
fn ends_in_whole_number(text: &str) -> bool {
    text.rsplit(' ')
        .next()
        .is_some_and(|word| !word.is_empty() && word.bytes().all(|byte| byte.is_ascii_digit()))
}

/// English items in a series: `a and b`, or `a, b, and c`.
fn english_series(words: &[String]) -> String {
    match words {
        [] => String::new(),
        [only] => only.clone(),
        [first, second] => format!("{first} and {second}"),
        [init @ .., last] => format!("{}, and {last}", init.join(", ")),
    }
}

/// The plan words a printed value came from, keyed by the semantic ID the
/// compiler reads back, for the slots a plan writes in Saijiki words.
fn plan_ids_by_semantic_id() -> &'static BTreeMap<WorkPlanSlot, BTreeMap<String, String>> {
    static TABLES: OnceLock<BTreeMap<WorkPlanSlot, BTreeMap<String, String>>> = OnceLock::new();
    TABLES.get_or_init(|| {
        let mut tables: BTreeMap<WorkPlanSlot, BTreeMap<String, String>> = BTreeMap::new();
        for (slot, key) in [
            (WorkPlanSlot::Shape, "katachi"),
            (WorkPlanSlot::Proportion, "wariai"),
            (WorkPlanSlot::Action, "ugoki"),
            (WorkPlanSlot::Position, "basho"),
            (WorkPlanSlot::Color, "iro"),
            (WorkPlanSlot::Surface, "omote"),
            (WorkPlanSlot::LineUpDirection, "katamuki"),
            (WorkPlanSlot::Tool, "tezawari"),
            (WorkPlanSlot::Continuity, "tsuranari"),
            (WorkPlanSlot::Angle, "katamuki"),
            (WorkPlanSlot::Handling, "sabaki"),
            (WorkPlanSlot::Fineness, "kime"),
            (WorkPlanSlot::Ground, "ji"),
        ] {
            for (canonical, term) in saijiki_terms(key) {
                tables
                    .entry(kime_slot(slot, &canonical))
                    .or_default()
                    .insert(canonical, term.id);
            }
        }
        for (slot, canonical, term) in moved_terms() {
            tables.entry(slot).or_default().insert(canonical, term.id);
        }
        for (canonical, term) in saijiki_terms("yuragi") {
            let slot = match classify_fluctuation_dimension(&canonical) {
                Some(FluctuationDimension::Amplitude) => WorkPlanSlot::MotionAmplitude,
                Some(FluctuationDimension::Frequency) => WorkPlanSlot::MotionSpacing,
                Some(FluctuationDimension::Quality) => WorkPlanSlot::MotionQuality,
                Some(FluctuationDimension::Spread) => WorkPlanSlot::Bleeding,
                None => continue,
            };
            tables.entry(slot).or_default().insert(canonical, term.id);
        }
        tables
    })
}

fn plan_id(slot: WorkPlanSlot, term: &crate::SemanticTerm) -> Option<String> {
    plan_ids_by_semantic_id()
        .get(&slot)?
        .get(&term.identity.id)
        .cloned()
}

/// The plan's size word for a parsed relative scale (its English surface).
fn plan_size_id(value: CoreModifierValue) -> Option<String> {
    current_modifier_forms(ResolvedInstructionLanguage::En)
        .relative_scale
        .iter()
        .find(|(_, candidate)| *candidate == value)
        .map(|(surface, _)| canonical_wire_id(surface))
        .filter(|id| {
            work_plan_vocabulary()
                .terms(WorkPlanSlot::Size)
                .iter()
                .any(|term| term.id == *id)
        })
}

/// The plan's thinness word for a parsed thinness (its English surface).
fn plan_thinness_id(value: CoreModifierValue) -> Option<String> {
    current_modifier_forms(ResolvedInstructionLanguage::En)
        .thinness
        .iter()
        .find(|(_, candidate)| *candidate == value)
        .map(|(surface, _)| canonical_wire_id(surface))
        .filter(|id| {
            work_plan_vocabulary()
                .terms(WorkPlanSlot::Thinness)
                .iter()
                .any(|term| term.id == *id)
        })
}

/// The layer a compiled instruction was printed from, with every word a plan
/// writes: [`composition_layer`]'s, and the tool, thinness, continuity,
/// handling, fineness, underlayer, angle, motion and bleeding words. The laws stage reads a saved
/// work's instructions back with it (2026-10-20), so that a layer it changes
/// is printed again with all of its words. `None` for an instruction a plan
/// does not write, also one with a numeric size.
#[must_use]
pub fn plan_layer(instruction: &crate::SemanticInstruction) -> Option<WorkPlanLayer> {
    let entity = &instruction.entity;
    let object = matches!(&entity.head, crate::SemanticHead::MacroInvocation(head) if head.object_aspect.is_some());
    if !object
        && (entity.explicit_geometry.is_some()
            || !entity.additional_explicit_geometries.is_empty()
            || !entity.additional_width_extents.is_empty())
    {
        return None;
    }
    let mut layer = composition_layer(instruction)?;
    for (slot, term) in [
        (WorkPlanSlot::Tool, entity.touch.as_ref()),
        (WorkPlanSlot::Continuity, entity.continuity.as_ref()),
        (WorkPlanSlot::Angle, entity.angle.as_ref()),
        (WorkPlanSlot::Handling, entity.surface.intensity.as_ref()),
        (WorkPlanSlot::Fineness, entity.surface.fineness.as_ref()),
        (WorkPlanSlot::Density, entity.surface.density.as_ref()),
        (WorkPlanSlot::Underlayer, entity.surface.underlayer.as_ref()),
        (
            WorkPlanSlot::MotionQuality,
            entity.fluctuation.quality.as_ref(),
        ),
        (
            WorkPlanSlot::MotionAmplitude,
            entity.fluctuation.amplitude.as_ref(),
        ),
        (
            WorkPlanSlot::MotionSpacing,
            entity.fluctuation.frequency.as_ref(),
        ),
        (WorkPlanSlot::Bleeding, entity.fluctuation.spread.as_ref()),
    ] {
        if let Some(term) = term {
            layer.attributes.insert(slot, plan_id(slot, term)?);
        }
    }
    if let Some(thinness) = &entity.thinness {
        layer
            .attributes
            .insert(WorkPlanSlot::Thinness, plan_thinness_id(thinness.value)?);
    }
    Some(layer)
}

/// The plan's ground word for a compiled ground sentence.
#[must_use]
pub fn plan_ground(ground: &crate::SemanticTerm) -> Option<String> {
    plan_id(WorkPlanSlot::Ground, ground)
}

/// The layer a compiled instruction was printed from, limited to what the
/// composition reads: form, action, count, place, size, colour, surface and
/// line-up direction. An alternate composition reads these from the visible
/// instructions alone (draw-system05, 2026-10-04). `None` for an instruction a
/// plan does not write: a scene Macro word, a relation, a sequence, a fill of a
/// shape, a numeric point, segment or angle, a fade, or a value outside the
/// plan's words.
#[must_use]
pub fn composition_layer(instruction: &crate::SemanticInstruction) -> Option<WorkPlanLayer> {
    let entity = &instruction.entity;
    let (shape, object_aspect) = match &entity.head {
        crate::SemanticHead::Primitive(head) => (plan_id(WorkPlanSlot::Shape, head)?, None),
        crate::SemanticHead::MacroInvocation(head) => {
            (head.qualified_name.clone(), Some(head.object_aspect?))
        }
    };
    if instruction.relation.is_some()
        || instruction.sequence.is_some()
        || instruction.fill_target.is_some()
        || (entity.numeric_position.is_some() && object_aspect.is_none())
        || entity.numeric_segment.is_some()
        || entity.numeric_angle.is_some()
        || entity.fade.is_some()
        || !entity.additional_relative_scales.is_empty()
    {
        return None;
    }
    let action = plan_id(WorkPlanSlot::Action, instruction.action.as_ref()?)?;
    let proportions: Vec<&crate::SemanticTerm> = [
        entity.proportion.aspect.as_ref(),
        entity.proportion.width_extent.as_ref(),
        entity.proportion.arc_form.as_ref(),
    ]
    .into_iter()
    .flatten()
    .collect();
    let proportion = match proportions.as_slice() {
        [] => object_aspect.map(|(width, height)| match width.cmp(&height) {
            std::cmp::Ordering::Greater => "wide".to_owned(),
            std::cmp::Ordering::Less => "tall".to_owned(),
            std::cmp::Ordering::Equal => "square".to_owned(),
        }),
        [term] => Some(plan_id(WorkPlanSlot::Proportion, term)?),
        _ => return None,
    };
    let count = match &entity.quantity {
        Some(quantity) => u32::try_from(quantity.value).ok()?,
        None => 1,
    };
    let mut attributes = BTreeMap::new();
    if let Some(place) = &instruction.position {
        attributes.insert(
            WorkPlanSlot::Position,
            plan_id(WorkPlanSlot::Position, place)?,
        );
    }
    if let Some(scale) = &entity.relative_scale {
        attributes.insert(WorkPlanSlot::Size, plan_size_id(scale.value)?);
    }
    if let Some(color) = &entity.color {
        attributes.insert(WorkPlanSlot::Color, plan_id(WorkPlanSlot::Color, color)?);
    }
    if let Some(surface) = &entity.surface.quality {
        attributes.insert(
            WorkPlanSlot::Surface,
            plan_id(WorkPlanSlot::Surface, surface)?,
        );
    }
    if let Some(direction) = &instruction.layout_direction {
        attributes.insert(
            WorkPlanSlot::LineUpDirection,
            plan_id(WorkPlanSlot::LineUpDirection, direction)?,
        );
    }
    Some(WorkPlanLayer {
        shape,
        proportion,
        action,
        count,
        attributes,
        ..WorkPlanLayer::default()
    })
}

/// The plan's colour word for a compiled background (the field a composition
/// weighs marks against).
#[must_use]
pub fn composition_background(background: &crate::SemanticBackground) -> Option<String> {
    plan_id(WorkPlanSlot::Color, &background.color)
}

/// Print a normalized plan as visible DDL in the requested language.
#[must_use]
pub fn print_work_plan(plan: &WorkPlan, language: ResolvedInstructionLanguage) -> String {
    print_work_plan_with_plugins(plan, language, &[])
}

/// Print a plan, writing each plugin by the name its language reads: the
/// Japanese alias in Japanese DDL, the canonical name in English DDL.
#[must_use]
pub fn print_work_plan_with_plugins(
    plan: &WorkPlan,
    language: ResolvedInstructionLanguage,
    plugins: &[WorkPlanPlugin],
) -> String {
    print_work_plan_composed(plan, language, plugins, &[])
}

/// Print a plan whose layers the composition step placed: a layer with a range is
/// written with its range (words and numbers) instead of a place word. Layers
/// past the end of `ranges`, or with `None`, keep their own place.
#[must_use]
pub fn print_work_plan_composed(
    plan: &WorkPlan,
    language: ResolvedInstructionLanguage,
    plugins: &[WorkPlanPlugin],
    ranges: &[Option<ComposedRange>],
) -> String {
    print_work_plan_composed_with_joints(plan, language, plugins, ranges, &[])
}

/// [`print_work_plan_composed`] with the joint relation each layer is joined to
/// the previous one by (a Score relation type such as `resting_on`): its
/// sentence ends with the relation's Saijiki phrase. Layers past the end of
/// `joints`, or with `None`, have no joint.
#[must_use]
pub fn print_work_plan_composed_with_joints(
    plan: &WorkPlan,
    language: ResolvedInstructionLanguage,
    plugins: &[WorkPlanPlugin],
    ranges: &[Option<ComposedRange>],
    joints: &[Option<&str>],
) -> String {
    print_work_plan_with_numbers(plan, language, plugins, ranges, joints, &[])
}

/// [`print_work_plan_composed_with_joints`] with what the laws stage writes in
/// numbers for each layer (stage B-2c): a numeric place replaces the layer's
/// range or place word, and a numeric size heads its words in Japanese and
/// follows its noun in English. Layers past the end of `numeric`, or with
/// `None`, print as the composition prints them.
#[must_use]
pub fn print_work_plan_with_numbers(
    plan: &WorkPlan,
    language: ResolvedInstructionLanguage,
    plugins: &[WorkPlanPlugin],
    ranges: &[Option<ComposedRange>],
    joints: &[Option<&str>],
    numeric: &[Option<NumericWriting>],
) -> String {
    let mut lines = Vec::new();
    if let Some(ground) = &plan.ground
        && work_plan_vocabulary()
            .term(WorkPlanSlot::Ground, ground)
            .is_some()
    {
        let text = surface(WorkPlanSlot::Ground, ground, language);
        lines.push(match language {
            ResolvedInstructionLanguage::Ja => format!("{text}。"),
            ResolvedInstructionLanguage::En => {
                let mut text = text;
                if let Some(first) = text.get_mut(0..1) {
                    first.make_ascii_uppercase();
                }
                format!("{text}.")
            }
        });
    }
    if let Some(background) = &plan.background
        && work_plan_vocabulary()
            .term(WorkPlanSlot::Color, background)
            .is_some()
    {
        let color = surface(WorkPlanSlot::Color, background, language);
        lines.push(match language {
            ResolvedInstructionLanguage::Ja => format!("背景を{color}で埋める。"),
            ResolvedInstructionLanguage::En => format!("Fill the background with {color}."),
        });
    }
    // A plugin sentence is the qualified name, the one form every definition
    // expands without caller-meaning diagnostics, with the count before it
    // when the description wrote one. No action word follows it.
    for call in &plan.plugins {
        let plugin = plugins.iter().find(|plugin| plugin.name == call.name);
        let written = plugin.map_or(call.name.as_str(), |plugin| plugin.written(language));
        let counter = plugin
            .and_then(|plugin| plugin.counter)
            .unwrap_or_default()
            .japanese();
        lines.push(match (language, call.count) {
            (ResolvedInstructionLanguage::Ja, Some(count)) => {
                format!("{count}{counter}の{written}。")
            }
            (ResolvedInstructionLanguage::En, Some(count)) => format!("{count} {written}."),
            (ResolvedInstructionLanguage::Ja, None) => format!("{written}。"),
            (ResolvedInstructionLanguage::En, None) => format!("{written}."),
        });
    }
    for (index, layer) in plan.layers.iter().enumerate() {
        let range = ranges.get(index).and_then(Option::as_ref);
        let written = numeric.get(index).and_then(Option::as_ref);
        let object = plugins
            .iter()
            .find(|plugin| plugin.object && plugin.answers_to(&layer.shape));
        let vocab = work_plan_vocabulary();
        if (object.is_none() && vocab.term(WorkPlanSlot::Shape, &layer.shape).is_none())
            || vocab.term(WorkPlanSlot::Action, &layer.action).is_none()
        {
            continue;
        }
        let mut filtered = layer.clone();
        filtered
            .attributes
            .retain(|slot, id| vocab.term(*slot, id).is_some());
        filtered.proportion = filtered
            .proportion
            .filter(|id| vocab.term(WorkPlanSlot::Proportion, id).is_some());
        let layer = &filtered;
        let sentence = match language {
            ResolvedInstructionLanguage::Ja => print_layer_ja(layer, range, written, object),
            ResolvedInstructionLanguage::En => print_layer_en(layer, range, written, object),
        };
        let relation = joints
            .get(index)
            .copied()
            .flatten()
            .and_then(|relation| joint_phrase(relation, language));
        lines.push(match relation {
            Some(phrase) => with_joint_phrase(&sentence, phrase, language),
            None => sentence,
        });
    }
    lines.join("\n")
}

/// The Saijiki phrase of a joint relation (its first literal in the language).
fn joint_phrase(relation: &str, language: ResolvedInstructionLanguage) -> Option<&'static str> {
    let entry = crate::saijiki::saijiki_asset()
        .relations
        .iter()
        .find(|entry| entry.relation_type == relation)?;
    match language {
        ResolvedInstructionLanguage::Ja => entry.literals_ja.first(),
        ResolvedInstructionLanguage::En => entry.literals_en.first(),
    }
    .map(String::as_str)
}

/// A printed sentence that ends with a joint phrase: `…を置く、前の形に載る。`,
/// `… resting on the previous shape.`.
fn with_joint_phrase(
    sentence: &str,
    phrase: &str,
    language: ResolvedInstructionLanguage,
) -> String {
    match language {
        ResolvedInstructionLanguage::Ja => {
            let body = sentence.strip_suffix('。').unwrap_or(sentence);
            format!("{body}、{phrase}。")
        }
        ResolvedInstructionLanguage::En => {
            let body = sentence.strip_suffix('.').unwrap_or(sentence);
            format!("{body} {phrase}.")
        }
    }
}

fn fixed_palette() -> inku_score::ResolvedPaletteContext {
    use inku_score::{Color, ResolvedPaletteColor};
    let observe = |color: Color, rgb: [u8; 3], lightness: f64| {
        ResolvedPaletteColor::new(color, rgb, lightness)
    };
    let observations = [
        observe(Color::White, [255, 255, 251], 0.99),
        observe(Color::Black, [20, 18, 16], 0.20),
        observe(Color::Blue, [22, 94, 131], 0.45),
        observe(Color::Red, [211, 56, 28], 0.58),
        observe(Color::Green, [0, 123, 67], 0.50),
        observe(Color::Gray, [89, 88, 87], 0.47),
        observe(Color::Yellow, [132, 122, 46], 0.57),
        observe(Color::Orange, [255, 182, 30], 0.82),
        observe(Color::Purple, [165, 145, 197], 0.68),
    ];
    inku_score::ResolvedPaletteContext::new(observations[0], observations[1], observations[0])
        .with_observations(observations)
}

/// Whether one printed DDL source compiles to a Score with no diagnostic
/// through the shared resource-aware compiler and the installation budget.
#[must_use]
pub fn work_plan_source_compiles_cleanly(
    source: &str,
    language: ResolvedInstructionLanguage,
) -> bool {
    use crate::{
        MacroExpansionLimits, NormalizedDdlDocument, ScoreErrorPolicy, ScoreLoweringContext,
        ScoreLoweringOutcome, compile_ddl_to_score_with_resources,
    };
    let Ok(document) = NormalizedDdlDocument::new(source.to_owned(), language, Vec::new()) else {
        return false;
    };
    let Ok(context) = ScoreLoweringContext::resolve_with_palette(
        "square",
        inku_score::Color::White,
        fixed_palette(),
    ) else {
        return false;
    };
    let budget = json!({"maximum": {
        "logical_objects": 4096, "template_nodes": 128, "anchor_instances": 4096,
        "transform_instances": 4096, "placement_instances": 64, "fill_instances": 64,
        "primitive_marks": 400, "maximum_per_template_primitive_marks": 240,
        "maximum_resolved_count": 2000, "object_templates": 64
    }});
    let hard =
        serde_json::from_value(json!({"identity": "work-plan-capabilities", "budget": budget}))
            .expect("fixed hard policy");
    let operational = serde_json::from_value(budget).expect("fixed operational budget");
    let result = compile_ddl_to_score_with_resources(
        document,
        &[],
        Some(0),
        MacroExpansionLimits {
            max_invocations: 16,
            max_depth: 16,
            max_evaluation_steps: 1_000,
            max_nodes_per_invocation: 100,
            max_total_nodes: 500,
        },
        context,
        ScoreErrorPolicy::OmitAndContinue,
        hard,
        operational,
    );
    result.outcome() == ScoreLoweringOutcome::Complete
        && result.score().is_some()
        && result.upstream_diagnostics().is_empty()
        && result.downstream_diagnostics().is_empty()
}

/// Proportion and angle pairs a plan never takes although they compile. An
/// angle turns the shape, so `vertical` turns a `tall` shape 90° and the two
/// words that each say upright draw it lying down (I-710).
const AVOIDED_ANGLES: [(&str, &str); 1] = [("tall", "vertical")];

/// Derive the per-form capability matrix by compiling one printed sentence per
/// value, leaving out the angles in [`AVOIDED_ANGLES`]. The embedded asset must
/// equal this derivation for the current vocabulary and compiler. Each shape
/// compiles its own few hundred sentences, so the shapes are derived side by
/// side on their own threads; the matrix is keyed by form, whatever finishes first.
#[must_use]
pub fn derive_work_plan_capabilities() -> WorkPlanCapabilities {
    let vocabulary = work_plan_vocabulary();
    let forms = std::thread::scope(|scope| {
        let shapes: Vec<_> = vocabulary
            .terms(WorkPlanSlot::Shape)
            .iter()
            .map(|shape| scope.spawn(move || derive_shape_capabilities(vocabulary, shape)))
            .collect();
        shapes
            .into_iter()
            .flat_map(|shape| {
                shape
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            })
            .collect()
    });
    WorkPlanCapabilities {
        asset_id: WORK_PLAN_CAPABILITIES_ASSET_ID.to_owned(),
        placement_kinds: BTreeMap::from([
            (
                "shape".into(),
                vec!["point".into(), "range".into(), "segment".into()],
            ),
            (
                "line".into(),
                vec!["point".into(), "range".into(), "segment".into()],
            ),
            (
                "object".into(),
                vec!["point".into(), "range".into(), "segment".into()],
            ),
            ("group".into(), vec!["range".into()]),
            ("scene".into(), vec![]),
        ]),
        forms,
    }
}

/// The capability rows of one shape: alone and with each proportion.
fn derive_shape_capabilities(
    vocabulary: &WorkPlanVocabulary,
    shape: &WorkPlanTerm,
) -> Vec<(String, BTreeMap<WorkPlanSlot, Vec<String>>)> {
    let ja = ResolvedInstructionLanguage::Ja;
    let accepted = |layer: &WorkPlanLayer| {
        let plan = WorkPlan {
            layers: vec![layer.clone()],
            ..WorkPlan::default()
        };
        work_plan_source_compiles_cleanly(&print_work_plan(&plan, ja), ja)
    };
    let mut forms = Vec::new();
    let proportions = std::iter::once(None).chain(
        vocabulary
            .terms(WorkPlanSlot::Proportion)
            .iter()
            .map(|term| Some(term.id.clone())),
    );
    for proportion in proportions {
        let base_action = vocabulary
            .terms(WorkPlanSlot::Action)
            .iter()
            .find_map(|action| {
                let layer = WorkPlanLayer {
                    place: None,
                    turn: None,
                    size: None,
                    card: None,
                    shape: shape.id.clone(),
                    proportion: proportion.clone(),
                    action: action.id.clone(),
                    count: 1,
                    attributes: BTreeMap::new(),
                };
                accepted(&layer).then_some(layer)
            });
        let Some(base) = base_action else {
            continue;
        };
        let mut slots = BTreeMap::new();
        for slot in WorkPlanSlot::LAYER_ATTRIBUTES {
            if matches!(
                slot,
                WorkPlanSlot::Position | WorkPlanSlot::Angle | WorkPlanSlot::LineUpDirection
            ) {
                continue;
            }
            let mut values = Vec::new();
            for term in vocabulary.terms(slot) {
                if slot == WorkPlanSlot::Angle
                    && proportion
                        .as_deref()
                        .is_some_and(|value| AVOIDED_ANGLES.contains(&(value, term.id.as_str())))
                {
                    continue;
                }
                let mut layer = base.clone();
                if slot == WorkPlanSlot::Action {
                    layer.action = term.id.clone();
                    layer.count = 5;
                } else if slot == WorkPlanSlot::LineUpDirection {
                    // Direction exists only on line-up and must print in both languages.
                    layer.action = "line_up".to_owned();
                    layer.count = 5;
                    layer.attributes.insert(slot, term.id.clone());
                    let plan = WorkPlan {
                        layers: vec![layer.clone()],
                        ..WorkPlan::default()
                    };
                    let en = ResolvedInstructionLanguage::En;
                    if accepted(&layer)
                        && work_plan_source_compiles_cleanly(&print_work_plan(&plan, en), en)
                    {
                        values.push(term.id.clone());
                    }
                    continue;
                } else {
                    if matches!(
                        slot,
                        WorkPlanSlot::MotionAmplitude | WorkPlanSlot::MotionSpacing
                    ) {
                        let Some(quality) = vocabulary.terms(WorkPlanSlot::MotionQuality).first()
                        else {
                            continue;
                        };
                        layer
                            .attributes
                            .insert(WorkPlanSlot::MotionQuality, quality.id.clone());
                    }
                    // A fineness or underlayer word lays a named texture
                    // (DDL 24), so it is asked of a form with one.
                    if matches!(
                        slot,
                        WorkPlanSlot::Fineness | WorkPlanSlot::Density | WorkPlanSlot::Underlayer
                    ) {
                        let Some(texture) = texture_surfaces().first() else {
                            continue;
                        };
                        layer
                            .attributes
                            .insert(WorkPlanSlot::Surface, texture.clone());
                    }
                    layer.attributes.insert(slot, term.id.clone());
                }
                if accepted(&layer) {
                    values.push(term.id.clone());
                }
            }
            slots.insert(slot, values);
        }
        let key =
            proportion.map_or_else(|| shape.id.clone(), |value| format!("{}/{value}", shape.id));
        forms.push((key, slots));
    }
    forms
}

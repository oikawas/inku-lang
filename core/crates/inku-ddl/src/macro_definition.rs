//! Generic macro definition language and semantic identity.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    fmt,
};

use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{Error as _, MapAccess, Visitor},
    ser::SerializeStruct,
};
use sha2::{Digest, Sha256};

use crate::{MacroInvocation, saijiki::canonical_semantic_id, saijiki_asset};

/// Exact schema and digest domain for this semantic definition edition.
pub const MACRO_DEFINITION_SCHEMA_ID: &str = "inku.macro-definition.v1";

/// Domain bytes prepended to the length-framed canonical semantic JSON.
pub const MACRO_DEFINITION_DIGEST_DOMAIN: &[u8] = b"inku.macro-definition.v1";

/// Stable warning attached to every legacy per-macro outcome.
pub const LEGACY_PLUGIN_FORMAT_WARNING: &str = "legacy_plugin_format";

const SEMANTIC_CATEGORIES: [(&str, &str); 16] = [
    ("shape", "katachi"),
    ("angle", "katamuki"),
    ("touch", "tezawari"),
    ("continuity", "tsuranari"),
    ("surface", "omote"),
    ("handling", "sabaki"),
    ("fineness", "kime"),
    ("underlayer", "shitaji"),
    ("ground", "ji"),
    ("color", "iro"),
    ("variation", "yuragi"),
    ("place", "basho"),
    ("movement", "ugoki"),
    ("sequence", "jun"),
    ("ratio", "wariai"),
    ("process", "kotei"),
];

/// Exact read-only projection from one accepted typed role to macro semantic identity.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MacroSemanticRefProjection {
    pub category: String,
    pub canonical_id: String,
}

/// Project exact I-563 role bytes through the I-534 semantic category / ID authority.
///
/// Neither input is normalized. The category key and canonical Japanese surface must match
/// one embedded Saijiki row byte-for-byte, and the returned ID uses the same Score value or
/// canonical English wire-ID rule that validates definition-local semantic references.
pub fn project_macro_semantic_ref(
    category_key: &str,
    canonical_surface_ja: &str,
) -> Option<MacroSemanticRefProjection> {
    project_macro_semantic_ref_in(crate::saijiki::reader(), category_key, canonical_surface_ja)
}

/// The projection of one Saijiki edition. A caller whose answer must not follow the
/// thread's reader (a vocabulary or table built once for the process) names its edition.
pub(crate) fn project_macro_semantic_ref_in(
    edition: crate::saijiki::SaijikiEdition,
    category_key: &str,
    canonical_surface_ja: &str,
) -> Option<MacroSemanticRefProjection> {
    use crate::saijiki::SaijikiEdition;
    type Projections = BTreeMap<String, BTreeMap<String, Option<MacroSemanticRefProjection>>>;
    // One cache per edition, so a projection built under one reader is never read under
    // another; adding an edition stops compiling here until it has its own.
    static V1: std::sync::OnceLock<Projections> = std::sync::OnceLock::new();
    static V2: std::sync::OnceLock<Projections> = std::sync::OnceLock::new();
    static V3: std::sync::OnceLock<Projections> = std::sync::OnceLock::new();
    static V4: std::sync::OnceLock<Projections> = std::sync::OnceLock::new();
    static V5: std::sync::OnceLock<Projections> = std::sync::OnceLock::new();
    let projections = match edition {
        SaijikiEdition::V1 => &V1,
        SaijikiEdition::V2 => &V2,
        SaijikiEdition::V3 => &V3,
        SaijikiEdition::V4 => &V4,
        SaijikiEdition::V5 => &V5,
    }
    .get_or_init(|| {
        let mut categories = BTreeMap::new();
        for (category, asset_key) in SEMANTIC_CATEGORIES {
            let Some(asset) = edition
                .asset()
                .categories
                .iter()
                .find(|candidate| candidate.key == asset_key)
            else {
                continue;
            };
            let mut words = BTreeMap::new();
            for word in &asset.words {
                let lexical = crate::saijiki::word_id(word);
                let projection = lexical
                    .and_then(|id| {
                        crate::saijiki::canonical_semantic_id_in(edition, asset_key, &id)
                            .expect("embedded Saijiki semantic aliases must validate")
                    })
                    .map(|canonical_id| {
                        // A word Saijiki v4 moved keeps its Macro semantic category.
                        let category = word.semantic_category.as_deref().unwrap_or(category);
                        debug_assert!(known_semantic_id(category, &canonical_id));
                        MacroSemanticRefProjection {
                            category: category.to_owned(),
                            canonical_id,
                        }
                    });
                for surface in std::iter::once(&word.surface_ja)
                    .chain(word.parser_surfaces_ja.iter().flatten())
                {
                    words
                        .entry(surface.clone())
                        .or_insert_with(|| projection.clone());
                }
            }
            categories.insert(asset_key.to_owned(), words);
        }
        categories
    });
    projections
        .get(category_key)?
        .get(canonical_surface_ja)?
        .clone()
}

/// A bytewise-key-ordered semantic map that rejects duplicate JSON members.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(transparent)]
pub struct SemanticMap<T>(BTreeMap<String, T>);

impl<T> SemanticMap<T> {
    pub fn new(values: BTreeMap<String, T>) -> Self {
        Self(values)
    }

    pub fn get(&self, key: &str) -> Option<&T> {
        self.0.get(key)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&String, &T)> {
        self.0.iter()
    }

    pub fn keys(&self) -> impl Iterator<Item = &String> {
        self.0.keys()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }
}

impl<T> From<BTreeMap<String, T>> for SemanticMap<T> {
    fn from(values: BTreeMap<String, T>) -> Self {
        Self::new(values)
    }
}

impl<'de, T> Deserialize<'de> for SemanticMap<T>
where
    T: Deserialize<'de>,
{
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct SemanticMapVisitor<T>(std::marker::PhantomData<T>);

        impl<'de, T> Visitor<'de> for SemanticMapVisitor<T>
        where
            T: Deserialize<'de>,
        {
            type Value = SemanticMap<T>;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a semantic object with unique member names")
            }

            fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
            where
                A: MapAccess<'de>,
            {
                let mut values = BTreeMap::new();
                while let Some((key, value)) = map.next_entry::<String, T>()? {
                    if values.insert(key.clone(), value).is_some() {
                        return Err(A::Error::custom(format!("duplicate key `{key}`")));
                    }
                }
                Ok(SemanticMap(values))
            }
        }

        deserializer.deserialize_map(SemanticMapVisitor(std::marker::PhantomData))
    }
}

/// A closed parameter type; strings and arbitrary JSON objects are deliberately absent.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum ParameterSchema {
    Number,
    ExactDecimal {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dimension: Option<ExactDecimalDimension>,
    },
    /// A plain integer, or with `receives: count` the count written on the word
    /// itself. Only a count parameter has bounds and an omitted-count choice;
    /// without them it serializes as the bare `{"type":"integer"}`.
    Integer {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        receives: Option<IntegerReceives>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        minimum: Option<i64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        maximum: Option<i64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        omitted: Option<Vec<i64>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        counter: Option<CountCounter>,
    },
    Boolean,
    List {
        length: u64,
        items: Box<ParameterSchema>,
    },
    SemanticRef {
        category: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dimension: Option<crate::fluctuation::FluctuationDimension>,
    },
}

/// What an integer parameter receives from the caller besides a bare number.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IntegerReceives {
    /// The count written on the invocation (`Nature.若葉を10枚`), taken inside
    /// the word instead of repeating the whole word.
    Count,
}

/// The kind of thing a count parameter counts, which names the Japanese
/// counter a printed count takes: 枚 for flat things, 本 for long ones, and 個
/// otherwise. It never changes what the count means.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CountCounter {
    Flat,
    Long,
    #[default]
    General,
}

impl CountCounter {
    pub const fn japanese(self) -> &'static str {
        match self {
            Self::Flat => "枚",
            Self::Long => "本",
            Self::General => "個",
        }
    }
}

/// The validated bounds and omitted-count choices of one count parameter.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CountParameter<'a> {
    pub minimum: i64,
    pub maximum: i64,
    pub omitted: &'a [i64],
    pub counter: CountCounter,
}

impl ParameterSchema {
    /// The plain integer parameter, bound only to a bare caller number.
    pub const fn integer() -> Self {
        Self::Integer {
            receives: None,
            minimum: None,
            maximum: None,
            omitted: None,
            counter: None,
        }
    }

    /// The count declaration when this parameter receives the word's count.
    /// Bounds are present on every definition that passed validation.
    pub fn count_parameter(&self) -> Option<CountParameter<'_>> {
        match self {
            Self::Integer {
                receives: Some(IntegerReceives::Count),
                minimum: Some(minimum),
                maximum: Some(maximum),
                omitted: Some(omitted),
                counter,
            } => Some(CountParameter {
                minimum: *minimum,
                maximum: *maximum,
                omitted,
                counter: counter.unwrap_or_default(),
            }),
            _ => None,
        }
    }
}

/// A closed, data-only expression language.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "expr", rename_all = "snake_case", deny_unknown_fields)]
pub enum Expression {
    Number {
        value: f64,
    },
    ExactDecimal {
        value: String,
    },
    Integer {
        value: i64,
    },
    Boolean {
        value: bool,
    },
    List {
        items: Vec<Expression>,
    },
    /// Select by a non-negative integer index, repeating a finite pattern.
    Cycle {
        items: Vec<Expression>,
        index: Box<Expression>,
    },
    Parameter {
        name: String,
    },
    Local {
        name: String,
    },
    SemanticRef {
        category: String,
        id: String,
    },
}

/// Explicit source roles for exact numeric arguments; parameter names have no meaning.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExactDecimalDimension {
    Radius,
    Diameter,
    Length,
    Side,
    Width,
    Height,
    Chord,
    Sagitta,
    PositionX,
    PositionY,
}

impl ExactDecimalDimension {
    pub(crate) fn from_field(field: &str) -> Option<Self> {
        Some(match field {
            "radius" => Self::Radius,
            "diameter" => Self::Diameter,
            "length" => Self::Length,
            "side" => Self::Side,
            "width" => Self::Width,
            "height" => Self::Height,
            "chord" => Self::Chord,
            "sagitta" => Self::Sagitta,
            "position_x" => Self::PositionX,
            "position_y" => Self::PositionY,
            _ => return None,
        })
    }
    pub(crate) fn from_keyword(keyword: crate::GeometryKeyword) -> Option<Self> {
        use crate::GeometryKeyword as K;
        Some(match keyword {
            K::Radius => Self::Radius,
            K::Diameter => Self::Diameter,
            K::Length => Self::Length,
            K::Side => Self::Side,
            K::Width => Self::Width,
            K::Height => Self::Height,
            K::Chord => Self::Chord,
            K::Sagitta => Self::Sagitta,
            K::AxisX => Self::PositionX,
            K::AxisY => Self::PositionY,
            _ => return None,
        })
    }
}

/// A finite numeric choice domain for deterministic `vary`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NumericRange {
    pub start: f64,
    pub end: f64,
    pub step: f64,
}

/// Typed transform axes; raw SVG transform text has no representation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransformExpression {
    pub translate_x: Option<Expression>,
    pub translate_y: Option<Expression>,
    pub scale_x: Option<Expression>,
    pub scale_y: Option<Expression>,
    pub rotate_degrees: Option<Expression>,
}

fn empty_anchor_fields() -> SemanticMap<Expression> {
    SemanticMap(BTreeMap::new())
}

/// The exact generic statement set. `component` exists only as a top-level definition.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Statement {
    Emit {
        binding: Option<String>,
        fields: SemanticMap<Expression>,
    },
    Use {
        component: String,
        arguments: SemanticMap<Expression>,
    },
    Group {
        body: Vec<Statement>,
    },
    Anchor {
        name: String,
        #[serde(
            default = "empty_anchor_fields",
            skip_serializing_if = "SemanticMap::is_empty"
        )]
        fields: SemanticMap<Expression>,
    },
    Relation {
        kind: String,
        from: String,
        to: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target_path_position: Option<MacroTargetPathPosition>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target_endpoint: Option<inku_score::Endpoint>,
    },
    Repeat {
        count: Expression,
        maximum: u64,
        index: String,
        body: Vec<Statement>,
    },
    Transform {
        transform: TransformExpression,
        body: Vec<Statement>,
    },
    Vary {
        binding: String,
        domain: String,
        choices: Option<Vec<Expression>>,
        range: Option<NumericRange>,
        body: Vec<Statement>,
    },
}

/// Backward-compatible Macro input for an exact path fraction or a deferred named selection.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum MacroTargetPathPosition {
    Exact(Expression),
    Selection(inku_score::TargetPathSelection),
}

/// One local component and its local parameter schema.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComponentDefinition {
    pub parameters: SemanticMap<ParameterSchema>,
    pub body: Vec<Statement>,
}

/// One invocable, versioned semantic macro definition.
#[derive(Clone, Debug, PartialEq)]
pub struct MacroDefinition {
    pub schema: String,
    pub namespace: String,
    pub heading: String,
    /// Other headings in the same namespace that invoke this definition, such
    /// as a Japanese name beside an English canonical heading. Omitted when
    /// empty, so a definition without aliases keeps its canonical bytes.
    pub aliases: Vec<String>,
    pub version: String,
    pub parameters: SemanticMap<ParameterSchema>,
    pub components: SemanticMap<ComponentDefinition>,
    pub body: Vec<Statement>,
    pub plugin_v2: Option<Box<PluginDefinitionV2>>,
}

impl MacroDefinition {
    /// Upper bound on emitted instructions for a written count, or the
    /// largest omitted count. A count on an emit still costs one instruction.
    pub fn scene_instruction_bound(&self, count: Option<u64>) -> Option<u64> {
        fn bound(
            def: &MacroDefinition,
            body: &[Statement],
            counts: &BTreeMap<String, u64>,
            active: &mut Vec<String>,
        ) -> Option<u64> {
            let number = |expr: &Expression| match expr {
                Expression::Parameter { name } => counts.get(name).copied(),
                Expression::Integer { value } => u64::try_from(*value).ok(),
                _ => None,
            };
            let mut total = 0u64;
            for statement in body {
                let cost = match statement {
                    Statement::Emit { .. } => 1,
                    Statement::Anchor { .. } | Statement::Relation { .. } => 0,
                    Statement::Use {
                        component,
                        arguments,
                    } => {
                        if active.contains(component) {
                            return None;
                        }
                        let part = def.components.get(component)?;
                        let args = arguments
                            .iter()
                            .filter_map(|(name, expr)| Some((name.clone(), number(expr)?)))
                            .collect();
                        active.push(component.clone());
                        let n = bound(def, &part.body, &args, active)?;
                        active.pop();
                        n
                    }
                    Statement::Group { body }
                    | Statement::Transform { body, .. }
                    | Statement::Vary { body, .. } => bound(def, body, counts, active)?,
                    Statement::Repeat {
                        count,
                        maximum,
                        body,
                        ..
                    } => {
                        let times = number(count).unwrap_or(*maximum).min(*maximum);
                        times.checked_mul(bound(def, body, counts, active)?)?
                    }
                };
                total = total.checked_add(cost)?;
            }
            Some(total)
        }
        let mut counts = BTreeMap::new();
        for (name, schema) in self.parameters.iter() {
            if let Some(param) = schema.count_parameter() {
                let n = match count {
                    Some(n) => n,
                    None => u64::try_from(*param.omitted.iter().max()?).ok()?,
                };
                counts.insert(name.clone(), n);
            }
        }
        bound(self, &self.body, &counts, &mut Vec::new())
    }

    /// Colors of reachable marks, in first-use order. A missing color
    /// selects black or white against the ground. No emit means no colors.
    pub fn scene_colors(&self) -> (Vec<String>, bool) {
        type Bindings = BTreeMap<String, Vec<String>>;
        fn colors(expr: &Expression, args: &Bindings, locals: &Bindings) -> Vec<String> {
            match expr {
                Expression::SemanticRef { category, id } if category == "color" => vec![id.clone()],
                Expression::Parameter { name } => args.get(name).cloned().unwrap_or_default(),
                Expression::Local { name } => locals.get(name).cloned().unwrap_or_default(),
                Expression::Cycle { items, .. } | Expression::List { items } => items
                    .iter()
                    .flat_map(|item| colors(item, args, locals))
                    .collect(),
                _ => Vec::new(),
            }
        }
        fn visit(
            def: &MacroDefinition,
            body: &[Statement],
            args: &Bindings,
            locals: &Bindings,
            active: &mut Vec<String>,
            result: &mut (Vec<String>, bool),
        ) {
            for statement in body {
                match statement {
                    Statement::Emit { fields, .. } => {
                        if let Some(expr) = fields.get("color") {
                            for id in colors(expr, args, locals) {
                                if !result.0.contains(&id) {
                                    result.0.push(id);
                                }
                            }
                        } else {
                            result.1 = true;
                        }
                    }
                    Statement::Use {
                        component,
                        arguments,
                    } => {
                        if !active.contains(component)
                            && let Some(part) = def.components.get(component)
                        {
                            let bound = arguments
                                .iter()
                                .map(|(name, expr)| (name.clone(), colors(expr, args, locals)))
                                .collect();
                            active.push(component.clone());
                            visit(def, &part.body, &bound, &Bindings::new(), active, result);
                            active.pop();
                        }
                    }
                    Statement::Vary {
                        binding,
                        choices,
                        body,
                        ..
                    } => {
                        let mut nested = locals.clone();
                        nested.insert(
                            binding.clone(),
                            choices
                                .iter()
                                .flatten()
                                .flat_map(|expr| colors(expr, args, locals))
                                .collect(),
                        );
                        visit(def, body, args, &nested, active, result);
                    }
                    Statement::Group { body }
                    | Statement::Transform { body, .. }
                    | Statement::Repeat { body, .. } => {
                        visit(def, body, args, locals, active, result)
                    }
                    Statement::Anchor { .. } | Statement::Relation { .. } => {}
                }
            }
        }
        let mut result = (Vec::new(), false);
        if !self.parameters.iter().any(
            |(_, p)| matches!(p, ParameterSchema::SemanticRef {category,..} if category=="color"),
        ) {
            visit(
                self,
                &self.body,
                &Bindings::new(),
                &Bindings::new(),
                &mut Vec::new(),
                &mut result,
            );
        }
        result
    }

    /// The most frequent literal color in reachable body emits; ties go to the
    /// first emit. A repeat counts its written body once, not its iterations.
    pub fn primary_literal_color(&self) -> Option<String> {
        fn visit(
            definition: &MacroDefinition,
            body: &[Statement],
            active: &mut Vec<String>,
            counts: &mut Vec<(String, usize)>,
        ) {
            for statement in body {
                match statement {
                    Statement::Emit { fields, .. } => {
                        if let Some(Expression::SemanticRef { category, id }) = fields.get("color")
                            && category == "color"
                        {
                            if let Some((_, count)) =
                                counts.iter_mut().find(|(color, _)| color == id)
                            {
                                *count += 1;
                            } else {
                                counts.push((id.clone(), 1));
                            }
                        }
                    }
                    Statement::Use { component, .. } => {
                        if !active.contains(component)
                            && let Some(part) = definition.components.get(component)
                        {
                            active.push(component.clone());
                            visit(definition, &part.body, active, counts);
                            active.pop();
                        }
                    }
                    Statement::Group { body }
                    | Statement::Repeat { body, .. }
                    | Statement::Transform { body, .. }
                    | Statement::Vary { body, .. } => visit(definition, body, active, counts),
                    Statement::Anchor { .. } | Statement::Relation { .. } => {}
                }
            }
        }
        let mut counts = Vec::new();
        visit(self, &self.body, &mut Vec::new(), &mut counts);
        counts
            .into_iter()
            .fold(
                None,
                |best: Option<(String, usize)>, candidate| match best {
                    Some((_, count)) if count >= candidate.1 => best,
                    _ => Some(candidate),
                },
            )
            .map(|(color, _)| color)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginNamesV2 {
    pub ja: Vec<String>,
    pub en: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PluginDefinitionV2 {
    pub names: PluginNamesV2,
    pub kind: String,
    pub aspect: Option<String>,
    pub counter: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MacroDefinitionWire {
    schema: String,
    namespace: String,
    #[serde(default)]
    heading: Present<String>,
    #[serde(default)]
    id: Present<String>,
    #[serde(default)]
    aliases: Present<Vec<String>>,
    #[serde(default)]
    names: Present<PluginNamesV2>,
    #[serde(default)]
    kind: Present<String>,
    #[serde(default)]
    aspect: Present<String>,
    #[serde(default)]
    counter: Present<String>,
    version: String,
    parameters: SemanticMap<ParameterSchema>,
    components: SemanticMap<ComponentDefinition>,
    body: Vec<Statement>,
}

struct Present<T> {
    value: Option<T>,
    present: bool,
}
impl<T> Default for Present<T> {
    fn default() -> Self {
        Self {
            value: None,
            present: false,
        }
    }
}
impl<'de, T: Deserialize<'de>> Deserialize<'de> for Present<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(Self {
            value: Option::<T>::deserialize(deserializer)?,
            present: true,
        })
    }
}

impl<'de> Deserialize<'de> for MacroDefinition {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let wire = MacroDefinitionWire::deserialize(deserializer)?;
        let v2 = wire.schema == "inku.macro-definition.v2";
        let (heading, aliases, plugin_v2) = if v2 {
            if wire.heading.present || wire.aliases.present {
                return Err(D::Error::custom("unknown field for macro-definition.v2"));
            }
            if (wire.aspect.present && wire.aspect.value.is_none())
                || (wire.counter.present && wire.counter.value.is_none())
            {
                return Err(D::Error::custom("invalid type: null for plugin field"));
            }
            let heading = wire.id.value.ok_or_else(|| D::Error::missing_field("id"))?;
            let names = wire
                .names
                .value
                .ok_or_else(|| D::Error::missing_field("names"))?;
            let kind = wire
                .kind
                .value
                .ok_or_else(|| D::Error::missing_field("kind"))?;
            (
                heading,
                Vec::new(),
                Some(Box::new(PluginDefinitionV2 {
                    names,
                    kind,
                    aspect: wire.aspect.value,
                    counter: wire.counter.value,
                })),
            )
        } else {
            if wire.id.present
                || wire.names.present
                || wire.kind.present
                || wire.aspect.present
                || wire.counter.present
            {
                return Err(D::Error::custom("unknown field for macro-definition.v1"));
            }
            if wire.aliases.present && wire.aliases.value.is_none() {
                return Err(D::Error::custom("invalid type: null, expected a sequence"));
            }
            (
                wire.heading
                    .value
                    .ok_or_else(|| D::Error::missing_field("heading"))?,
                wire.aliases.value.unwrap_or_default(),
                None,
            )
        };
        Ok(Self {
            schema: wire.schema,
            namespace: wire.namespace,
            heading,
            aliases,
            version: wire.version,
            parameters: wire.parameters,
            components: wire.components,
            body: wire.body,
            plugin_v2,
        })
    }
}

impl Serialize for MacroDefinition {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut out = serializer.serialize_struct("MacroDefinition", 12)?;
        out.serialize_field("schema", &self.schema)?;
        out.serialize_field("namespace", &self.namespace)?;
        if let Some(v2) = &self.plugin_v2 {
            out.serialize_field("id", &self.heading)?;
            out.serialize_field("names", &v2.names)?;
            out.serialize_field("kind", &v2.kind)?;
            if let Some(aspect) = &v2.aspect {
                out.serialize_field("aspect", aspect)?;
            }
            if let Some(counter) = &v2.counter {
                out.serialize_field("counter", counter)?;
            }
        } else {
            out.serialize_field("heading", &self.heading)?;
            if !self.aliases.is_empty() {
                out.serialize_field("aliases", &self.aliases)?;
            }
        }
        out.serialize_field("version", &self.version)?;
        out.serialize_field("parameters", &self.parameters)?;
        out.serialize_field("components", &self.components)?;
        out.serialize_field("body", &self.body)?;
        out.end()
    }
}

/// Stable typed-input parse failure. Localized prose never enters semantic identity.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MacroDefinitionParseError {
    code: &'static str,
    line: usize,
    column: usize,
    detail: String,
}

impl MacroDefinitionParseError {
    pub const fn code(&self) -> &'static str {
        self.code
    }

    pub const fn path(&self) -> &'static str {
        "$"
    }

    pub const fn line(&self) -> usize {
        self.line
    }

    pub const fn column(&self) -> usize {
        self.column
    }
}

impl fmt::Display for MacroDefinitionParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} at {}:{}: {}",
            self.code, self.line, self.column, self.detail
        )
    }
}

impl std::error::Error for MacroDefinitionParseError {}

/// One stable validation finding and its definition-local JSON path.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct MacroDefinitionDiagnostic {
    code: &'static str,
    path: String,
}

impl MacroDefinitionDiagnostic {
    pub const fn code(&self) -> &'static str {
        self.code
    }

    pub fn path(&self) -> &str {
        &self.path
    }
}

/// Collectable structural validation result and finite symbolic emission bound.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MacroDefinitionValidation {
    diagnostics: Vec<MacroDefinitionDiagnostic>,
    symbolic_upper_bound: Option<u64>,
}

impl MacroDefinitionValidation {
    pub fn diagnostics(&self) -> &[MacroDefinitionDiagnostic] {
        &self.diagnostics
    }

    pub const fn symbolic_upper_bound(&self) -> Option<u64> {
        self.symbolic_upper_bound
    }

    pub fn is_valid(&self) -> bool {
        self.diagnostics.is_empty() && self.symbolic_upper_bound.is_some()
    }

    pub fn has_code(&self, code: &str) -> bool {
        self.diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == code)
    }
}

/// Immutable semantic identity, keeping name, version, and full digest separate.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MacroDefinitionIdentity {
    qualified_name: String,
    version: String,
    canonical_json: Vec<u8>,
    full_digest: [u8; 32],
    full_digest_hex: String,
}

impl MacroDefinitionIdentity {
    pub fn qualified_name(&self) -> &str {
        &self.qualified_name
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn canonical_json_bytes(&self) -> &[u8] {
        &self.canonical_json
    }

    pub const fn full_digest_bytes(&self) -> &[u8; 32] {
        &self.full_digest
    }

    pub fn full_digest_hex(&self) -> &str {
        &self.full_digest_hex
    }
}

/// A stable nonfatal warning returned at the future legacy adapter boundary.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct LegacyWarning {
    code: &'static str,
}

impl LegacyWarning {
    pub const fn code(&self) -> &'static str {
        self.code
    }
}

/// Per-macro legacy outcome; omission never escalates to a package/request failure here.
#[derive(Clone, Debug, PartialEq)]
pub enum LegacyImportOutcome {
    Imported {
        definition: MacroDefinition,
        warnings: Vec<LegacyWarning>,
    },
    Omitted {
        qualified_name: String,
        reason: String,
        warnings: Vec<LegacyWarning>,
    },
}

impl LegacyImportOutcome {
    pub fn imported(definition: MacroDefinition) -> Result<Self, MacroDefinitionValidation> {
        definition.identity()?;
        Ok(Self::Imported {
            definition,
            warnings: legacy_warnings(),
        })
    }

    pub fn omitted(qualified_name: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::Omitted {
            qualified_name: qualified_name.into(),
            reason: reason.into(),
            warnings: legacy_warnings(),
        }
    }

    pub fn warnings(&self) -> &[LegacyWarning] {
        match self {
            Self::Imported { warnings, .. } | Self::Omitted { warnings, .. } => warnings,
        }
    }
}

impl MacroDefinition {
    /// Parse without normalizing keys, names, Unicode, or semantic values.
    pub fn from_json(input: &str) -> Result<Self, MacroDefinitionParseError> {
        serde_json::from_str(input).map_err(|error| {
            let detail = error.to_string();
            let code = if detail.contains("unknown variant") {
                "unknown_operator"
            } else if detail.contains("unknown field") {
                "unknown_json_field"
            } else if detail.contains("duplicate field") || detail.contains("duplicate key") {
                "duplicate_id"
            } else {
                "invalid_json"
            };
            MacroDefinitionParseError {
                code,
                line: error.line(),
                column: error.column(),
                detail,
            }
        })
    }

    /// The exact I-533 non-normalizing qualified name policy.
    pub fn qualified_name(&self) -> Option<String> {
        MacroInvocation::new(self.namespace.clone(), self.heading.clone(), 0)
            .ok()
            .map(|invocation| invocation.qualified_name())
    }

    /// Qualified names of the aliases (`Namespace.Alias`), in declared order.
    pub fn alias_qualified_names(&self) -> Vec<String> {
        self.aliases
            .iter()
            .filter_map(|alias| {
                MacroInvocation::new(self.namespace.clone(), alias.clone(), 0)
                    .ok()
                    .map(|invocation| invocation.qualified_name())
            })
            .collect()
    }

    /// Validate names, references, cycles, finite domains, and symbolic resource bounds.
    pub fn validate(&self) -> MacroDefinitionValidation {
        let mut diagnostics = Vec::new();
        if self.schema != MACRO_DEFINITION_SCHEMA_ID && self.schema != "inku.macro-definition.v2" {
            push_diagnostic(&mut diagnostics, "unknown_schema", "$.schema");
        }
        if let Some(v2) = &self.plugin_v2 {
            if !is_ascii_identifier(&self.heading) {
                push_diagnostic(&mut diagnostics, "invalid_plugin_id", "$.id");
            }
            let mut seen = HashSet::new();
            for (language, names) in [
                (crate::ResolvedInstructionLanguage::Ja, &v2.names.ja),
                (crate::ResolvedInstructionLanguage::En, &v2.names.en),
            ] {
                let lang = if language == crate::ResolvedInstructionLanguage::Ja {
                    "ja"
                } else {
                    "en"
                };
                if names.is_empty() {
                    push_diagnostic(
                        &mut diagnostics,
                        "invalid_plugin_name",
                        format!("$.names.{lang}"),
                    );
                }
                for (index, name) in names.iter().enumerate() {
                    let path = format!("$.names.{lang}[{index}]");
                    if !crate::plugin_names::valid_plugin_name(name, language) {
                        push_diagnostic(&mut diagnostics, "invalid_plugin_name", &path);
                    } else {
                        let folded = crate::plugin_names::normalize_plugin_name(name);
                        if !seen.insert(folded) {
                            push_diagnostic(&mut diagnostics, "duplicate_plugin_name", &path);
                        }
                        if crate::plugin_names::plugin_name_is_core_word(name) {
                            push_diagnostic(&mut diagnostics, "name_is_core_word", &path);
                        }
                    }
                }
            }
            match v2.kind.as_str() {
                "scene" => {
                    if v2.aspect.is_some() {
                        push_diagnostic(&mut diagnostics, "scene_has_aspect", "$.aspect");
                    }
                    if v2.counter.is_some() {
                        push_diagnostic(&mut diagnostics, "scene_has_counter", "$.counter");
                    }
                }
                "object" => {
                    let valid_aspect = v2
                        .aspect
                        .as_deref()
                        .and_then(|a| a.split_once(':'))
                        .is_some_and(|(w, h)| {
                            [w, h].iter().all(|part| {
                                !part.is_empty()
                                    && part.bytes().all(|b| b.is_ascii_digit())
                                    && part.parse::<u8>().is_ok_and(|n| (1..=16).contains(&n))
                            })
                        });
                    if !valid_aspect {
                        push_diagnostic(&mut diagnostics, "invalid_plugin_aspect", "$.aspect");
                    }
                    if v2
                        .counter
                        .as_deref()
                        .is_some_and(|c| !matches!(c, "flat" | "long" | "general"))
                    {
                        push_diagnostic(&mut diagnostics, "invalid_plugin_counter", "$.counter");
                    }
                    for (name, _) in self.parameters.iter().filter(|(_, p)| receives_count(p)) {
                        push_diagnostic(
                            &mut diagnostics,
                            "object_count_parameter",
                            format!("$.parameters.{name}"),
                        );
                    }
                }
                _ => push_diagnostic(&mut diagnostics, "invalid_plugin_kind", "$.kind"),
            }
        }
        match MacroInvocation::new(self.namespace.clone(), self.heading.clone(), 0) {
            Ok(_) => {}
            Err(error) => push_diagnostic(
                &mut diagnostics,
                error.kind(),
                if error.kind() == "invalid_namespace" {
                    "$.namespace"
                } else {
                    "$.heading"
                },
            ),
        }
        let mut seen_aliases = HashSet::new();
        for (index, alias) in self.aliases.iter().enumerate() {
            let path = format!("$.aliases[{index}]");
            // An alias must be a name visible DDL can spell: the parser reads a
            // heading of letters, digits, `_`, and `-` only.
            let spellable = !alias.is_empty()
                && alias
                    .chars()
                    .all(|character| character.is_alphanumeric() || matches!(character, '_' | '-'));
            if !spellable || MacroInvocation::new(self.namespace.clone(), alias.clone(), 0).is_err()
            {
                push_diagnostic(&mut diagnostics, "invalid_alias", path);
            } else if alias == &self.heading || !seen_aliases.insert(alias.as_str()) {
                push_diagnostic(&mut diagnostics, "duplicate_alias", path);
            }
        }
        if !is_semantic_version(&self.version) {
            push_diagnostic(&mut diagnostics, "invalid_semantic_version", "$.version");
        }

        validate_parameter_map(&self.parameters, "$.parameters", &mut diagnostics);
        // A word has one count, so at most one parameter may receive it.
        for (name, _) in self
            .parameters
            .iter()
            .filter(|(_, schema)| receives_count(schema))
            .skip(1)
        {
            push_diagnostic(
                &mut diagnostics,
                "duplicate_count_parameter",
                format!("$.parameters.{name}"),
            );
        }
        for (component_id, component) in self.components.iter() {
            let component_path = format!("$.components.{component_id}");
            if !is_ascii_identifier(component_id) {
                push_diagnostic(
                    &mut diagnostics,
                    "invalid_component_id",
                    format!("{component_path}.id"),
                );
            }
            validate_parameter_map(
                &component.parameters,
                &format!("{component_path}.parameters"),
                &mut diagnostics,
            );
            // A component is called by `use`, never by a written word with a count.
            for (name, _) in component
                .parameters
                .iter()
                .filter(|(_, schema)| receives_count(schema))
            {
                push_diagnostic(
                    &mut diagnostics,
                    "count_parameter_in_component",
                    format!("{component_path}.parameters.{name}"),
                );
            }
        }

        let component_edges = component_edges(self);
        validate_component_cycles(&component_edges, &mut diagnostics);

        let root_parameters = parameter_types(&self.parameters);
        let mut root_locals = BTreeMap::new();
        let mut root_local_ids = HashSet::new();
        validate_body(
            &self.body,
            "$.body",
            &root_parameters,
            &mut root_locals,
            &mut root_local_ids,
            &HashSet::new(),
            self,
            &mut diagnostics,
        );
        for (component_id, component) in self.components.iter() {
            let mut locals = BTreeMap::new();
            let mut local_ids = HashSet::new();
            validate_body(
                &component.body,
                &format!("$.components.{component_id}.body"),
                &parameter_types(&component.parameters),
                &mut locals,
                &mut local_ids,
                &HashSet::new(),
                self,
                &mut diagnostics,
            );
        }

        let mut symbolic_upper_bound = None;
        if !diagnostics.iter().any(|diagnostic| {
            matches!(
                diagnostic.code,
                "component_cycle"
                    | "undefined_component"
                    | "external_component_reference"
                    | "resource_bound_overflow"
            )
        }) {
            let mut memo = HashMap::new();
            let mut visiting = HashSet::new();
            for component in self.components.keys() {
                let _ =
                    component_bound(component, self, &mut memo, &mut visiting, &mut diagnostics);
            }
            if !diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "resource_bound_overflow")
            {
                symbolic_upper_bound = bound_body(
                    &self.body,
                    "$.body",
                    self,
                    &mut memo,
                    &mut visiting,
                    &mut diagnostics,
                );
            }
        }
        if !diagnostics.is_empty() {
            symbolic_upper_bound = None;
        }
        MacroDefinitionValidation {
            diagnostics,
            symbolic_upper_bound,
        }
    }

    /// Compact UTF-8 semantic JSON after typed validation, with no terminal LF.
    pub fn canonical_json_bytes(&self) -> Result<Vec<u8>, MacroDefinitionValidation> {
        let validation = self.validate();
        if !validation.is_valid() {
            return Err(validation);
        }
        let mut canonical = self.clone();
        normalize_definition_semantic_aliases(&mut canonical);
        Ok(serde_json::to_vec(&canonical).expect("validated MacroDefinition must serialize"))
    }

    /// Domain-separated full SHA-256 semantic identity.
    pub fn identity(&self) -> Result<MacroDefinitionIdentity, MacroDefinitionValidation> {
        let canonical_json = self.canonical_json_bytes()?;
        Ok(self.identity_from_canonical(canonical_json))
    }

    /// Identity for reporting a legacy-name migration that requires author repair.
    /// This does not make the returned definition valid for catalog admission.
    pub fn migration_identity_allow_core_name(
        &self,
    ) -> Result<MacroDefinitionIdentity, MacroDefinitionValidation> {
        let validation = self.validate();
        if validation.is_valid() {
            return self.identity();
        }
        if validation.diagnostics().is_empty()
            || validation
                .diagnostics()
                .iter()
                .any(|finding| finding.code() != "name_is_core_word")
        {
            return Err(validation);
        }
        let mut canonical = self.clone();
        normalize_definition_semantic_aliases(&mut canonical);
        let canonical_json =
            serde_json::to_vec(&canonical).expect("typed MacroDefinition must serialize");
        Ok(self.identity_from_canonical(canonical_json))
    }

    /// The identity a saved definition was locked by under a retired Saijiki edition
    /// (`inku.saijiki.v1`, `v2`, `v3` or `v4`): its canonical form with
    /// each semantic word spelled through that edition's asset, as the cores of that edition
    /// computed it. It is
    /// not validated against the current vocabulary, whose retired words it may hold; a
    /// migration compares it with a saved lock before moving the lock (SPEC §3.3). `None`
    /// for another edition, or when a word is not in that edition or a value does not read.
    pub fn identity_in_retired_saijiki(&self, edition: &str) -> Option<MacroDefinitionIdentity> {
        let edition = match edition {
            crate::saijiki::SAIJIKI_V1_ASSET_ID => crate::saijiki::SaijikiEdition::V1,
            crate::saijiki::SAIJIKI_V2_ASSET_ID => crate::saijiki::SaijikiEdition::V2,
            crate::saijiki::SAIJIKI_V4_ASSET_ID => crate::saijiki::SaijikiEdition::V4,
            crate::saijiki::SAIJIKI_V3_ASSET_ID => crate::saijiki::SaijikiEdition::V3,
            _ => return None,
        };
        self.qualified_name()?;
        let mut canonical = self.clone();
        normalize_definition_with(&mut canonical, &move |category, id| {
            retired_semantic_ref_id(edition, category, id)
        })?;
        let canonical_json = serde_json::to_vec(&canonical).ok()?;
        Some(self.identity_from_canonical(canonical_json))
    }

    fn identity_from_canonical(&self, canonical_json: Vec<u8>) -> MacroDefinitionIdentity {
        let domain = if self.plugin_v2.is_some() {
            b"inku.macro-definition.v2".as_slice()
        } else {
            MACRO_DEFINITION_DIGEST_DOMAIN
        };
        let mut framed = Vec::with_capacity(domain.len() + 8 + canonical_json.len());
        framed.extend_from_slice(domain);
        framed.extend_from_slice(&(canonical_json.len() as u64).to_be_bytes());
        framed.extend_from_slice(&canonical_json);
        let full_digest: [u8; 32] = Sha256::digest(framed).into();
        let full_digest_hex = crate::lowercase_hex(&full_digest);
        MacroDefinitionIdentity {
            qualified_name: self
                .qualified_name()
                .expect("validated definition must have a qualified name"),
            version: self.version.clone(),
            canonical_json,
            full_digest,
            full_digest_hex,
        }
    }
}

fn normalize_definition_semantic_aliases(definition: &mut MacroDefinition) {
    normalize_definition_with(definition, &canonical_semantic_ref_id)
        .expect("a validated definition's exact decimals and semantic references must read");
}

/// Spell each exact decimal canonically and each semantic reference through `spell`; `None`
/// when a value does not read or `spell` does not know a reference.
fn normalize_definition_with(
    definition: &mut MacroDefinition,
    spell: &SemanticSpelling,
) -> Option<()> {
    normalize_statements_with(&mut definition.body, spell)?;
    for component in definition.components.0.values_mut() {
        normalize_statements_with(&mut component.body, spell)?;
    }
    Some(())
}

/// The canonical id of a semantic reference (category, id), or `None` when it is not known.
type SemanticSpelling = dyn Fn(&str, &str) -> Option<String>;

fn normalize_statements_with(statements: &mut [Statement], spell: &SemanticSpelling) -> Option<()> {
    for statement in statements {
        match statement {
            Statement::Emit { fields, .. } | Statement::Anchor { fields, .. } => {
                for expression in fields.0.values_mut() {
                    normalize_expression_with(expression, spell)?;
                }
            }
            Statement::Use { arguments, .. } => {
                for expression in arguments.0.values_mut() {
                    normalize_expression_with(expression, spell)?;
                }
            }
            Statement::Group { body } => normalize_statements_with(body, spell)?,
            Statement::Repeat { count, body, .. } => {
                normalize_expression_with(count, spell)?;
                normalize_statements_with(body, spell)?;
            }
            Statement::Transform { transform, body } => {
                for expression in [
                    &mut transform.translate_x,
                    &mut transform.translate_y,
                    &mut transform.scale_x,
                    &mut transform.scale_y,
                    &mut transform.rotate_degrees,
                ]
                .into_iter()
                .flatten()
                {
                    normalize_expression_with(expression, spell)?;
                }
                normalize_statements_with(body, spell)?;
            }
            Statement::Vary { choices, body, .. } => {
                if let Some(choices) = choices {
                    for expression in choices {
                        normalize_expression_with(expression, spell)?;
                    }
                }
                normalize_statements_with(body, spell)?;
            }
            Statement::Relation {
                target_path_position,
                ..
            } => {
                if let Some(MacroTargetPathPosition::Exact(position)) = target_path_position {
                    normalize_expression_with(position, spell)?;
                }
            }
        }
    }
    Some(())
}

fn normalize_expression_with(expression: &mut Expression, spell: &SemanticSpelling) -> Option<()> {
    match expression {
        Expression::ExactDecimal { value } => {
            *value = crate::ExactDecimal::parse(value).ok()?.canonical_spelling();
        }
        Expression::List { items } => {
            for item in items {
                normalize_expression_with(item, spell)?;
            }
        }
        Expression::Cycle { items, index } => {
            normalize_expression_with(index, spell)?;
            for item in items {
                normalize_expression_with(item, spell)?;
            }
        }
        Expression::SemanticRef { category, id } => {
            *id = spell(category, id)?;
        }
        Expression::Number { .. }
        | Expression::Integer { .. }
        | Expression::Boolean { .. }
        | Expression::Parameter { .. }
        | Expression::Local { .. } => {}
    }
    Some(())
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum ValueKind {
    Number,
    ExactDecimal,
    Integer,
    Boolean,
    List,
    SemanticRef(String, Option<crate::fluctuation::FluctuationDimension>),
    Unknown,
}

fn legacy_warnings() -> Vec<LegacyWarning> {
    vec![LegacyWarning {
        code: LEGACY_PLUGIN_FORMAT_WARNING,
    }]
}

fn push_diagnostic(
    diagnostics: &mut Vec<MacroDefinitionDiagnostic>,
    code: &'static str,
    path: impl Into<String>,
) {
    diagnostics.push(MacroDefinitionDiagnostic {
        code,
        path: path.into(),
    });
}

fn validate_parameter_map(
    parameters: &SemanticMap<ParameterSchema>,
    path: &str,
    diagnostics: &mut Vec<MacroDefinitionDiagnostic>,
) {
    for (name, schema) in parameters.iter() {
        let parameter_path = format!("{path}.{name}");
        if !is_ascii_identifier(name) {
            push_diagnostic(diagnostics, "invalid_parameter_id", &parameter_path);
        }
        validate_parameter_schema(schema, &parameter_path, diagnostics);
    }
}

fn validate_parameter_schema(
    schema: &ParameterSchema,
    path: &str,
    diagnostics: &mut Vec<MacroDefinitionDiagnostic>,
) {
    match schema {
        ParameterSchema::List { items, .. } => {
            validate_parameter_schema(items, &format!("{path}.items"), diagnostics);
        }
        ParameterSchema::SemanticRef {
            category,
            dimension,
        } => {
            if dimension.is_some() && category != "variation" {
                push_diagnostic(diagnostics, "invalid_semantic_dimension", path);
            }
            if semantic_category_authority(category).is_none() {
                push_diagnostic(diagnostics, "unknown_semantic_category", path);
            }
        }
        ParameterSchema::Integer {
            receives,
            minimum,
            maximum,
            omitted,
            counter,
        } => {
            let valid = match (receives, minimum, maximum, omitted) {
                (None, None, None, None) => counter.is_none(),
                (Some(IntegerReceives::Count), Some(minimum), Some(maximum), Some(omitted)) => {
                    let mut seen = HashSet::new();
                    1 <= *minimum
                        && minimum <= maximum
                        && !omitted.is_empty()
                        && omitted.iter().all(|value| {
                            (*minimum..=*maximum).contains(value) && seen.insert(*value)
                        })
                }
                _ => false,
            };
            if !valid {
                push_diagnostic(diagnostics, "invalid_count_parameter", path);
            }
        }
        ParameterSchema::Number
        | ParameterSchema::ExactDecimal { .. }
        | ParameterSchema::Boolean => {}
    }
}

fn receives_count(schema: &ParameterSchema) -> bool {
    matches!(
        schema,
        ParameterSchema::Integer {
            receives: Some(IntegerReceives::Count),
            ..
        }
    )
}

fn parameter_types(parameters: &SemanticMap<ParameterSchema>) -> BTreeMap<String, ValueKind> {
    parameters
        .iter()
        .map(|(name, schema)| (name.clone(), parameter_kind(schema)))
        .collect()
}

fn parameter_kind(schema: &ParameterSchema) -> ValueKind {
    match schema {
        ParameterSchema::Number => ValueKind::Number,
        ParameterSchema::ExactDecimal { .. } => ValueKind::ExactDecimal,
        ParameterSchema::Integer { .. } => ValueKind::Integer,
        ParameterSchema::Boolean => ValueKind::Boolean,
        ParameterSchema::List { .. } => ValueKind::List,
        ParameterSchema::SemanticRef {
            category,
            dimension,
        } => ValueKind::SemanticRef(category.clone(), *dimension),
    }
}

#[allow(clippy::too_many_arguments)]
fn validate_body(
    body: &[Statement],
    path: &str,
    parameters: &BTreeMap<String, ValueKind>,
    locals: &mut BTreeMap<String, ValueKind>,
    used_local_ids: &mut HashSet<String>,
    inherited_targets: &HashSet<String>,
    definition: &MacroDefinition,
    diagnostics: &mut Vec<MacroDefinitionDiagnostic>,
) {
    let mut targets = inherited_targets.clone();
    for (index, statement) in body.iter().enumerate() {
        let statement_path = format!("{path}[{index}]");
        let declared = match statement {
            Statement::Anchor { name, .. } => Some((name, format!("{statement_path}.name"))),
            Statement::Emit {
                binding: Some(binding),
                ..
            } => Some((binding, format!("{statement_path}.binding"))),
            _ => None,
        };
        if let Some((name, declaration_path)) = declared {
            if !is_ascii_identifier(name) {
                push_diagnostic(
                    diagnostics,
                    "invalid_anchor_or_binding_id",
                    declaration_path,
                );
            } else if !targets.insert(name.clone()) {
                push_diagnostic(diagnostics, "duplicate_anchor_or_binding", declaration_path);
            }
        }
    }

    for (index, statement) in body.iter().enumerate() {
        let statement_path = format!("{path}[{index}]");
        match statement {
            Statement::Emit { fields, .. } => {
                for (field, expression) in fields.iter() {
                    let expression_path = format!("{statement_path}.fields.{field}");
                    if ExactDecimalDimension::from_field(field).is_some() {
                        let kind = validate_expression(
                            expression,
                            &expression_path,
                            parameters,
                            locals,
                            diagnostics,
                        );
                        if !matches!(
                            kind,
                            Some(ValueKind::ExactDecimal) | Some(ValueKind::Unknown)
                        ) {
                            push_diagnostic(
                                diagnostics,
                                "geometry_field_requires_exact_decimal",
                                &expression_path,
                            );
                        }
                        continue;
                    }
                    if field == "count" || field == "sides" {
                        let kind = validate_expression(
                            expression,
                            &expression_path,
                            parameters,
                            locals,
                            diagnostics,
                        );
                        if !matches!(kind, Some(ValueKind::Integer) | Some(ValueKind::Unknown)) {
                            push_diagnostic(
                                diagnostics,
                                "invalid_emit_count_type",
                                &expression_path,
                            );
                        }
                        // Exact values, including parameter/local values, are checked
                        // by the shared consumer. Only omission receives a default.
                        continue;
                    }
                    let dimension = crate::fluctuation::FluctuationDimension::from_field(field);
                    let expected_category = if dimension.is_some() {
                        "variation"
                    } else if field == "layout_direction" {
                        "angle"
                    } else if field == "surface_intensity" {
                        "handling"
                    } else if matches!(
                        field.as_str(),
                        "proportion_aspect" | "proportion_width_extent" | "proportion_arc_form"
                    ) {
                        "ratio"
                    } else {
                        field.as_str()
                    };
                    if !matches!(
                        semantic_category_authority(expected_category),
                        Some(SemanticCategoryAuthority::Asset(_))
                            | Some(SemanticCategoryAuthority::CoreModifier)
                    ) {
                        push_diagnostic(diagnostics, "unknown_semantic_field", &expression_path);
                    }
                    let kind = validate_expression(
                        expression,
                        &expression_path,
                        parameters,
                        locals,
                        diagnostics,
                    );
                    match kind {
                        Some(ValueKind::SemanticRef(category, actual_dimension))
                            if category == expected_category
                                && (dimension.is_none()
                                    || actual_dimension.is_none()
                                    || dimension == actual_dimension) => {}
                        Some(ValueKind::Unknown) | None => {}
                        _ => push_diagnostic(
                            diagnostics,
                            "semantic_field_requires_matching_reference",
                            &expression_path,
                        ),
                    }
                }
            }
            Statement::Use {
                component,
                arguments,
            } => {
                if !is_ascii_identifier(component) {
                    push_diagnostic(
                        diagnostics,
                        "external_component_reference",
                        format!("{statement_path}.component"),
                    );
                } else if let Some(component_definition) = definition.components.get(component) {
                    for (argument, expression) in arguments.iter() {
                        let argument_path = format!("{statement_path}.arguments.{argument}");
                        let actual = validate_expression(
                            expression,
                            &argument_path,
                            parameters,
                            locals,
                            diagnostics,
                        );
                        match component_definition.parameters.get(argument) {
                            Some(expected) => {
                                if let Some(actual) = actual
                                    && !kinds_compatible(&parameter_kind(expected), &actual)
                                {
                                    push_diagnostic(
                                        diagnostics,
                                        "argument_type_mismatch",
                                        &argument_path,
                                    );
                                }
                            }
                            None => {
                                push_diagnostic(diagnostics, "unknown_argument", &argument_path)
                            }
                        }
                    }
                    for required in component_definition.parameters.keys() {
                        if arguments.get(required).is_none() {
                            push_diagnostic(
                                diagnostics,
                                "missing_argument",
                                format!("{statement_path}.arguments.{required}"),
                            );
                        }
                    }
                } else {
                    push_diagnostic(
                        diagnostics,
                        "undefined_component",
                        format!("{statement_path}.component"),
                    );
                    for (argument, expression) in arguments.iter() {
                        validate_expression(
                            expression,
                            &format!("{statement_path}.arguments.{argument}"),
                            parameters,
                            locals,
                            diagnostics,
                        );
                    }
                }
            }
            Statement::Group { body } => validate_body(
                body,
                &format!("{statement_path}.body"),
                parameters,
                &mut locals.clone(),
                used_local_ids,
                &targets,
                definition,
                diagnostics,
            ),
            Statement::Anchor { fields, .. } => {
                if fields.is_empty() {
                    continue;
                }
                let has_place = fields.0.contains_key("place");
                let has_x = fields.0.contains_key("position_x");
                let has_y = fields.0.contains_key("position_y");
                if has_place == (has_x && has_y) || has_x != has_y {
                    push_diagnostic(
                        diagnostics,
                        "anchor_requires_one_explicit_position",
                        format!("{statement_path}.fields"),
                    );
                }
                for (field, expression) in fields.iter() {
                    let expression_path = format!("{statement_path}.fields.{field}");
                    if matches!(field.as_str(), "position_x" | "position_y") {
                        let kind = validate_expression(
                            expression,
                            &expression_path,
                            parameters,
                            locals,
                            diagnostics,
                        );
                        if !matches!(
                            kind,
                            Some(ValueKind::ExactDecimal) | Some(ValueKind::Unknown)
                        ) {
                            push_diagnostic(
                                diagnostics,
                                "geometry_field_requires_exact_decimal",
                                &expression_path,
                            );
                        }
                    } else if field == "place" {
                        let kind = validate_expression(
                            expression,
                            &expression_path,
                            parameters,
                            locals,
                            diagnostics,
                        );
                        match kind {
                            Some(ValueKind::SemanticRef(category, _)) if category == "place" => {}
                            Some(ValueKind::Unknown) | None => {}
                            _ => push_diagnostic(
                                diagnostics,
                                "semantic_field_requires_matching_reference",
                                &expression_path,
                            ),
                        }
                    } else {
                        push_diagnostic(diagnostics, "unknown_anchor_field", &expression_path);
                        validate_expression(
                            expression,
                            &expression_path,
                            parameters,
                            locals,
                            diagnostics,
                        );
                    }
                }
            }
            Statement::Relation {
                kind,
                from,
                to,
                target_path_position,
                target_endpoint,
            } => {
                if target_endpoint.is_some()
                    && (kind != "connected" || target_path_position.is_some())
                {
                    push_diagnostic(
                        diagnostics,
                        "invalid_endpoint_target",
                        format!("{statement_path}.target_endpoint"),
                    );
                }
                if let Some(position) = target_path_position {
                    let path = format!("{statement_path}.target_path_position");
                    if kind != "connected" {
                        push_diagnostic(diagnostics, "path_position_requires_connected", &path);
                    }
                    if let MacroTargetPathPosition::Exact(position) = position
                        && !matches!(
                            validate_expression(position, &path, parameters, locals, diagnostics),
                            Some(ValueKind::Number | ValueKind::Integer)
                        )
                    {
                        push_diagnostic(diagnostics, "path_position_requires_number", &path);
                    }
                }
                if !known_relation(kind) {
                    push_diagnostic(
                        diagnostics,
                        "unknown_semantic_id",
                        format!("{statement_path}.kind"),
                    );
                }
                for (field, target) in [("from", from), ("to", to)] {
                    if !targets.contains(target) {
                        push_diagnostic(
                            diagnostics,
                            "undefined_anchor",
                            format!("{statement_path}.{field}"),
                        );
                    }
                }
            }
            Statement::Repeat {
                count,
                maximum,
                index,
                body,
            } => {
                let count_kind = validate_expression(
                    count,
                    &format!("{statement_path}.count"),
                    parameters,
                    locals,
                    diagnostics,
                );
                if !matches!(
                    count_kind,
                    Some(ValueKind::Integer) | Some(ValueKind::Unknown)
                ) {
                    push_diagnostic(
                        diagnostics,
                        "invalid_repeat_count",
                        format!("{statement_path}.count"),
                    );
                }
                if let Expression::Integer { value } = count
                    && (*value <= 0 || (*value as u64) > *maximum)
                {
                    push_diagnostic(
                        diagnostics,
                        "invalid_repeat_count",
                        format!("{statement_path}.count"),
                    );
                }
                if *maximum == 0 {
                    push_diagnostic(
                        diagnostics,
                        "unbounded_repeat",
                        format!("{statement_path}.maximum"),
                    );
                }
                let binding_path = format!("{statement_path}.index");
                if !is_ascii_identifier(index) {
                    push_diagnostic(diagnostics, "invalid_local_binding_id", &binding_path);
                } else if !used_local_ids.insert(index.clone()) {
                    push_diagnostic(diagnostics, "duplicate_local_binding", &binding_path);
                }
                let mut child_locals = locals.clone();
                child_locals.insert(index.clone(), ValueKind::Integer);
                validate_body(
                    body,
                    &format!("{statement_path}.body"),
                    parameters,
                    &mut child_locals,
                    used_local_ids,
                    &targets,
                    definition,
                    diagnostics,
                );
            }
            Statement::Transform { transform, body } => {
                let axes = [
                    ("translate_x", &transform.translate_x),
                    ("translate_y", &transform.translate_y),
                    ("scale_x", &transform.scale_x),
                    ("scale_y", &transform.scale_y),
                    ("rotate_degrees", &transform.rotate_degrees),
                ];
                if axes.iter().all(|(_, value)| value.is_none()) {
                    push_diagnostic(
                        diagnostics,
                        "empty_transform",
                        format!("{statement_path}.transform"),
                    );
                }
                for (axis, expression) in axes {
                    if let Some(expression) = expression {
                        let kind = validate_expression(
                            expression,
                            &format!("{statement_path}.transform.{axis}"),
                            parameters,
                            locals,
                            diagnostics,
                        );
                        if !matches!(
                            kind,
                            Some(ValueKind::Number)
                                | Some(ValueKind::Integer)
                                | Some(ValueKind::Unknown)
                        ) {
                            push_diagnostic(
                                diagnostics,
                                "transform_requires_number",
                                format!("{statement_path}.transform.{axis}"),
                            );
                        }
                    }
                }
                validate_body(
                    body,
                    &format!("{statement_path}.body"),
                    parameters,
                    &mut locals.clone(),
                    used_local_ids,
                    &targets,
                    definition,
                    diagnostics,
                );
            }
            Statement::Vary {
                binding,
                domain,
                choices,
                range,
                body,
            } => {
                if !is_ascii_identifier(binding) {
                    push_diagnostic(
                        diagnostics,
                        "invalid_local_binding_id",
                        format!("{statement_path}.binding"),
                    );
                } else if !used_local_ids.insert(binding.clone()) {
                    push_diagnostic(
                        diagnostics,
                        "duplicate_local_binding",
                        format!("{statement_path}.binding"),
                    );
                }
                if !is_ascii_identifier(domain) {
                    push_diagnostic(
                        diagnostics,
                        "invalid_vary_domain",
                        format!("{statement_path}.domain"),
                    );
                }
                let binding_kind = match (choices, range) {
                    (Some(choices), None) => {
                        if choices.is_empty() {
                            push_diagnostic(
                                diagnostics,
                                "empty_vary",
                                format!("{statement_path}.choices"),
                            );
                            ValueKind::Unknown
                        } else {
                            let mut choice_kind = None;
                            for (choice_index, choice) in choices.iter().enumerate() {
                                let kind = validate_expression(
                                    choice,
                                    &format!("{statement_path}.choices[{choice_index}]"),
                                    parameters,
                                    locals,
                                    diagnostics,
                                );
                                if let Some(kind) = kind {
                                    if let Some(first) = &choice_kind
                                        && !kinds_compatible(first, &kind)
                                    {
                                        push_diagnostic(
                                            diagnostics,
                                            "vary_choice_type_mismatch",
                                            format!("{statement_path}.choices[{choice_index}]"),
                                        );
                                    }
                                    choice_kind.get_or_insert(kind);
                                }
                            }
                            choice_kind.unwrap_or(ValueKind::Unknown)
                        }
                    }
                    (None, Some(range)) => {
                        if !range.start.is_finite()
                            || !range.end.is_finite()
                            || !range.step.is_finite()
                            || range.step <= 0.0
                            || range.end < range.start
                            || ((range.end - range.start) / range.step).floor() > u64::MAX as f64
                        {
                            push_diagnostic(
                                diagnostics,
                                "invalid_vary_range",
                                format!("{statement_path}.range"),
                            );
                        }
                        ValueKind::Number
                    }
                    _ => {
                        push_diagnostic(diagnostics, "invalid_vary_source", &statement_path);
                        ValueKind::Unknown
                    }
                };
                let mut child_locals = locals.clone();
                child_locals.insert(binding.clone(), binding_kind);
                validate_body(
                    body,
                    &format!("{statement_path}.body"),
                    parameters,
                    &mut child_locals,
                    used_local_ids,
                    &targets,
                    definition,
                    diagnostics,
                );
            }
        }
    }
}

fn validate_expression(
    expression: &Expression,
    path: &str,
    parameters: &BTreeMap<String, ValueKind>,
    locals: &BTreeMap<String, ValueKind>,
    diagnostics: &mut Vec<MacroDefinitionDiagnostic>,
) -> Option<ValueKind> {
    match expression {
        Expression::ExactDecimal { value } => {
            if let Err(error) = crate::ExactDecimal::parse(value) {
                push_diagnostic(diagnostics, error.code(), path);
            }
            Some(ValueKind::ExactDecimal)
        }
        Expression::Number { value } => {
            if !value.is_finite() {
                push_diagnostic(diagnostics, "non_finite_number", path);
            }
            Some(ValueKind::Number)
        }
        Expression::Integer { .. } => Some(ValueKind::Integer),
        Expression::Boolean { .. } => Some(ValueKind::Boolean),
        Expression::List { items } => {
            for (index, item) in items.iter().enumerate() {
                validate_expression(
                    item,
                    &format!("{path}.items[{index}]"),
                    parameters,
                    locals,
                    diagnostics,
                );
            }
            Some(ValueKind::List)
        }
        Expression::Cycle { items, index } => {
            let index_kind = validate_expression(
                index,
                &format!("{path}.index"),
                parameters,
                locals,
                diagnostics,
            );
            if index_kind != Some(ValueKind::Integer)
                || matches!(index.as_ref(), Expression::Integer { value } if *value < 0)
            {
                push_diagnostic(diagnostics, "invalid_cycle_index", format!("{path}.index"));
            }
            if items.is_empty() {
                push_diagnostic(diagnostics, "empty_cycle", path);
                return None;
            }
            let mut selected_kind = None;
            for (index, item) in items.iter().enumerate() {
                let item_path = format!("{path}.items[{index}]");
                let kind = validate_expression(item, &item_path, parameters, locals, diagnostics);
                if let (Some(expected), Some(actual)) = (&selected_kind, &kind) {
                    if !kinds_compatible(expected, actual) || !kinds_compatible(actual, expected) {
                        push_diagnostic(diagnostics, "heterogeneous_cycle", item_path);
                    }
                } else if selected_kind.is_none() {
                    selected_kind = kind;
                }
            }
            selected_kind
        }
        Expression::Parameter { name } => {
            if !is_ascii_identifier(name) {
                push_diagnostic(diagnostics, "invalid_parameter_id", path);
                return None;
            }
            match parameters.get(name) {
                Some(kind) => Some(kind.clone()),
                None => {
                    push_diagnostic(diagnostics, "undefined_parameter", path);
                    None
                }
            }
        }
        Expression::Local { name } => {
            if !is_ascii_identifier(name) {
                push_diagnostic(diagnostics, "invalid_local_binding_id", path);
                return None;
            }
            match locals.get(name) {
                Some(kind) => Some(kind.clone()),
                None => {
                    push_diagnostic(diagnostics, "undefined_local", path);
                    None
                }
            }
        }
        Expression::SemanticRef { category, id } => {
            if semantic_category_authority(category).is_none() {
                push_diagnostic(diagnostics, "unknown_semantic_category", path);
            } else if !known_semantic_id(category, id) {
                push_diagnostic(diagnostics, "unknown_semantic_id", path);
            }
            Some(ValueKind::SemanticRef(
                category.clone(),
                if category == "variation" {
                    crate::fluctuation::classify_fluctuation_dimension(id)
                } else {
                    None
                },
            ))
        }
    }
}

fn kinds_compatible(expected: &ValueKind, actual: &ValueKind) -> bool {
    expected == actual
        || matches!((expected, actual), (ValueKind::SemanticRef(expected_category, expected_dimension), ValueKind::SemanticRef(actual_category, actual_dimension)) if expected_category == actual_category && (expected_dimension.is_none() || actual_dimension.is_none() || expected_dimension == actual_dimension))
        || matches!((expected, actual), (ValueKind::Number, ValueKind::Integer))
        || matches!(actual, ValueKind::Unknown)
}

fn component_edges(definition: &MacroDefinition) -> BTreeMap<String, Vec<String>> {
    definition
        .components
        .iter()
        .map(|(name, component)| {
            let mut uses = Vec::new();
            collect_component_uses(&component.body, &mut uses);
            (name.clone(), uses)
        })
        .collect()
}

fn collect_component_uses(body: &[Statement], uses: &mut Vec<String>) {
    for statement in body {
        match statement {
            Statement::Use { component, .. } => uses.push(component.clone()),
            Statement::Group { body }
            | Statement::Repeat { body, .. }
            | Statement::Transform { body, .. }
            | Statement::Vary { body, .. } => collect_component_uses(body, uses),
            Statement::Emit { .. } | Statement::Anchor { .. } | Statement::Relation { .. } => {}
        }
    }
}

fn validate_component_cycles(
    edges: &BTreeMap<String, Vec<String>>,
    diagnostics: &mut Vec<MacroDefinitionDiagnostic>,
) {
    let mut state = HashMap::<String, u8>::new();
    let mut reported = BTreeSet::new();
    for component in edges.keys() {
        visit_component(component, 0, edges, &mut state, &mut reported, diagnostics);
    }
}

/// The longest chain of components using one another that a definition may
/// hold. Expansion stops at a depth of 16 on every host, so a longer chain
/// never expands; the check walks the chain by recursion, which a chain of
/// thousands from an imported package would overflow.
const MAX_COMPONENT_CHAIN: usize = 64;

fn visit_component(
    component: &str,
    depth: usize,
    edges: &BTreeMap<String, Vec<String>>,
    state: &mut HashMap<String, u8>,
    reported: &mut BTreeSet<String>,
    diagnostics: &mut Vec<MacroDefinitionDiagnostic>,
) {
    if depth >= MAX_COMPONENT_CHAIN {
        if reported.insert(component.to_owned()) {
            push_diagnostic(
                diagnostics,
                "resource_bound_overflow",
                format!("$.components.{component}"),
            );
        }
        return;
    }
    match state.get(component) {
        Some(2) => return,
        Some(1) => {
            if reported.insert(component.to_owned()) {
                push_diagnostic(
                    diagnostics,
                    "component_cycle",
                    format!("$.components.{component}"),
                );
            }
            return;
        }
        _ => {}
    }
    state.insert(component.to_owned(), 1);
    if let Some(targets) = edges.get(component) {
        for target in targets {
            if edges.contains_key(target) {
                visit_component(target, depth + 1, edges, state, reported, diagnostics);
            }
        }
    }
    state.insert(component.to_owned(), 2);
}

fn bound_body(
    body: &[Statement],
    path: &str,
    definition: &MacroDefinition,
    memo: &mut HashMap<String, u64>,
    visiting: &mut HashSet<String>,
    diagnostics: &mut Vec<MacroDefinitionDiagnostic>,
) -> Option<u64> {
    let mut total = 0_u64;
    for (index, statement) in body.iter().enumerate() {
        let statement_path = format!("{path}[{index}]");
        let value = match statement {
            Statement::Emit { .. } => Some(1),
            Statement::Use { component, .. } => {
                component_bound(component, definition, memo, visiting, diagnostics)
            }
            Statement::Group { body }
            | Statement::Transform { body, .. }
            | Statement::Vary { body, .. } => bound_body(
                body,
                &format!("{statement_path}.body"),
                definition,
                memo,
                visiting,
                diagnostics,
            ),
            Statement::Repeat { maximum, body, .. } => bound_body(
                body,
                &format!("{statement_path}.body"),
                definition,
                memo,
                visiting,
                diagnostics,
            )
            .and_then(|body_bound| body_bound.checked_mul(*maximum)),
            Statement::Anchor { .. } | Statement::Relation { .. } => Some(0),
        };
        let Some(value) = value else {
            push_diagnostic(diagnostics, "resource_bound_overflow", &statement_path);
            return None;
        };
        let Some(next) = total.checked_add(value) else {
            push_diagnostic(diagnostics, "resource_bound_overflow", &statement_path);
            return None;
        };
        total = next;
    }
    Some(total)
}

fn component_bound(
    component: &str,
    definition: &MacroDefinition,
    memo: &mut HashMap<String, u64>,
    visiting: &mut HashSet<String>,
    diagnostics: &mut Vec<MacroDefinitionDiagnostic>,
) -> Option<u64> {
    if let Some(value) = memo.get(component) {
        return Some(*value);
    }
    if !visiting.insert(component.to_owned()) {
        return None;
    }
    let definition_body = definition.components.get(component)?;
    let value = bound_body(
        &definition_body.body,
        &format!("$.components.{component}.body"),
        definition,
        memo,
        visiting,
        diagnostics,
    );
    visiting.remove(component);
    let value = value?;
    memo.insert(component.to_owned(), value);
    Some(value)
}

#[derive(Clone, Copy)]
enum SemanticCategoryAuthority {
    Asset(&'static str),
    Relation,
    CoreModifier,
}

fn semantic_category_authority(category: &str) -> Option<SemanticCategoryAuthority> {
    if category == "relation" {
        return Some(SemanticCategoryAuthority::Relation);
    }
    if matches!(category, "thinness" | "relative_scale" | "shape_form") {
        return Some(SemanticCategoryAuthority::CoreModifier);
    }
    SEMANTIC_CATEGORIES.iter().find_map(|(known, asset)| {
        (*known == category).then_some(SemanticCategoryAuthority::Asset(asset))
    })
}

// Closed identifiers inside definitions only. They never contribute parser surfaces.
fn definition_ids(category: &str) -> Option<&'static [&'static str]> {
    match category {
        "angle" => Some(&[
            "horizontal",
            "vertical",
            "diagonal",
            "rising",
            "falling",
            "left_rising",
            "left_falling",
            "rotated",
        ]),
        "place" => Some(&[
            "top",
            "bottom",
            "center",
            "left_edge",
            "right_edge",
            "top_edge",
            "bottom_edge",
            "start",
            "end",
            "partway",
            "corner",
        ]),
        "ratio" => Some(&[
            "tall",
            "wide",
            "full_width",
            "half_width",
            "semicircle",
            "crescent",
        ]),
        "relation" => Some(&[
            "along",
            "not_touching",
            "touching",
            "cutting",
            "between",
            "connected",
            "resting_on",
            "inside",
            "overlapping",
            "crossing",
            "mirrored",
        ]),
        _ => None,
    }
}
fn known_relation(value: &str) -> bool {
    definition_ids("relation").is_some_and(|ids| ids.contains(&value))
}

fn known_semantic_id(category: &str, id: &str) -> bool {
    canonical_semantic_ref_id(category, id).is_some()
}

/// A semantic reference spelled as a retired edition spelled it: an asset word or a relation
/// through that edition's asset; the core modifiers, which no edition's asset holds, as now.
fn retired_semantic_ref_id(
    edition: crate::saijiki::SaijikiEdition,
    category: &str,
    id: &str,
) -> Option<String> {
    match semantic_category_authority(category)? {
        SemanticCategoryAuthority::Relation => edition
            .asset()
            .relations
            .iter()
            .any(|relation| relation.relation_type == id)
            .then(|| id.to_owned()),
        SemanticCategoryAuthority::CoreModifier => {
            crate::CoreModifierValue::from_semantic_ref(category, id)
                .map(|value| value.as_str().to_owned())
        }
        SemanticCategoryAuthority::Asset(asset_key) => {
            crate::saijiki::canonical_semantic_id_in(edition, asset_key, id)
                .ok()
                .flatten()
        }
    }
}

pub(crate) fn canonical_semantic_ref_id(category: &str, id: &str) -> Option<String> {
    if let Some(ids) = definition_ids(category) {
        return ids.contains(&id).then(|| id.to_owned());
    }
    match semantic_category_authority(category)? {
        SemanticCategoryAuthority::Relation => known_relation(id).then(|| id.to_owned()),
        SemanticCategoryAuthority::CoreModifier => {
            crate::CoreModifierValue::from_semantic_ref(category, id)
                .map(|value| value.as_str().to_owned())
        }
        // Saijiki v4 has no したじ category; its word is moved (`moved_word_semantic_id`).
        SemanticCategoryAuthority::Asset(asset_key) => match canonical_semantic_id(asset_key, id) {
            Ok(id) => id,
            Err(crate::SaijikiProjectionError::MissingCategory { .. }) => None,
            Err(error) => panic!("embedded Saijiki semantic aliases must validate: {error}"),
        }
        .or_else(|| moved_word_semantic_id(category, id)),
    }
}

/// A word Saijiki v4 moved to another category keeps its Macro semantic category
/// (`semantic_category`): its id under that category, wherever the asset now holds it.
fn moved_word_semantic_id(category: &str, id: &str) -> Option<String> {
    saijiki_asset()
        .categories
        .iter()
        .flat_map(|asset_category| &asset_category.words)
        .find(|word| {
            word.semantic_category.as_deref() == Some(category)
                && crate::saijiki::word_id(word).as_deref() == Some(id)
        })
        .and_then(crate::saijiki::word_id)
}

fn is_ascii_identifier(value: &str) -> bool {
    let mut characters = value.bytes();
    matches!(characters.next(), Some(first) if first.is_ascii_alphabetic())
        && characters
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, b'_' | b'-'))
}

/// Validate a semantic version with the exact grammar used by [`MacroDefinition`].
///
/// This public wrapper lets document locks reuse the definition identity grammar
/// without copying or widening it.
pub fn validate_macro_definition_semantic_version(value: &str) -> bool {
    is_semantic_version(value)
}

fn is_semantic_version(value: &str) -> bool {
    if value.is_empty() || !value.is_ascii() {
        return false;
    }
    let (without_build, build) = match value.split_once('+') {
        Some((left, right)) if !right.contains('+') => (left, Some(right)),
        Some(_) => return false,
        None => (value, None),
    };
    let (core, prerelease) = match without_build.split_once('-') {
        Some((left, right)) => (left, Some(right)),
        None => (without_build, None),
    };
    let core_parts = core.split('.').collect::<Vec<_>>();
    if core_parts.len() != 3 || !core_parts.iter().all(|part| valid_numeric_identifier(part)) {
        return false;
    }
    if !core_parts.iter().all(|part| part.parse::<u64>().is_ok()) {
        return false;
    }
    prerelease.is_none_or(|part| valid_dot_identifiers(part, true))
        && build.is_none_or(|part| valid_dot_identifiers(part, false))
}

fn valid_dot_identifiers(value: &str, reject_numeric_leading_zero: bool) -> bool {
    !value.is_empty()
        && value.split('.').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
                && (!reject_numeric_leading_zero
                    || !part.bytes().all(|byte| byte.is_ascii_digit())
                    || valid_numeric_identifier(part))
        })
}

fn valid_numeric_identifier(value: &str) -> bool {
    !value.is_empty()
        && value.bytes().all(|byte| byte.is_ascii_digit())
        && (value == "0" || !value.starts_with('0'))
}

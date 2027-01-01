//! Deterministic editor operations. No compiler completion or provider calls.
use inku_ddl::{NormalizedDdlDocument, SourceSpan, placement_record::PlacementRecord};
use inku_score::math::DetFloat;
use serde::Deserialize;
use serde_json::{Value, json};

pub(crate) mod ranges;

#[derive(Deserialize)]
struct Input {
    source: String,
    config: Option<crate::machine::PipelineConfig>,
    placement_record: Option<Value>,
    completion_ranges: Option<Value>,
    migration_placement: Option<crate::machine::MigrationPlacement>,
    opened_source: Option<String>,
    description_ddl: Option<Value>,
    laws_basis: Option<crate::laws_record::LawsBasis>,
    drag: Option<[f64; 6]>,
    operation: Option<String>,
    index: Option<usize>,
    numbers: Option<Vec<String>>,
}

impl Input {
    /// A host that sends its run configuration also sends the source limit it
    /// draws with: a longer source (or opened source) is not read.
    fn within_limit(&self) -> bool {
        self.config.as_ref().is_none_or(|config| {
            [Some(self.source.as_str()), self.opened_source.as_deref()]
                .into_iter()
                .flatten()
                .all(|source| crate::recompose::source_within_limit(config, source))
        })
    }
    fn document(&self) -> Option<NormalizedDdlDocument> {
        self.document_for(&self.source)
    }
    fn document_for(&self, source: &str) -> Option<NormalizedDdlDocument> {
        if let Some(c) = &self.config {
            crate::recompose::document(source, c.language, &c.definitions)
        } else {
            let language =
                inku_ddl::resolve_instruction_language(source, Some("auto"), "ja").ok()?;
            NormalizedDdlDocument::new(source, language, vec![]).ok()
        }
    }
    fn resolve(&self, doc: &NormalizedDdlDocument) -> PlacementRecord {
        let old = self
            .completion_ranges
            .as_ref()
            .and_then(|v| serde_json::from_value(v.clone()).ok());
        let mut set = PlacementRecord::resolve(doc, self.placement_record.as_ref(), old.as_ref());
        for p in inku_ddl::placement_record::turns(doc) {
            set.phrases.push(p);
            set.matches.push(inku_ddl::placement_record::Match {
                index: None,
                state: "unrecorded",
            });
        }
        set
    }
}

fn span(source: &str, s: SourceSpan) -> Value {
    json!({"start":s.start_byte,"end":s.end_byte,"utf16_start":source[..s.start_byte].encode_utf16().count(),"utf16_end":source[..s.end_byte].encode_utf16().count()})
}

pub(crate) fn references(
    doc: &NormalizedDdlDocument,
    phrases: &[inku_ddl::placement_record::WrittenPlacement],
) -> std::collections::HashMap<usize, Value> {
    let mut refs = std::collections::HashMap::new();
    for p in phrases {
        refs.entry(p.sentence_number)
            .or_insert_with(|| json!({"sentence":p.sentence,"numbers":p.numbers}));
    }
    if let Ok(stream) = inku_ddl::parse_clause_stream(doc) {
        for (i, c) in stream.clauses.iter().enumerate() {
            if let std::collections::hash_map::Entry::Vacant(entry) = refs.entry(i + 1)
                && let Some(value) = numeric_reference(doc, c.span)
            {
                entry.insert(value);
            }
        }
    }
    refs
}

fn numeric_reference(doc: &NormalizedDdlDocument, span: SourceSpan) -> Option<Value> {
    let mut sentence = doc.source()[span.start_byte..span.end_byte].to_owned();
    let n = crate::description_laws::parse_with_locks(&sentence, doc.language(), &[], Some(&[]))?;
    for &(a, b) in n.spans.iter().rev() {
        sentence.replace_range(a..b, "￼");
    }
    Some(
        json!({"sentence":sentence,"numbers":n.values.iter().copied().map(inku_ddl::numeric_range::number_text).collect::<Vec<_>>() }),
    )
}

fn flags(
    current: &std::collections::HashSet<Value>,
    state: &str,
    r: Option<&Value>,
) -> Vec<&'static str> {
    let mut flags = vec![];
    if state != "placed" {
        return flags;
    }
    if let Some(r) = r {
        if r["by"] == "law" {
            flags.push("law_fitted");
        }
        if let Some(refs) = r["refs"].as_array()
            && refs.iter().any(|item| !current.contains(item))
        {
            flags.push("reference_moved");
        }
    }
    flags
}

use crate::description_laws::{self as laws, ThingDocument, ThingSentence};
use inku_ddl::{
    numeric_range::{measure, number_text},
    placement_record::WrittenPlacement,
};
use std::collections::{BTreeMap, BTreeSet};

fn coordinates(kind: &str, numbers: &[String]) -> Option<Vec<f64>> {
    let values = numbers
        .iter()
        .map(|x| {
            let v = measure(x, inku_ddl::ResolvedInstructionLanguage::En)?;
            let f = v.numerator() as f64 / v.denominator() as f64;
            (kind == "angle" || (0.0..=1.0).contains(&f)).then_some(f)
        })
        .collect::<Option<Vec<_>>>()?;
    match (kind, values.as_slice()) {
        ("angle", [_]) => Some(values),
        ("path", v) if (6..=96).contains(&v.len()) && v.len().is_multiple_of(2) => Some(values),
        ("point", [_, _]) | ("segment", [_, _, _, _]) => Some(values),
        ("range", [l, r, t, b]) if l < r && t < b => Some(values),
        _ => None,
    }
}

fn paper_units(input: &Input, doc: &NormalizedDdlDocument) -> [f64; 2] {
    let lang = doc.language();
    let ratio = doc
        .source()
        .lines()
        .find_map(|l| inku_ddl::declared_canvas_ratio(l.trim().trim_end_matches(['。', '.']), lang))
        .map(|r| [r.width_units, r.height_units])
        .or_else(|| {
            let f = inku_score::lookup_canvas_format(
                input.config.as_ref()?.compiler.host.canvas_format_id(),
            )
            .ok()?;
            Some([f.width_units, f.height_units])
        })
        .unwrap_or([1, 1]);
    ratio.map(|v| f64::from(v) / f64::from(ratio[0].min(ratio[1])))
}

/// A fixed point in the instruction is a center. A sampled position,
/// including a range containing just one mark, is not.
struct Pivot {
    x: f64,
    y: f64,
    units: [f64; 2],
}
impl Pivot {
    fn read(
        input: &Input,
        doc: &NormalizedDdlDocument,
        stream: &inku_ddl::ClauseStream,
        p: &WrittenPlacement,
        units: [f64; 2],
    ) -> Option<Self> {
        if p.kind != "angle" || p.numbers.is_empty() {
            return None;
        }
        let span = stream.clauses.get(p.sentence_number - 1)?.span;
        let line = &doc.source()[span.start_byte..span.end_byte];
        let defs = input
            .config
            .as_ref()
            .map_or(&[][..], |c| c.definitions.as_slice());
        let n =
            laws::parse_with_locks(line, doc.language(), defs, laws::locks_of(defs).as_deref())?;
        if n.kind != laws::PlaceKind::Point || n.count != 1 || n.row || n.rotation_span.is_none() {
            return None;
        }
        if let Some(c) = &input.config {
            let sentence = laws::locked_document(line, doc.language(), defs)?;
            let score = crate::core_boundary::compile_committed(sentence, defs, &c.compiler)
                .ok()?
                .score?;
            if score.instructions.len() != 1 {
                return None;
            }
        }
        Some(Self {
            x: n.values[0],
            y: n.values[1],
            units,
        })
    }

    fn vector(&self, numbers: &[String]) -> Option<[f64; 2]> {
        let a = inku_ddl::placement_record::recorded_number("angle", numbers.first()?)?;
        let degrees = a.numerator() as f64 / a.denominator() as f64;
        if degrees >= 360.0 {
            return None;
        }
        let (sin, cos) = degrees.to_radians().dsin_cos();
        let mut length = 0.09_f64;
        for (pos, dir, unit) in [(self.x, cos, self.units[0]), (self.y, sin, self.units[1])] {
            if dir.abs() > 1e-9 {
                let edge = if dir > 0.0 { 1.0 - pos } else { pos };
                length = length.min(edge * unit / dir.abs());
            }
        }
        Some([length * cos / self.units[0], length * sin / self.units[1]])
    }

    fn mark(&self, numbers: &[String]) -> Option<Value> {
        let [dx, dy] = self.vector(numbers)?;
        let (u, v) = (self.x + dx, self.y + dy);
        Some(
            json!({"shape":"turn","x":self.x,"y":self.y,"x2":u,"y2":v,"width":dx,"height":dy,"cx":u,"cy":v}),
        )
    }

    fn turn(&self, numbers: &[String], [x, y, u, v, w, h]: [f64; 6]) -> Option<Vec<String>> {
        if w <= 0.0 || h <= 0.0 {
            return None;
        }
        let [dx, dy] = self.vector(numbers)?;
        let (a, b) = (dx * w + (u - x), dy * h + (v - y));
        if a.dhypot(b) < 1e-6 {
            return Some(numbers.to_vec());
        }
        let degrees = b.datan2(a).to_degrees().rem_euclid(360.);
        Some(vec![(degrees.round() as u16 % 360).to_string()])
    }
}

fn mark(kind: &str, numbers: &[String]) -> Option<Value> {
    let v = coordinates(kind, numbers)?;
    if kind == "path" {
        let points = v.as_chunks::<2>().0.iter().collect::<Vec<_>>();
        return Some(
            json!({"shape":"polyline","points":points,"x":v[0],"y":v[1],"x2":v[v.len()-2],"y2":v[v.len()-1],"cx":v[0],"cy":v[1],"width":0,"height":0}),
        );
    }
    let (shape, x, y, u, w) = match kind {
        "point" => ("cross", v[0], v[1], v[0], v[1]),
        "range" => ("frame", v[0], v[2], v[1], v[3]),
        "segment" => ("line", v[0], v[1], v[2], v[3]),
        _ => return None,
    };
    Some(
        json!({"shape":shape,"x":x,"y":y,"x2":u,"y2":w,"width":u-x,"height":w-y,"cx":(x+u)/2.,"cy":(y+w)/2.}),
    )
}

fn translate(p: &WrittenPlacement, [x, y, u, v, width, height]: [f64; 6]) -> Option<Vec<String>> {
    if width <= 0. || height <= 0. {
        return None;
    }
    let mut values = coordinates(p.kind, &p.numbers)?;
    for (axis, d) in [(0, (u - x) / width), (1, (v - y) / height)] {
        let indices: Vec<_> = (0..values.len())
            .filter(|i| {
                if p.kind == "range" {
                    i / 2 == axis
                } else {
                    i % 2 == axis
                }
            })
            .collect();
        let lo = indices.iter().map(|i| values[*i]).fold(1., f64::min);
        let hi = indices.iter().map(|i| values[*i]).fold(0., f64::max);
        for i in indices {
            values[i] += d.clamp(-lo, 1. - hi);
        }
    }
    Some(
        values
            .into_iter()
            .zip(&p.numbers)
            .map(|(v, old)| {
                if let Some(original) = measure(old, inku_ddl::ResolvedInstructionLanguage::En)
                    && v == original.numerator() as f64 / original.denominator() as f64
                {
                    return old.clone();
                }
                // A translated third can be one ulp off after subtraction.
                // Decimal rounding would lose the exact named-range match.
                if p.kind == "range" && p.quotes.is_none() && !p.words.is_empty() {
                    for n in [1, 2] {
                        if (v - f64::from(n) / 3.).abs() <= f64::EPSILON {
                            return format!("{n}/3");
                        }
                    }
                }
                number_text(v)
            })
            .collect(),
    )
}

fn signature(line: &str, lang: inku_ddl::ResolvedInstructionLanguage) -> String {
    let mut key = line
        .trim()
        .trim_end_matches(['。', '.', '!', '！', '?', '？'])
        .trim()
        .to_string();
    let phrase = inku_ddl::numeric_range::placement_phrase::phrases(&key, lang).find(|p| !p.angle);
    if let Some(p) = phrase {
        key.replace_range(p.span.start_byte..p.span.end_byte, "￼");
    }
    key
}

struct Target {
    law: String,
    thing: u64,
    numbers: Vec<String>,
}

/// Never use an edited line's ordinal to look up the original thing.
fn typed_targets(input: &Input, set: &PlacementRecord) -> Option<BTreeMap<usize, Target>> {
    let b = input.laws_basis.as_ref()?;
    let c = input.config.as_ref()?;
    let side = &set.record["typed_laws"];
    let plan: crate::laws::ComposedPlan = serde_json::from_value(side["plan"].clone()).ok()?;
    let plugins = crate::prompts::work_plan_plugins(&c.definitions);
    if plan.ranges.len() != plan.plan.layers.len() || plan.joints.len() != plan.plan.layers.len() {
        return None;
    }
    if plan.source(c.language, &plugins) != b.composed {
        return None;
    }
    let doc = crate::recompose::document(&b.composed, c.language, &c.definitions)?;
    let delivery =
        crate::core_boundary::compile_committed(doc, &c.definitions, &c.compiler).ok()?;
    let context = crate::laws::LawsContext::new_with_plugins(
        delivery.score?,
        &plan,
        c.compiler.host.palette(),
        c.compiler.host.canvas_format_id(),
        &plugins,
        crate::laws::ScoreLimits::of(&c.compiler),
    )?;
    let reply =
        json!({"main_law":b.main_law,"laws":b.laws,"reason":b.reason,"description_counts":[]});
    let chosen = crate::laws::apply_laws_without_count_rule(&reply, &context, &plan).ok()?;
    let mut goals = BTreeMap::new();
    for (i, p) in set.phrases.iter().enumerate() {
        let Some(j) = set.matches[i].index else {
            continue;
        };
        let entry = &set.record["placements"][j];
        let Some(layer) = entry["layer"]
            .as_u64()
            .and_then(|k| usize::try_from(k).ok())
        else {
            continue;
        };
        let Some(original) = side["order"][layer]
            .as_u64()
            .and_then(|k| usize::try_from(k).ok())
        else {
            continue;
        };
        if entry["sentence"] != p.sentence
            || set
                .phrases
                .iter()
                .filter(|q| q.sentence == p.sentence && q.kind == p.kind)
                .count()
                != 1
        {
            continue;
        }
        let mut hits = chosen
            .print
            .composed
            .iter()
            .enumerate()
            .filter(|(_, k)| **k == original);
        let Some((pos, _)) = hits.next() else {
            continue;
        };
        if hits.next().is_some() {
            continue;
        }
        let Some(edit) = chosen.print.numeric.get(pos).and_then(Option::as_ref) else {
            continue;
        };
        use inku_ddl::work_plan::NumericPlace;
        let v = match (p.kind, edit.place, edit.turn) {
            ("angle", _, Some(d)) => vec![d],
            ("point", Some(NumericPlace::Point { at }), _) => at.to_vec(),
            (
                "range",
                Some(NumericPlace::Range {
                    bounds: [l, t, r, b],
                }),
                _,
            ) => vec![l, r, t, b],
            ("segment", Some(NumericPlace::Segment { from, to }), _) => [from, to].concat(),
            _ => continue,
        };
        let Some(old) = coordinates(p.kind, &p.numbers) else {
            continue;
        };
        if v.len() != old.len() || v.iter().zip(old).all(|(a, b)| (a - b).abs() <= 1e-6) {
            continue;
        }
        let law = chosen
            .named
            .get(&(original + plan.plan.plugins.len()))
            .and_then(|names| names.first())
            .copied()
            .unwrap_or(&b.main_law);
        goals.insert(
            i,
            Target {
                law: law.to_owned(),
                thing: layer as u64,
                numbers: v.into_iter().map(number_text).collect(),
            },
        );
    }
    Some(goals)
}

// A rebuilt card can have several identical sentence templates. The
// matched placement owns its own goal, even when its neighbors share words.
fn targets(
    input: &Input,
    doc: &NormalizedDdlDocument,
    set: &PlacementRecord,
) -> Option<BTreeMap<usize, Target>> {
    let mut goals = calculated_targets(input, doc, set).unwrap_or_default();
    for (i, (p, m)) in set.phrases.iter().zip(&set.matches).enumerate() {
        let Some(j) = m.index else { continue };
        let r = &set.record["placements"][j];
        let Some(law) = r["law"]
            .as_str()
            .filter(|s| matches!(*s, "C1" | "C2" | "C3" | "C4" | "C5" | "C6"))
        else {
            continue;
        };
        if p.kind == "angle"
            || r["kind"] != p.kind
            || !(m.state == "numbers_changed" || r["stage"] == "place")
        {
            continue;
        }
        let Ok(numbers) = serde_json::from_value::<Vec<String>>(r["goal"].clone()) else {
            continue;
        };
        if numbers != p.numbers && p.moved(doc, &numbers).is_some() {
            goals.insert(
                i,
                Target {
                    law: law.to_owned(),
                    thing: r["thing"]
                        .as_u64()
                        .or_else(|| r["layer"].as_u64())
                        .unwrap_or_default(),
                    numbers,
                },
            );
        }
    }
    Some(goals)
}
fn calculated_targets(
    input: &Input,
    doc: &NormalizedDdlDocument,
    set: &PlacementRecord,
) -> Option<BTreeMap<usize, Target>> {
    let edited = |i: usize| {
        let m = &set.matches[i];
        matches!(m.state, "numbers_changed" | "words_changed")
            || m.index.is_some_and(|j| {
                let entry = &set.record["placements"][j];
                entry["by"] == "placer" && entry["stage"] == "place"
            })
    };
    if input.laws_basis.is_some() && set.record.get("typed_laws").is_some() {
        let mut goals = typed_targets(input, set)?;
        goals.retain(|i, _| edited(*i));
        return Some(goals);
    }
    if !set
        .phrases
        .iter()
        .any(|p| p.quotes.is_some() && !p.numbers.is_empty())
    {
        return None;
    }
    let composition = &input.description_ddl.as_ref()?["composition"];
    let answer: crate::description_composition::CompositionAnswer =
        serde_json::from_value(composition["answer"].clone()).ok()?;
    if !(0..set.phrases.len()).any(edited) {
        return Some(BTreeMap::new());
    }
    let lang = doc.language();
    let mut by_text: BTreeMap<String, BTreeSet<u64>> = BTreeMap::new();
    for item in ["known", "drawn"]
        .iter()
        .flat_map(|k| composition[*k].as_array().into_iter().flatten())
    {
        let key = signature(item["text"].as_str()?, lang);
        by_text
            .entry(key)
            .or_default()
            .insert(item["thing"].as_u64()?);
    }
    let stream = inku_ddl::parse_clause_stream(doc).ok()?;
    let mut seen = BTreeSet::new();
    let mut duplicates = BTreeSet::new();
    let mut lines = Vec::new();
    for clause in stream.clauses {
        let text = doc.source()[clause.span.start_byte..clause.span.end_byte]
            .trim()
            .to_owned();
        let key = signature(&text, lang);
        let thing = by_text
            .get(&key)
            .filter(|v| v.len() == 1)
            .and_then(|v| v.first())
            .copied()
            .unwrap_or(0);
        if !seen.insert(key) {
            duplicates.insert(thing);
        }
        lines.push(ThingSentence { thing, text });
    }
    let defs = input
        .config
        .as_ref()
        .map_or(&[][..], |c| c.definitions.as_slice());
    let units = paper_units(input, doc);
    // If one member disappeared, measuring the remainder would change
    // the target for the whole thing. Ignore incomplete or duplicated groups.
    if let Some(saved) = composition["things"].as_array() {
        let mut expected = BTreeMap::new();
        for id in saved.iter().filter_map(Value::as_u64) {
            *expected.entry(id).or_insert(0usize) += 1;
        }
        for (thing, count) in expected {
            if lines.iter().filter(|l| l.thing == thing).count() != count {
                duplicates.insert(thing);
            }
        }
    }
    for line in &mut lines {
        if duplicates.contains(&line.thing) {
            line.thing = 0;
        }
    }
    let mut model = ThingDocument::new_with_definitions(&lines, lang, units, defs);
    laws::refit(&mut model, &answer);
    let fitted = model.sentences();
    let mut out = BTreeMap::new();
    for (i, p) in set.phrases.iter().enumerate() {
        let j = p.sentence_number - 1;
        let Some((law, thing)) = model.writers.get(&j) else {
            continue;
        };
        if p.kind == "angle"
            || !edited(i)
            || *thing == 0
            || p.quotes.is_none()
            || p.numbers.is_empty()
        {
            continue;
        }
        let Some(new) = laws::locked_document(&fitted[j].text, lang, defs) else {
            continue;
        };
        let ps = inku_ddl::placement_record::written(&new);
        let Some(changed) = ps.iter().find(|q| q.kind == p.kind) else {
            continue;
        };
        if changed.numbers == p.numbers
            || signature(&fitted[j].text, lang) != signature(&lines[j].text, lang)
        {
            continue;
        }
        let mut check = lines.clone();
        check[j] = fitted[j].clone();
        let mut verify = ThingDocument::new_with_definitions(&check, lang, units, defs);
        let measurements = laws::measure(&mut verify, &answer, false);
        if !measurements
            .iter()
            .any(|m| m.thing == *thing && m.law == *law && m.state == laws::MeasureState::Ok)
        {
            continue;
        }
        laws::refit(&mut verify, &answer);
        if verify.sentences()[j] != check[j] {
            continue;
        }
        out.insert(
            i,
            Target {
                law: law.clone(),
                thing: *thing,
                numbers: changed.numbers.clone(),
            },
        );
    }
    Some(out)
}

fn refit(input: &Input, doc: &NormalizedDdlDocument, mut set: PlacementRecord) -> Option<Value> {
    let goals = targets(input, doc, &set)?;
    if input.index.is_some_and(|i| i >= set.phrases.len()) {
        return None;
    }
    let mut source = doc.source().to_owned();
    for (i, target) in goals.into_iter().rev() {
        if input.index.is_some_and(|n| n != i) {
            continue;
        }
        let p = &set.phrases[i];
        let moved = p.moved(doc, &target.numbers)?;
        source.replace_range(
            p.span.start_byte..p.span.end_byte,
            &moved[p.span.start_byte..moved.len() - (doc.source().len() - p.span.end_byte)],
        );
        let mut entry = json!({"by":"law","law":target.law,"thing":target.thing,"kind":p.kind,"words":p.words,"numbers":target.numbers,"sentence":p.sentence});
        entry["goal"] = json!(target.numbers);
        let rows = set.record["placements"].as_array_mut()?;
        if let Some(j) = set.matches[i].index {
            if let Some(layer) = rows[j].get("layer") {
                entry["layer"] = layer.clone();
            }
            rows[j] = entry;
        } else {
            rows.push(entry);
        }
    }
    Some(
        json!({"schema":"inku.placement-rewrite.v1","source":source,"placement_record":set.record}),
    )
}

fn states(input: Input) -> Option<Value> {
    let doc = input.document()?;
    let set = input.resolve(&doc);
    let goals = targets(&input, &doc, &set).unwrap_or_default();
    let current = if set.record["placements"]
        .as_array()?
        .iter()
        .any(|r| r["refs"].as_array().is_some_and(|a| !a.is_empty()))
    {
        references(&doc, &set.phrases).into_values().collect()
    } else {
        std::collections::HashSet::new()
    };
    let spans = |s| span(doc.source(), s);
    let units = paper_units(&input, &doc);
    let mut pending = 0;
    let stream = inku_ddl::parse_clause_stream(&doc).ok();
    if let (Some(config), Some(stream)) = (&input.config, stream.as_ref()) {
        let mut remaining = input.migration_placement.clone();
        for (i, (p, m)) in set.phrases.iter().zip(&set.matches).enumerate() {
            if crate::machine::placer::target(p, m.state, i, None, &mut remaining).is_none() {
                continue;
            }
            if let Some(line) = stream.clauses.get(p.sentence_number - 1)
                && !crate::machine::placer::allowed_placement_kinds(
                    &doc.source()[line.span.start_byte..line.span.end_byte],
                    p.span.start_byte - line.span.start_byte,
                    config,
                    &mut Default::default(),
                )
                .is_empty()
            {
                pending += 1;
            }
        }
    }
    let ranges = ranges::editor_ranges(&doc, &set);
    let placements = set
        .phrases
        .iter()
        .zip(&set.matches)
        .enumerate()
        .map(|(i, (p, m))| {
            let pivot=stream.as_ref().and_then(|s| Pivot::read(&input,&doc,s,p,units));
            let draw=|kind:&str,values:&[String]|if kind=="angle"{pivot.as_ref()?.mark(values)}else{mark(kind,values)};
            let overlay=draw(p.kind,&p.numbers);
            let record=m.index.map(|j|&set.record["placements"][j]);
            let previous=record.filter(|_|m.state=="numbers_changed").and_then(|r|draw(r["kind"].as_str()?,&serde_json::from_value::<Vec<String>>(r["numbers"].clone()).ok()?));
            let mut badges=flags(&current,m.state,record);
            if goals.contains_key(&i){badges.retain(|f|*f!="law_fitted");badges.push("off_law");}
            json!({
                "fold_from":p.quotes.map(|(_,q)|doc.source()[..p.words_span.end_byte+q.len_utf8()].encode_utf16().count()).or_else(||ranges.fold_from(i)),"quoted":p.quotes.is_some(),"label":p.words.chars().take(20).collect::<String>(),"previous":previous,
                "index": i, "span": spans(p.span), "words_span": spans(p.words_span),
                "number_spans": p.number_spans.iter().copied().map(spans).collect::<Vec<_>>(),
                "kind": p.kind, "words": p.words, "numbers": p.numbers,
                "sentence_number": p.sentence_number, "state": m.state, "flags": badges,
                "recorded": m.index.map(|j| &set.record["placements"][j]),
                "overlay": overlay
            })
        })
        .collect::<Vec<_>>();
    Some(
        json!({"schema":"inku.placement-states.v1","placements":placements,"pending":pending,"ranges":ranges.rows}),
    )
}

fn rewrite(input: Input) -> Option<Value> {
    let doc = input.document()?;
    let set = input.resolve(&doc);
    if input.operation.as_deref() == Some("refit") {
        return refit(&input, &doc, set);
    }
    let index = input.index?;
    let schema = "inku.placement-rewrite.v1";
    match input.operation.as_deref()? {
        "bind" => Some(json!({"schema":schema,"placement_record":set.bind(index)?})),
        "move" => {
            let p = set.phrases.get(index)?;
            let opened = if let Some(source) = input.opened_source.as_deref() {
                let old_doc = input.document_for(source)?;
                let old_set = input.resolve(&old_doc);
                let old = old_set.phrases.get(index)?;
                if p.kind != "range"
                    || old.kind != p.kind
                    || old.quotes != p.quotes
                    || old_doc.language() != doc.language()
                    || old_doc.source()[..old.span.start_byte] != doc.source()[..p.span.start_byte]
                    || old_doc.source()[old.span.end_byte..] != doc.source()[p.span.end_byte..]
                {
                    return None;
                }
                Some(old_set)
            } else {
                None
            };
            let pivot = if p.kind == "angle" && input.drag.is_some() {
                Some(Pivot::read(
                    &input,
                    &doc,
                    &inku_ddl::parse_clause_stream(&doc).ok()?,
                    p,
                    paper_units(&input, &doc),
                )?)
            } else {
                None
            };
            let numbers = match input.drag {
                Some(d) => match &pivot {
                    Some(center) => center.turn(&p.numbers, d)?,
                    None => translate(p, d)?,
                },
                None if input.opened_source.is_some()
                    && input.numbers.is_none()
                    && p.kind == "range" =>
                {
                    p.numbers.clone()
                }
                None => input.numbers?,
            };
            let mut source = p.moved(&doc, &numbers)?;
            if p.kind == "range" && p.quotes.is_none() && !p.words.is_empty() {
                ranges::follow(&doc, p, &mut source, input.opened_source.as_deref())?;
            }
            let mut out = json!({"schema":schema,"source":source});
            if let Some(center) = pivot {
                out["overlay"] = center.mark(&numbers)?;
            }
            if p.kind != "angle"
                && set.matches[index].index.is_none()
                && set.matches[index].state == "unrecorded"
            {
                let mut preview = opened.unwrap_or(set).bind(index)?;
                preview["placements"].as_array_mut()?.last_mut()?["by"] = json!("drag_origin");
                out["placement_record"] = preview;
            }
            Some(out)
        }
        _ => None,
    }
}

fn call(bytes: &[u8], op: fn(Input) -> Option<Value>) -> Vec<u8> {
    serde_json::from_slice(bytes)
        .ok()
        .filter(Input::within_limit)
        .and_then(op)
        .unwrap_or_else(|| json!({"error":"invalid_request"}))
        .to_string()
        .into_bytes()
}
pub fn placement_states_json(input: &[u8]) -> Vec<u8> {
    call(input, states)
}
pub fn placement_rewrite_json(input: &[u8]) -> Vec<u8> {
    call(input, rewrite)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(input: Value, rewrite: bool) -> Value {
        let op = if rewrite {
            placement_rewrite_json
        } else {
            placement_states_json
        };
        serde_json::from_slice(&op(&input.to_string().into_bytes())).unwrap()
    }
    #[test]
    fn named_ranges_follow_numbers_but_quoted_words_never_change() {
        for (source, old, new, chosen) in [
            (
                "右下（横2/3〜1、縦2/3〜1）に、赤い円を1個置く。",
                "右下",
                "左上",
                "指定の範囲",
            ),
            (
                "place one red circle at the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1).",
                "bottom right",
                "top left",
                "the chosen place",
            ),
        ] {
            let view = run(json!({"source":source}), false);
            assert_eq!(view["ranges"][0]["matches_name"], true, "{view}");
            let typed = source
                .replace("2/3〜1", "0〜1/3")
                .replace("2/3 to 1", "0 to 1/3");
            let edit = |s: &str| {
                run(
                    json!({"source":s,"opened_source":source,"index":0,"operation":"move"}),
                    true,
                )
            };
            for name in [old, "River"] {
                let result = edit(&typed.replace(old, name));
                assert_eq!(
                    result["source"],
                    typed.replace(old, if name == old { new } else { name })
                );
                let reread = run(result, false);
                assert_eq!(reread["placements"][0]["state"], "numbers_changed");
                assert_eq!(
                    reread["placements"][0]["previous"],
                    view["placements"][0]["overlay"]
                );
                assert_eq!(reread["pending"], 0);
            }
            assert_eq!(edit(&source.replace(old, new))["source"], source);
            let outside = source.replace("2/3", "0.6").replace(old, "River");
            assert_eq!(edit(&outside)["source"], outside);
            assert_eq!(
                edit(&format!("{source}\nextra"))["error"],
                "invalid_request"
            );
            assert!(view["placements"][0]["fold_from"].is_number());
            let moved = run(
                json!({"source":source,"index":0,"operation":"move","numbers":["0","1/3","0","1/3"]}),
                true,
            );
            assert!(moved["source"].as_str().unwrap().contains(new), "{moved}");
            let exact = run(
                json!({"source":source,"index":0,"operation":"move","drag":[200,200,0,0,300,300]}),
                true,
            );
            assert_eq!(exact["source"], moved["source"]);
            let drag = run(
                json!({"source":source,"index":0,"operation":"move","drag":[50,50,40,40,100,100]}),
                true,
            );
            assert!(drag["source"].as_str().unwrap().contains(chosen), "{drag}");
            let custom = source.replace(old, "A");
            let view = run(json!({"source":custom}), false);
            assert_eq!(view["ranges"][0]["matches_name"], false);
            assert!(view["placements"][0]["fold_from"].is_null());
            let restored = run(
                json!({"source":moved["source"],"opened_source":custom,"index":0,"operation":"move","numbers":["0","0.4","0","0.4"]}),
                true,
            );
            assert!(
                restored["source"].as_str().unwrap().contains("A"),
                "{restored}"
            );
        }
        let quoted = "「右下」（横2/3〜1、縦2/3〜1）に、赤い円を1個置く。";
        let result = run(
            json!({"source":quoted,"index":0,"operation":"move","numbers":["0","1/3","0","1/3"]}),
            true,
        );
        assert!(result["source"].as_str().unwrap().starts_with("「右下」"));
    }

    #[test]
    fn legacy_prefix_and_display_name_have_separate_spans() {
        for (source, marker, name, fallback) in [
            (
                "［構図］右下（横2/3〜1、縦2/3〜1）に、赤い円を1個置く。",
                "［構図］",
                "右下",
                "指定の範囲",
            ),
            (
                "place one red circle at [composition] the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1).",
                "[composition] ",
                "bottom right",
                "chosen place",
            ),
            (
                "place one red circle at the [composition] bottom right (horizontal 2/3 to 1, vertical 2/3 to 1).",
                "[composition] ",
                "bottom right",
                "chosen place",
            ),
        ] {
            let view = run(json!({"source":source}), false);
            let row = &view["ranges"][0];
            assert_eq!(row["matches_name"], true);
            assert_eq!(
                view["placements"][0]["fold_from"],
                row["name_span"]["utf16_end"]
            );
            let target = source
                .replace("2/3〜1", "0〜1/3")
                .replace("2/3 to 1", "0 to 1/3");
            let expected = target
                .replace("右下", "左上")
                .replace("bottom right", "top left");
            for edit in [
                json!({"source":source,"operation":"move","index":0,"drag":[200,200,0,0,300,300]}),
                json!({"source":target,"opened_source":source,"operation":"move","index":0}),
            ] {
                assert_eq!(run(edit, true)["source"], expected);
            }
            let outside = source.replace("2/3", "0.6");
            let moved = run(
                json!({"source":outside,"opened_source":source,"operation":"move","index":0}),
                true,
            );
            assert_eq!(moved["source"], outside.replace(name, fallback));
            for (key, expected) in [("marker_span", marker), ("name_span", name)] {
                let s = &row[key];
                let utf16 = source.encode_utf16().collect::<Vec<_>>();
                assert_eq!(
                    &source[s["start"].as_u64().unwrap() as usize
                        ..s["end"].as_u64().unwrap() as usize],
                    expected
                );
                assert_eq!(
                    String::from_utf16(
                        &utf16[s["utf16_start"].as_u64().unwrap() as usize
                            ..s["utf16_end"].as_u64().unwrap() as usize]
                    )
                    .unwrap(),
                    expected
                );
            }
        }
    }

    #[test]
    fn legacy_marker_does_not_fold_a_mismatched_name() {
        let source = "place one red circle at the [composition] bottom right (horizontal 0 to 1/3, vertical 0 to 1/3).";
        let view = run(json!({"source":source}), false);
        assert_eq!(view["ranges"][0]["matches_name"], false);
        assert_eq!(view["placements"][0].get("fold_from"), Some(&Value::Null));
        assert!(view["ranges"][0]["marker_span"].is_object());
    }

    #[test]
    fn incomplete_and_bare_ranges_do_not_create_placer_indices() {
        let input = json!({"source":"右下（横〜1、縦2/3〜1）に、赤い円を1個置く。\n画面の横0〜1、縦0〜1の範囲に、青い円を1個置く。"});
        let view = run(input, false);
        assert_eq!(view["ranges"][0]["valid"], false);
        assert_eq!(view["ranges"][1]["valid"], true, "{view}");
        assert_eq!(view["placements"], json!([]));
    }

    #[test]
    fn numeric_rotation_keeps_the_position_and_turn_handle_distinct() {
        let source = "「右」（横0.5、縦0.5）に、一辺0.1の回転22.5度の赤い四角を1個置く。";
        let result = run(json!({"source":source}), false);
        assert_eq!(result["placements"].as_array().unwrap().len(), 2);
        assert_eq!(result["placements"][0]["kind"], "point");
        assert_eq!(result["placements"][1]["kind"], "angle");
        assert_eq!(result["pending"], 0);
    }

    #[test]
    fn three_card_copies_keep_independent_matches_and_goals() {
        let source = ["0.2", "0.5", "0.8"]
            .map(|x| format!("「川辺」（横{x}、縦0.5）に、赤い円を1個置く。"))
            .join("\n");
        let view = run(json!({"source":source}), false);
        let rows=view["placements"].as_array().unwrap().iter().map(|p|json!({"words":"川辺","kind":"point","numbers":p["numbers"],"goal":p["numbers"],"by":"law","law":"C4","thing":1,"sentence":"￼に、赤い円を1個置く。"})).collect::<Vec<_>>();
        let record = json!({"schema":inku_ddl::placement_record::SCHEMA,"placements":rows});
        let edit = source.replace("川辺」（横0.5", "岸」（横0.5");
        let view = run(json!({"source":edit,"placement_record":record}), false);
        assert_eq!(view["placements"][1]["state"], "words_changed");
        for i in [0, 2] {
            assert_eq!(view["placements"][i]["flags"], json!(["law_fitted"]));
        }
        let changed = source.replace("横0.5", "横0.6");
        let result = run(
            json!({"source":changed,"placement_record":record,"operation":"refit","index":1}),
            true,
        );
        assert_eq!(result["source"], source);
    }
    #[test]
    fn five_states_and_empty_flags() {
        let source = "「月」（横0、縦1）に、赤い円を1個置く。";
        let bound = run(json!({"operation":"bind","source":source,"index":0}), true);
        for (phrase, state) in [
            ("「月」（横0、縦1）", "placed"),
            ("「日」（横0、縦1）", "words_changed"),
            ("「月」（横0、縦0）", "numbers_changed"),
            ("「月」（）", "unplaced"),
        ] {
            let result = run(
                json!({
                    "source":format!("{phrase}に、赤い円を1個置く。"),
                    "placement_record":bound["placement_record"]
                }),
                false,
            );
            assert_eq!(result["placements"][0]["state"], state);
            assert_eq!(result["placements"][0]["flags"], json!([]));
        }
        assert_eq!(
            run(json!({"source":source}), false)["placements"][0]["state"],
            "unrecorded"
        );
    }

    #[test]
    fn offsets_and_moves_are_on_the_original_source() {
        for (source, word, shape, values, new) in [
            (
                "「題」\r\n「🌒月」（横１／２、縦0.2）に、円。",
                "🌒月",
                "cross",
                vec!["1/2", "3/4"],
                "「題」\r\n「🌒月」（横１／２、縦0.75）に、円。",
            ),
            (
                "place one circle in \"月\" (horizontal 0 to 1, vertical 0 to 1).",
                "月",
                "frame",
                vec!["0", "1/3", "0", "1"],
                "place one circle in \"月\" (horizontal 0 to 1/3, vertical 0 to 1).",
            ),
            (
                "on “line” (from horizontal 0, vertical 0 to horizontal 1, vertical 1)",
                "line",
                "line",
                vec!["0", "0", "1", "0.2"],
                "on “line” (from horizontal 0, vertical 0 to horizontal 1, vertical 0.2)",
            ),
        ] {
            let mut input = json!({"source":source,"index":0,"operation":"bind"});
            let answer = run(input.clone(), false);
            let row = &answer["placements"][0];
            assert_eq!(row["state"], "unrecorded", "{source} {answer}");
            assert_eq!(row["flags"], json!([]));
            assert_eq!(row["overlay"]["shape"], shape);
            let start = source.find(word).unwrap();
            assert_eq!(row["words_span"]["start"], start);
            assert_eq!(
                row["words_span"]["utf16_end"],
                source[..start + word.len()].encode_utf16().count()
            );
            input["placement_record"] = run(input.clone(), true)["placement_record"].clone();
            assert_eq!(
                run(input.clone(), false)["placements"][0]["state"],
                "placed"
            );
            input["operation"] = json!("move");
            input["numbers"] = json!(values);
            assert_eq!(run(input.clone(), true)["source"], new);
            input["source"] = json!(new);
            assert_eq!(
                run(input.clone(), false)["placements"][0]["state"],
                "numbers_changed"
            );
            input["numbers"] = json!(["1/3", "0"]);
            if shape == "cross" {
                assert_eq!(
                    run(input.clone(), true)["source"],
                    "「題」\r\n「🌒月」（横1/3、縦0）に、円。"
                );
                input["numbers"] = json!(["1/0", "0"]);
            }
            assert_eq!(run(input, true)["error"], "invalid_request");
        }
    }

    #[test]
    fn refit_tracks_unique_sentences_and_is_stable() {
        let line = "「月」（横0.8、縦0.8）に、直径0.1の赤い円を1個置く。";
        let answer = json!({"thesis":"x","form":"one_corner","things":[{"thing":1,"what":"円","role":"focal","kind":"cluster","quote":"円"}],"main_law":"B1","laws":{"B1":{"targets":[{"thing":1,"at":"point_ul"}]}},"reason":"r"});
        let mut req = json!({"operation":"refit","source":line,"description_ddl":{"composition":{"answer":answer,"known":[{"thing":1,"text":line.replace("0.8","0.4")}]}}});
        req["placement_record"] = run(
            json!({"source":line.replace("0.8","0.4"),"operation":"bind","index":0}),
            true,
        )["placement_record"]
            .clone();
        for src in [
            format!("「夜」\n青い円を1個置く。\n{line}"),
            line.to_owned(),
        ] {
            req["source"] = json!(src);
            let state = run(req.clone(), false);
            assert_eq!(
                state["placements"][0]["flags"],
                json!(["off_law"]),
                "{state}"
            );
            let result = run(req.clone(), true);
            assert_eq!(result["source"], src.replace("0.8", "0.381966"));
            assert_eq!(result["placement_record"]["placements"][0]["by"], "law");
            req["placement_record"] = result["placement_record"].clone();
            req["source"] = result["source"].clone();
            assert_eq!(run(req.clone(), true), result);
            assert_eq!(
                run(req.clone(), false)["placements"][0]["flags"],
                json!(["law_fitted"])
            );
        }
        req["source"] = json!(format!("{line}\n{line}"));
        assert!(!run(req.clone(), false).to_string().contains("off_law"));
        req["source"] = json!(line);
        req["description_ddl"] = Value::Null;
        assert!(!run(req, false).to_string().contains("off_law"));
    }

    /// The editor's fitting follows the same rule: a mark that would come
    /// apart from another thing's is not offered a fit.
    #[test]
    fn refit_leaves_marks_that_meet() {
        let moon = "「月」（横0.8、縦0.8）に、直径0.1の赤い円を1個置く。";
        let answer = json!({"thesis":"x","form":"one_corner","things":[{"thing":1,"what":"円","role":"focal","kind":"cluster","quote":"円"},{"thing":2,"what":"星","role":"accent","kind":"cluster","quote":"星"}],"main_law":"B1","laws":{"B1":{"targets":[{"thing":1,"at":"point_ul"}]}},"reason":"r"});
        for (star, offered) in [("0.87", false), ("0.2", true)] {
            let source =
                format!("{moon}\n「星」（横{star}、縦0.8）に、直径0.04の青い円を1個置く。");
            let mut req = json!({"operation":"refit","source":source,"description_ddl":{"composition":{"answer":answer,"known":[
                {"thing":1,"text":moon.replace("0.8","0.4")},
                {"thing":2,"text":source.lines().nth(1).unwrap()}]}}});
            req["placement_record"] = run(
                json!({"source":source.replacen("0.8","0.4",2),"operation":"bind","index":0}),
                true,
            )["placement_record"]
                .clone();
            let state = run(req.clone(), false);
            assert_eq!(state.to_string().contains("off_law"), offered, "{state}");
        }
    }
    #[test]
    fn far_move_only_offers_refitting_after_an_author_action() {
        let line = "「月」（横0.8、縦0.8）に、直径0.1の赤い円を1個置く。";
        let answer = json!({"thesis":"x","form":"one_corner","things":[{"thing":1,"what":"円","role":"focal","kind":"cluster","quote":"円"}],"main_law":"B1","laws":{"B1":{"targets":[{"thing":1,"at":"point_ul"}]}},"reason":"r"});
        let mut model = ThingDocument::new(
            &[ThingSentence {
                thing: 1,
                text: line.into(),
            }],
            inku_ddl::ResolvedInstructionLanguage::Ja,
            [1., 1.],
        );
        let measures = laws::measure(
            &mut model,
            &serde_json::from_value(answer.clone()).unwrap(),
            true,
        );
        assert!(measures.iter().any(|m| m.state == laws::MeasureState::Far
            && m.deviation.is_some_and(|d| d > laws::FAR_MOVE)));
        assert_eq!(model.sentences()[0].text, line);
        let mut req = json!({"source":line,"description_ddl":{"composition":{"answer":answer,"known":[{"thing":1,"text":line}]}}});
        req["placement_record"] =
            run(json!({"source":line,"operation":"bind","index":0}), true)["placement_record"]
                .clone();
        req["placement_record"]["placements"][0]["by"] = json!("placer");
        for (stage, source, off) in [
            ("write", line.to_owned(), false),
            ("review", line.to_owned(), false),
            ("write", line.replace("月", "星"), true),
            ("write", line.replace("0.8", "0.7"), true),
            ("place", line.to_owned(), true),
        ] {
            req["placement_record"]["placements"][0]["stage"] = json!(stage);
            req["source"] = json!(source);
            assert_eq!(
                run(req.clone(), false)["placements"][0]["flags"] == json!(["off_law"]),
                off,
                "{stage} {source}"
            );
        }
    }
    #[test]
    fn turn_handle_tracks_only_the_angle_without_creating_a_record() {
        let src = "「中央」（横1/2、縦0.5）に、一辺0.1の回転0度の赤い四角を1個置く。";
        let view = run(json!({"source":src}), false);
        let rows = &view["placements"];
        assert_eq!(rows[0]["overlay"]["shape"], "cross");
        assert_eq!(rows[1]["overlay"]["shape"], "turn");
        assert_eq!(rows[1]["overlay"]["x2"], 0.59);
        let moved = run(
            json!({"source":src,"index":1,"operation":"move","drag":[236,200,200,164,400,400]}),
            true,
        );
        assert_eq!(moved["source"], src.replace("回転0", "回転270"));
        let changed = run(moved.clone(), false);
        let p = &changed["placements"][1];
        assert!(p["previous"].is_null());
        assert!(moved.get("placement_record").is_none());
        assert_eq!(p["overlay"], moved["overlay"]);
        let wide = Pivot {
            x: 0.5,
            y: 0.5,
            units: [2., 1.],
        };
        assert_eq!(
            wide.turn(&["0".into()], [436., 200., 436., 236., 800., 400.])
                .unwrap(),
            ["45"]
        );
    }

    #[test]
    fn fractional_pixel_drag_rounds_to_whole_degrees() {
        let source = "「中央」（横0.5、縦0.5）に、一辺0.1の回転0度の赤い四角を1個置く。";
        let moved = run(
            json!({"source":source,"operation":"move","index":1,"drag":[1104.8599853515625,437,1019,522.8600158691406,954,954]}),
            true,
        );
        assert_eq!(moved["source"], source.replace("回転0", "回転90"));
        let view = run(moved.clone(), false);
        assert_eq!(view["placements"][1]["overlay"]["shape"], "turn");
        assert!(moved.get("placement_record").is_none());
    }

    #[test]
    fn only_turn_drags_round_and_wrap_degrees() {
        let source = "Place one red square side length 0.1 rotated 0 degrees at horizontal 0.5, vertical 0.5.";
        for (y, angle) in [(199.8, "0"), (199.5, "359"), (200.7, "1")] {
            let moved = run(
                json!({"source":source,"operation":"move","index":0,"drag":[236,200,236,y,400,400]}),
                true,
            );
            let expected = if angle == "1" {
                "1 degree".to_owned()
            } else {
                format!("{angle} degrees")
            };
            assert_eq!(moved["source"], source.replace("0 degrees", &expected));
        }
        let typed = run(
            json!({"source":source,"operation":"move","index":0,"numbers":["295.961267"]}),
            true,
        );
        assert_eq!(
            typed["source"],
            source.replace("0 degrees", "295.961267 degrees")
        );
    }

    #[test]
    fn no_turn_handle_without_a_single_fixed_center() {
        for source in [
            "一辺0.1の回転30度の赤い四角を1個置く。",
            "「空」（横0〜1、縦0〜1）に、一辺0.1の回転30度の赤い四角を2個散らす。",
            "「空」（横0〜1、縦0〜1）に、一辺0.1の回転30度の赤い四角を1個置く。",
            "画面の横0.5、縦0.5の位置に、一辺0.1の「右」（）の赤い四角を1個置く。",
            "画面の横0.5、縦0.5の位置に、一辺0.1の回転30度の赤い四角を2個並べる。",
        ] {
            let view = run(json!({"source":source}), false);
            assert!(
                !view["placements"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|p| p["overlay"]["shape"] == "turn")
            );
        }
    }
    #[test]
    fn degree_handle_needs_no_quoted_location() {
        let s = "Place one red square side length 0.1 rotated 1 degree at horizontal 0.5, vertical 0.5.";
        let view = run(json!({"source":s}), false);
        assert_eq!(view["placements"][0]["overlay"]["shape"], "turn");
        let moved = run(
            json!({"source":s,"index":0,"operation":"move","numbers":["30"]}),
            true,
        );
        assert_eq!(moved["source"], s.replace("1 degree", "30 degrees"));
    }
    #[test]
    fn moving_a_loop_preserves_its_closure() {
        let src = "「池」（横0.3、縦0.3から横0.7、縦0.3から横0.7、縦0.7から横0.3、縦0.3まで）に、白い点を8つ並べる。";
        let req = json!({"source":src,"operation":"move","index":0,"drag":[0,0,10,0,100,100]});
        let moved = run(req, true);
        let result = run(
            json!({"source":moved["source"],"placement_record":moved["placement_record"]}),
            false,
        );
        let row = &result["placements"][0];
        assert_eq!(row["state"], "numbers_changed");
        assert_eq!(
            row["overlay"]["points"],
            json!([[0.4, 0.3], [0.8, 0.3], [0.8, 0.7], [0.4, 0.3]])
        );
    }
    #[test]
    fn restored_preview_does_not_offer_placement_for_a_name_change() {
        for (source, word) in [
            (
                "「右下」（横2/3〜1、縦2/3〜1）に、赤い円を1個置く。",
                "右下",
            ),
            ("右下（横2/3〜1、縦2/3〜1）に、赤い円を1個置く。", "右下"),
        ] {
            let moved = run(
                json!({"source":source,"opened_source":source,"index":0,"operation":"move","drag":[200,200,0,0,300,300]}),
                true,
            );
            let record = &moved["placement_record"];
            assert_eq!(
                run(moved.clone(), false)["placements"][0]["state"],
                "numbers_changed"
            );
            for name in [word, "川辺"] {
                let mut input = json!({"source":source.replace(word,name),"placement_record":record,"config":crate::focused_flow::config()});
                input["config"]["language"] = json!("ja");
                let view = run(input.clone(), false);
                assert_eq!(view["placements"][0]["state"], "unrecorded");
                assert!(view["placements"][0]["previous"].is_null());
                assert_eq!(view["pending"], 0);
                input["operation"] = json!("move");
                input["index"] = json!(0);
                input["drag"] = json!([200, 200, 0, 0, 300, 300]);
                let next = run(input, true);
                assert!(next["source"].is_string());
                assert!(next.get("placement_record").is_none());
            }
        }
    }

    #[test]
    fn drag_in_screen_units_preserves_old_mark() {
        let mut req = json!({"source":"「月」（横1/2、縦0.2）に、円。","operation":"move","index":0,"drag":[0,0,100,25,400,250]});
        let moved = run(req.clone(), true);
        req["source"] = moved["source"].clone();
        req["placement_record"] = moved["placement_record"].clone();
        assert_eq!(
            req["placement_record"]["placements"][0]["by"],
            "drag_origin"
        );
        let input: Input = serde_json::from_value(req.clone()).unwrap();
        assert_eq!(input.resolve(&input.document().unwrap()).settle(), None);
        let out = run(req, false);
        let p = &out["placements"][0];
        assert_eq!(p["state"], "numbers_changed");
        assert_eq!(p["previous"]["x"], 0.5);
        assert_eq!(p["overlay"]["x"], 0.75);
        assert_eq!(p["overlay"]["y"], 0.3);
    }
}

#[test]
fn path_overlay_keeps_all_stroke_vertices() {
    let points: Vec<_> = (0..48)
        .flat_map(|i| [format!("0.{i:02}"), "0.5".to_owned()])
        .collect();
    assert_eq!(
        mark("path", &points).unwrap()["points"]
            .as_array()
            .unwrap()
            .len(),
        48
    );
}

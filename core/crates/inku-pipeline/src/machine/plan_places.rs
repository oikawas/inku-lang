//! Convert work-plan constraints to exact printed placements before laws and color.
use super::*;
use crate::recompose::phrases::in_region;
use inku_ddl::{
    ResolvedInstructionLanguage as Language,
    work_plan::{WorkPlanPlugin, WorkPlanSlot as Slot, print_work_plan_with_plugins},
    work_plan_phrase::PlanPhrase,
};
use serde_json::Value;

/// A plan's provenance follows the printed layer, including any color copies.
pub(crate) fn remember(
    state: &mut PipelineSnapshot,
    document: &VisibleDocument,
    plan: &WorkPlan,
    printed: Option<&PrintedPlan>,
) {
    let Ok(doc) = document.document() else { return };
    let Ok(stream) = inku_ddl::parse_clause_stream(&doc) else {
        return;
    };
    let offset = stream.clauses.len().saturating_sub(plan.layers.len());
    let phrases = inku_ddl::placement_record::written_with_numbers(&doc);
    let refs = crate::placement::references(&doc, &phrases);
    let mut entries = Vec::new();
    for p in phrases {
        let Some(k) = p.sentence_number.checked_sub(offset + 1) else {
            continue;
        };
        let Some(layer) = plan.layers.get(k) else {
            continue;
        };
        let angle = p.kind == "angle";
        let phrase = if angle {
            layer.orientation.as_ref()
        } else {
            layer.place.as_ref()
        };
        let numeric = printed
            .and_then(|pr| pr.numeric.get(k))
            .and_then(Option::as_ref);
        let law = numeric.is_some_and(|n| {
            if angle {
                n.turn.is_some()
            } else {
                n.place.is_some()
            }
        }) || phrase.is_some_and(|v| v.law);
        if p.numbers.is_empty() || (!law && phrase.is_none()) {
            continue;
        }
        let by = if law {
            "law"
        } else if phrase.is_some_and(|v| v.core_name || v.solved) {
            "composition"
        } else {
            "placer"
        };
        let mut row = json!({"words":p.words,"kind":p.kind,"numbers":p.numbers,"sentence":p.sentence,"by":by,"layer":k});
        if by == "placer" {
            row["stage"] = json!("work_plan");
        }
        if by == "law" {
            if let Some(b) = &state.laws_basis {
                row["law"] = json!(b.main_law);
                row["goal"] = json!(p.numbers);
            }
        } else if let Some(q) = phrase {
            if let Some(region) = &q.region {
                row["region"] = json!(region);
            }
            if q.core_name {
                row["words_by"] = json!("core");
            }
            if let Some(issue) = &q.issue {
                row["issue"] = json!(issue);
            }
            if q.partner.is_some() {
                row.as_object_mut().unwrap().remove("words_by");
            }
            if let Some(partner) = q.partner
                && let Some(r) = refs.get(&(offset + partner + 1))
            {
                row["refs"] = json!([r]);
            }
        }
        entries.push(row);
    }
    let previous = state.placement_record.take();
    state.placement_record = (!entries.is_empty())
        .then(|| json!({"schema":inku_ddl::placement_record::SCHEMA,"placements":entries}));
    if let Some(r) = state.placement_record.as_mut()
        && let Some(old) = previous
        && state.laws_basis.is_some()
        && let Some(basis) = old.get("typed_laws")
    {
        r["typed_laws"] = basis.clone();
    }
}

pub(super) fn repair(
    plan: &mut WorkPlan,
    response: &str,
    c: &PipelineConfig,
    plugins: &[WorkPlanPlugin],
) -> Vec<Value> {
    let Ok(raw) = serde_json::from_str::<Value>(response) else {
        return vec![];
    };
    let mut issues = Vec::new();
    let Some(rows) = raw["layers"].as_array() else {
        return issues;
    };
    let dropped = if rows.len() == plan.layers.len() {
        Vec::new()
    } else {
        inku_ddl::work_plan::normalize_work_plan_with_plugins(&raw, plugins)
            .1
            .into_iter()
            .filter(|d| d.reason == "layer_without_known_shape")
            .filter_map(|d| d.layer)
            .collect()
    };
    for ((i, input), layer) in rows
        .iter()
        .enumerate()
        .filter(|(i, _)| !dropped.contains(i))
        .zip(&mut plan.layers)
    {
        let mut reject = |field: &str, reason: &str| {
            issues.push(json!({"layer":i,"field":field,"reason":reason}))
        };
        for slot in [Slot::Position, Slot::Angle, Slot::LineUpDirection] {
            if layer.attributes.remove(&slot).is_some() || input.get(slot.field()).is_some() {
                reject(slot.field(), "legacy_field");
            }
        }
        let line = matches!(layer.shape.as_str(), "line" | "free_line");
        let category = if line {
            "line"
        } else if plugins.iter().any(|p| p.object && p.name == layer.shape) {
            "object"
        } else {
            "shape"
        };
        let permitted = &inku_ddl::work_plan::work_plan_capabilities().placement_kinds[category];
        for (key, p) in [
            ("place", &mut layer.place),
            ("orientation", &mut layer.orientation),
        ] {
            let Some(v) = p.as_mut() else {
                if input.get(key).is_some() {
                    reject(key, "malformed");
                }
                continue;
            };
            if [
                "region",
                "solved",
                "partner",
                "law",
                "core_name",
                "issue",
                "joint",
            ]
            .iter()
            .any(|k| input[key].get(*k).is_some())
            {
                reject(key, "reserved_field");
            }
            v.solved = false;
            v.region = None;
            v.partner = None;
            v.law = false;
            v.joint = None;
            v.issue = None;
            v.core_name = false;
            if v.words.trim().is_empty()
                || v.words.contains(['「', '」', '“', '”', '"', '\n', '\r'])
                || (key == "orientation" && !permitted.iter().any(|k| k == "angle"))
            {
                *p = None;
                reject(key, "invalid_words_or_orientation");
                continue;
            }
            if key == "orientation" && v.kind != "angle"
                || key == "place" && !matches!(v.kind.as_str(), "point" | "range" | "segment")
            {
                v.kind = if key == "orientation" {
                    "angle"
                } else {
                    "range"
                }
                .into();
                v.numbers.clear();
                reject(key, "invalid_kind");
            }
            if !v.valid(c.language) {
                v.numbers.clear();
                reject(key, "invalid_numbers");
            }
        }
        if layer.place.is_none() && layer.orientation.is_none() {
            continue;
        }
        let source = print_work_plan_with_plugins(
            &WorkPlan {
                layers: vec![layer.clone()],
                ..Default::default()
            },
            c.language,
            plugins,
        );
        if let Some(doc) = crate::recompose::document(&source, c.language, &c.definitions) {
            for phrase in inku_ddl::placement_record::written(&doc) {
                let mut allowed = super::placer::allowed_placement_kinds(
                    &source,
                    phrase.span.start_byte,
                    c,
                    &mut Default::default(),
                );
                allowed.retain(|&kind| {
                    permitted.iter().any(|k| k == kind)
                        && (kind != "segment" || line || layer.action == "line_up")
                });
                let p = if phrase.kind == "angle" {
                    &mut layer.orientation
                } else {
                    &mut layer.place
                };
                if let Some(v) = p
                    && !allowed.contains(&v.kind.as_str())
                {
                    reject(
                        if phrase.kind == "angle" {
                            "orientation"
                        } else {
                            "place"
                        },
                        "unsupported_kind",
                    );
                    v.numbers.clear();
                    if let Some(&kind) = allowed.iter().find(|&&k| k != "path") {
                        v.kind = kind.to_owned()
                    } else {
                        *p = None
                    }
                }
            }
        }
    }
    issues
}

pub(super) fn pin(
    state: &PipelineSnapshot,
    candidate: &VisibleDocument,
    plan: &WorkPlan,
    reading: &mut CheckedReading,
) {
    let Some(compiled) = state.compile_for_run(candidate) else {
        return;
    };
    let Some(semantic) = compiled.compilation().semantic_document.as_ref() else {
        return;
    };
    for (i, (layer, instruction)) in plan
        .layers
        .iter()
        .zip(semantic.ast.instructions.iter().skip(plan.plugins.len()))
        .enumerate()
    {
        if layer.place.as_ref().is_some_and(|p| !p.numbers.is_empty())
            && let Some(b) = crate::recompose::pinned_box(instruction, layer)
        {
            reading.pinned.insert(i, vec![b]);
        }
    }
    reading
        .joints
        .retain(|j| !reading.pinned.contains_key(&j.a));
}

pub(super) fn selection(plan: &WorkPlan, reading: &CheckedReading) -> Result<String, &'static str> {
    let mut normalized = plan.clone();
    for l in &mut normalized.layers {
        for p in [&mut l.place, &mut l.orientation] {
            if let Some(v) = p {
                if v.numbers.is_empty() {
                    *p = None;
                    continue;
                }
                v.words.clear();
                for n in &mut v.numbers {
                    let f =
                        inku_ddl::placement_record::recorded_number(&v.kind, n).ok_or("number")?;
                    *n = format!("{}/{}", f.numerator(), f.denominator());
                }
            }
        }
    }
    value_digest("inku.work-plan-selection.v2", &(normalized, reading)).map_err(|_| "selection")
}

/// Only an outstanding v4 request can supply locations in the reading.
pub(super) fn restore_v4_places(reading: &mut composition::RawReading, response: &str) {
    let Ok(raw) = serde_json::from_str::<Value>(response) else {
        return;
    };
    for entry in raw["stated_places"].as_array().into_iter().flatten() {
        let Some(layer) = entry.get("layer") else {
            continue;
        };
        let key = layer
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| layer.to_string());
        let place = composition::RawStatedPlace {
            words: entry["words"].as_str().map(str::to_owned),
            place: entry["place"]
                .as_str()
                .filter(|p| composition::PLACES.contains(p))
                .map(str::to_owned),
        };
        if let Some((_, old)) = reading.stated_places.iter_mut().find(|(k, _)| *k == key) {
            *old = place
        } else {
            reading.stated_places.push((key, place))
        }
    }
}

pub(super) fn joint_words(
    plan: &mut WorkPlan,
    checked: &CheckedReading,
    raw: &[Value],
    text: &str,
) {
    let count = plan.layers.len();
    for joint in &checked.joints {
        let mut words = raw
            .iter()
            .filter(|row| composition::read_joint(row, count).as_ref() == Some(joint))
            .filter_map(|row| row["words"].as_str())
            .filter(|w| !w.trim().is_empty() && text.matches(*w).count() == 1);
        if let Some(w) = words.next()
            && words.next().is_none()
        {
            let phrase = PlanPhrase {
                words: w.to_owned(),
                kind: "range".into(),
                ..Default::default()
            };
            if phrase.valid(Language::Ja) {
                plan.layers[joint.a].place.get_or_insert(phrase);
            }
        }
    }
}

/// Color copies precede their original. A joint points at the surviving top
/// layer, while each copy keeps its own wording and numeric position.
pub(crate) fn remap_partners(print: &mut colors::ColorsPrint) -> Option<()> {
    let plan = &mut print.printed;
    for (i, layer) in plan.plan.layers.iter_mut().enumerate() {
        let Some(p) = &mut layer.place else { continue };
        if let Some(old) = p.partner {
            let mut top = print
                .from
                .iter()
                .enumerate()
                .filter(|(k, source)| **source == old && !print.under.contains(k));
            p.partner = Some(top.next()?.0);
            if top.next().is_some() {
                return None;
            }
        }
        if let Some(n) = plan.numeric.get_mut(i)?.as_mut()
            && let Some(place) = n.place.take()
        {
            joints::write_position(p, place);
        }
    }
    Some(())
}

mod joints;
pub(super) use joints::{attach, rejoin};
pub(super) fn place(plan: &mut WorkPlan, jointed: &composition::Jointed, lang: Language) {
    for (layer, &i) in plan.layers.iter_mut().zip(&jointed.order) {
        let index = jointed.regions[i];
        // The reading never overrides a pair of endpoints supplied by the plan.
        if layer.place.as_ref().is_some_and(|p| !p.numbers.is_empty()) {
            if layer.shape == "free_line" {
                layer.attributes.remove(&Slot::Angle);
            }
            continue;
        }
        let Some(range) = composition::written_range(index) else {
            continue;
        };
        let angle = if layer.shape == "free_line" {
            layer.attributes.remove(&Slot::Angle)
        } else {
            None
        };
        let p = layer.place.get_or_insert_with(|| PlanPhrase {
            kind: if angle.is_some() { "segment" } else { "range" }.into(),
            words: if lang == Language::Ja {
                range.words_ja
            } else {
                range.words_en
            },
            numbers: vec![],
            core_name: true,
            ..Default::default()
        });
        if let Some(n) = in_region(&p.kind, index, &[], layer.action == "line_up") {
            p.numbers = n;
            p.solved = true;
            p.region = Some(crate::composition::region_key(index).to_owned());
        }
        if let Some(angle) = angle
            && let Some(r) = in_region("range", index, &[], false)
        {
            let [l, h, t, b]: [String; 4] = r.try_into().unwrap();
            p.kind = "segment".into();
            match angle.as_str() {
                "rising" => p.numbers = vec![l, b, h, t],
                "falling" => p.numbers = vec![l, t, h, b],
                _ => {
                    p.numbers = in_region("segment", index, &[], layer.action == "line_up")
                        .unwrap_or_default();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn m7_free_line_ends_follow_the_reading_unless_already_written() {
        let jointed = composition::Jointed {
            order: vec![0],
            regions: vec![composition::region_index("hband-0").unwrap()],
            joints: vec![None],
        };
        for (direction, want) in [
            ("rising", ["0", "1/3", "1", "0"]),
            ("falling", ["0", "0", "1", "1/3"]),
            ("horizontal", ["0", "0.166667", "1", "0.166667"]),
        ] {
            let (mut plan, _) = inku_ddl::work_plan::normalize_work_plan(
                &json!({"layers":[{"shape":"free_line","action":"draw","count":1}]}),
            );
            plan.layers[0]
                .attributes
                .insert(Slot::Angle, direction.into());
            place(&mut plan, &jointed, Language::En);
            let phrase = plan.layers[0].place.as_ref().unwrap();
            assert_eq!(phrase.kind, "segment");
            assert_eq!(phrase.numbers, want);
            let explicit = ["0.1", "0.2", "0.3", "0.4"];
            plan.layers[0].place.as_mut().unwrap().numbers = explicit.map(String::from).to_vec();
            plan.layers[0]
                .attributes
                .insert(Slot::Angle, direction.into());
            place(&mut plan, &jointed, Language::En);
            assert_eq!(plan.layers[0].place.as_ref().unwrap().numbers, explicit);
        }
    }
}

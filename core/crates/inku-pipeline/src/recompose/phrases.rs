use super::*;
use inku_ddl::{
    numeric_range::number_text,
    placement_record::{PlacementRecord, WrittenPlacement, recorded_number},
};
use serde_json::Value;

pub(crate) fn in_region(
    kind: &str,
    index: usize,
    old: &[String],
    row: bool,
) -> Option<Vec<String>> {
    let r = written_range(index)?;
    let [l, t, h, b] = r.bounds.map(|(n, d)| f64::from(n) / f64::from(d));
    let (x, y) = ((l + h) / 2., (t + b) / 2.);
    let edge = |i: usize| {
        let (n, d) = r.bounds[i];
        if d == 3 {
            format!("{n}/{d}")
        } else {
            number_text(f64::from(n) / f64::from(d))
        }
    };
    match kind {
        "point" => Some(vec![number_text(x), number_text(y)]),
        "range" => Some(vec![edge(0), edge(2), edge(1), edge(3)]),
        "segment" => {
            let mut delta = [1., 0.];
            if !old.is_empty() {
                let v = old
                    .iter()
                    .map(|n| recorded_number(kind, n).map(fraction))
                    .collect::<Option<Vec<_>>>()?;
                let [a, c, u, w] = v.as_slice() else {
                    return None;
                };
                delta = [u - a, w - c];
            }
            let [dx, dy] = delta;
            if dx == 0. && dy == 0. {
                return None;
            }
            let (left, top, right, bottom) = if row { (0., 0., 1., 1.) } else { (l, t, h, b) };
            let distance = |a: f64, c: f64| {
                let tx = if a == 0. {
                    f64::INFINITY
                } else if a > 0. {
                    (right - x) / a
                } else {
                    (left - x) / a
                };
                let ty = if c == 0. {
                    f64::INFINITY
                } else if c > 0. {
                    (bottom - y) / c
                } else {
                    (top - y) / c
                };
                tx.min(ty)
            };
            let (a, c) = (distance(-dx, -dy), distance(dx, dy));
            Some(
                [x - a * dx, y - a * dy, x + c * dx, y + c * dy]
                    .map(|v| number_text(v.clamp(0., 1.)))
                    .to_vec(),
            )
        }
        _ => None,
    }
}

fn current(p: &WrittenPlacement, entry: &Value) -> Option<usize> {
    if let Some(key) = entry["region"].as_str()
        && let Some(i) = composition::region_index(key)
    {
        return Some(i);
    }
    if p.kind != "range" {
        return None;
    }
    let mut bounds = [(0, 1); 4];
    for (i, j) in [0, 2, 1, 3].into_iter().enumerate() {
        let f = recorded_number("range", p.numbers.get(j)?)?;
        bounds[i] = (f.numerator(), f.denominator());
    }
    region_of_bounds(bounds)
}

pub(super) fn route(
    req: &RecomposeRequest,
    limits: MacroExpansionLimits,
) -> Option<(Recomposition, Option<Value>)> {
    let doc = document(&req.source, req.config.language, &req.config.definitions)?;
    let set = PlacementRecord::resolve(&doc, req.placement_record.as_ref(), None);
    if set.record["placements"]
        .as_array()?
        .iter()
        .any(|r| r["by"] == "composition")
    {
        return Some(choose(req, limits, &doc, set).unwrap_or((
            Recomposition::Unchanged {
                reason: "unsupported_sentence",
            },
            None,
        )));
    }
    if !set.phrases.iter().any(|p| p.quotes.is_some()) {
        return None;
    }
    // The old composer wrote unquoted names. Quoted description words stay fixed.
    if set
        .phrases
        .iter()
        .any(|p| p.quotes.is_none() && p.kind == "range" && !p.words.trim().is_empty())
    {
        return None;
    }
    Some((
        Recomposition::Unchanged {
            reason: if req
                .migration_placement
                .as_ref()
                .is_some_and(|m| m.legacy_redraw)
            {
                "nothing_to_move"
            } else {
                "missing_placement_record"
            },
        },
        None,
    ))
}

fn principled_answer(
    result: Result<(Vec<usize>, OtherAnswer), composition::Unsolved>,
) -> Result<(Vec<usize>, &'static str), Recomposition> {
    match result {
        Ok((answer, OtherAnswer::Near)) => Ok((answer, "near")),
        Ok((answer, OtherAnswer::Next)) => Ok((answer, "next")),
        Ok((_, OtherAnswer::None)) => Err(Recomposition::Unchanged {
            reason: "no_other_answer",
        }),
        Err(_) => Err(Recomposition::Unchanged { reason: "unsolved" }),
    }
}

fn choose(
    req: &RecomposeRequest,
    limits: MacroExpansionLimits,
    doc: &NormalizedDdlDocument,
    mut set: PlacementRecord,
) -> Option<(Recomposition, Option<Value>)> {
    let unchanged = |reason| Some((Recomposition::Unchanged { reason }, None));
    let lang = doc.language();
    let defs = &req.config.definitions;
    let compilation = canonical(doc.source(), lang, defs, limits)?;
    let ast = &compilation.semantic_document.as_ref()?.ast;
    let clauses = inku_ddl::parse_clause_stream(doc).ok()?;
    let entries = set.record["placements"].as_array()?;
    let mut partners = std::collections::BTreeSet::new();
    for reference in entries
        .iter()
        .flat_map(|e| e["refs"].as_array().into_iter().flatten())
    {
        let matching: Vec<_> = set
            .phrases
            .iter()
            .filter(|p| p.kind != "angle" && reference["sentence"] == p.sentence)
            .collect();
        let partner = match matching.as_slice() {
            [one] => one.sentence_number,
            several => {
                let mut hits = several
                    .iter()
                    .filter(|p| reference["numbers"] == serde_json::json!(p.numbers));
                let sentence = hits.next()?.sentence_number;
                if hits.next().is_some() {
                    return None;
                }
                sentence
            }
        };
        partners.insert(partner);
    }
    let mut layers = Vec::new();
    let mut candidates = BTreeMap::new();
    let mut pinned = BTreeMap::new();
    let mut previous = Vec::new();
    for instruction in &ast.instructions {
        let entity = &instruction.entity;
        if matches!(&entity.head, SemanticHead::MacroInvocation(head) if head.object_aspect.is_none())
        {
            if entity.numeric_range.is_some()
                || entity.numeric_position.is_some()
                || entity.numeric_segment.is_some()
                || instruction.position.is_some()
            {
                return None;
            }
            continue;
        }
        let i = layers.len();
        let layer = pinned_layer(instruction)?;
        let at = instruction.entity.head.source().span.start_byte;
        let c = clauses
            .clauses
            .iter()
            .position(|c| (c.span.start_byte..c.span.end_byte).contains(&at))?
            + 1;
        let movable = set.phrases.iter().enumerate().find_map(|(j, p)| {
            if p.sentence_number != c || p.kind == "angle" || set.matches[j].state != "placed" {
                return None;
            }
            let k = set.matches[j].index?;
            let r = &entries[k];
            (r["by"] == "composition"
                && !partners.contains(&c)
                && r["refs"].as_array().is_none_or(Vec::is_empty))
            .then_some((j, k))
        });
        if let Some((j, k)) = movable {
            candidates.insert(i, (j, k));
            previous.push(current(&set.phrases[j], &entries[k]));
        } else {
            pinned.insert(i, vec![pinned_box(instruction, &layer)?]);
            previous.push(Some(pinned_answer()));
        }
        layers.push(layer);
    }
    if candidates.is_empty() {
        return unchanged("no_eligible_placement");
    }
    let mut reading = default_reading(&layers);
    reading.pinned = pinned;
    let seed = req.seed.get();
    let background = ast
        .background
        .as_ref()
        .and_then(composition_background)
        .unwrap_or_else(|| "white".to_owned());
    let (answer, kind) = match req.mode {
        RecomposeMode::Chance => match chance_answer(&layers, &reading, seed, &req.work_id) {
            Ok(answer) => (answer, "chance"),
            Err(_) => return unchanged("unsolved"),
        },
        RecomposeMode::Principled => {
            let old = previous.iter().copied().collect::<Option<Vec<_>>>();
            let result = composition::search_and_other(
                &layers,
                &reading,
                &background,
                old.as_deref(),
                seed,
                &req.work_id,
            );
            match principled_answer(result) {
                Ok(answer) => answer,
                Err(outcome) => return Some((outcome, None)),
            }
        }
    };
    let mut source = req.source.clone();
    let mut moves = Vec::new();
    for (i, (j, k)) in candidates.into_iter().rev() {
        let p = &set.phrases[j];
        let index = *answer.get(i)?;
        if previous[i] == Some(index) {
            continue;
        }
        let numbers = in_region(p.kind, index, &p.numbers, layers[i].action == "line_up")?;
        let entry = &mut set.record["placements"][k];
        let range = written_range(index)?;
        let ja = lang == ResolvedInstructionLanguage::Ja;
        let words = if entry["words_by"] == "core" {
            if ja { range.words_ja } else { range.words_en }
        } else {
            p.words.clone()
        };
        let moved = p.moved(doc, &numbers)?;
        let mut text = moved
            [p.span.start_byte..moved.len() - (doc.source().len() - p.span.end_byte)]
            .to_owned();
        text.replace_range(
            p.words_span.start_byte - p.span.start_byte..p.words_span.end_byte - p.span.start_byte,
            &words,
        );
        let span = p.span.start_byte..p.span.end_byte;
        if text == source[span.clone()] {
            continue;
        }
        moves.push(RangeMove {
            layer: i,
            from_key: previous[i].map(|x| region_key(x).into()),
            from: source[span.clone()].into(),
            to_key: region_key(index).into(),
            to: text.clone(),
        });
        source.replace_range(span, &text);
        entry["words"] = Value::String(words);
        entry["region"] = Value::String(region_key(index).into());
    }
    if moves.is_empty() {
        return unchanged("same_ranges");
    }
    if canonical(&source, lang, defs, limits).is_none() {
        return unchanged("not_canonical_after");
    }
    let after =
        PlacementRecord::resolve(&document(&source, lang, defs)?, Some(&set.record), None).phrases;
    if after.len() != set.phrases.len() {
        return unchanged("not_canonical_after");
    }
    for (m, p) in set.matches.iter().zip(after) {
        if m.state == "placed"
            && let Some(i) = m.index
        {
            let e = &mut set.record["placements"][i];
            e["numbers"] = serde_json::json!(p.numbers);
            e["sentence"] = Value::String(p.sentence);
        }
    }
    let verified =
        PlacementRecord::resolve(&document(&source, lang, defs)?, Some(&set.record), None);
    if set
        .matches
        .iter()
        .zip(&verified.matches)
        .any(|(before, now)| {
            before.state == "placed" && (now.state != "placed" || before.index != now.index)
        })
    {
        return unchanged("not_canonical_after");
    }
    moves.reverse();
    Some((
        Recomposition::Recomposed {
            source,
            moves,
            answer: kind,
        },
        Some(set.record),
    ))
}

#[test]
fn failed_search_keeps_the_source_and_reports_unsolved() {
    assert!(matches!(
        principled_answer(Err(composition::Unsolved::NoRanges)),
        Err(Recomposition::Unchanged { reason: "unsolved" })
    ));
}

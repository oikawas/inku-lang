//! Deterministic editor operations. No compiler completion or provider calls.
use inku_ddl::{NormalizedDdlDocument, SourceSpan, placement_record::PlacementRecord};
use serde::Deserialize;
use serde_json::{Value, json};

pub const FLAGS: [&str; 4] = ["law_fitted", "off_law", "reference_moved", "clamped"];

#[derive(Deserialize)]
struct Input {
    source: String,
    config: Option<crate::machine::PipelineConfig>,
    placement_record: Option<Value>,
    completion_ranges: Option<Value>,
    operation: Option<String>,
    index: Option<usize>,
    numbers: Option<Vec<String>>,
}

impl Input {
    fn document(&self) -> Option<NormalizedDdlDocument> {
        if let Some(c) = &self.config {
            crate::recompose::document(&self.source, c.language, &c.definitions)
        } else {
            let language =
                inku_ddl::resolve_instruction_language(&self.source, Some("auto"), "ja").ok()?;
            NormalizedDdlDocument::new(&self.source, language, vec![]).ok()
        }
    }
    fn resolve(&self, doc: &NormalizedDdlDocument) -> PlacementRecord {
        let old = self
            .completion_ranges
            .as_ref()
            .and_then(|v| serde_json::from_value(v.clone()).ok());
        PlacementRecord::resolve(doc, self.placement_record.as_ref(), old.as_ref())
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

fn states(input: Input) -> Option<Value> {
    let doc = input.document()?;
    let set = input.resolve(&doc);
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
    let placements = set
        .phrases
        .iter()
        .zip(&set.matches)
        .enumerate()
        .map(|(i, (p, m))| {
            let shape = match p.kind {
                "point" => Some("cross"),
                "range" => Some("frame"),
                "segment" => Some("line"),
                _ => None,
            };
            let overlay = shape.map(|shape| json!({"shape":shape,"numbers":p.numbers}));
            json!({
                "index": i, "span": spans(p.span), "words_span": spans(p.words_span),
                "number_spans": p.number_spans.iter().copied().map(spans).collect::<Vec<_>>(),
                "kind": p.kind, "words": p.words, "numbers": p.numbers,
                "sentence_number": p.sentence_number, "state": m.state, "flags": flags(&current,m.state,m.index.map(|j|&set.record["placements"][j])),
                "recorded": m.index.map(|j| &set.record["placements"][j]),
                "overlay": overlay
            })
        })
        .collect::<Vec<_>>();
    Some(json!({"schema":"inku.placement-states.v1","placements":placements}))
}

fn rewrite(input: Input) -> Option<Value> {
    let doc = input.document()?;
    let set = input.resolve(&doc);
    let index = input.index?;
    let schema = "inku.placement-rewrite.v1";
    match input.operation.as_deref()? {
        "bind" => Some(json!({"schema":schema,"placement_record":set.bind(index)?})),
        "move" => Some(
            json!({"schema":schema,"source":set.phrases.get(index)?.moved(&doc,input.numbers.as_ref()?)?}),
        ),
        _ => None,
    }
}

fn call(bytes: &[u8], op: fn(Input) -> Option<Value>) -> Vec<u8> {
    serde_json::from_slice(bytes)
        .ok()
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
            assert_eq!(run(input, true)["error"], "invalid_request");
        }
    }
}

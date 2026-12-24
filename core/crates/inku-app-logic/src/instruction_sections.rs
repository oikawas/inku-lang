//! Link the words of a description to the titled sections of its DDL.
use crate::shipping_defaults::{Refused, refused};
use serde_json::{Map, Value, json};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use unicode_normalization::UnicodeNormalization;
use unicode_segmentation::UnicodeSegmentation;

fn latin(grapheme: &str) -> bool {
    grapheme.len() == 1 && grapheme.as_bytes()[0].is_ascii_alphanumeric()
}

// Compare canonical equivalents, including expanding case pairs (ß/SS) and
// both lowercase sigmas. Dotless i has no default case fold to ASCII i.
fn fold(text: &str) -> String {
    let mut result = String::new();
    for c in text.nfd().flat_map(char::to_lowercase) {
        if c == 'ı' {
            result.push(c);
        } else {
            result.extend(c.to_uppercase().flat_map(char::to_lowercase));
        }
    }
    result
}

struct Description {
    folded: String,
    // Folded byte boundary -> original UTF-16 position and adjoining word flags.
    boundaries: BTreeMap<usize, (usize, bool, bool)>,
}

impl Description {
    fn new(text: &str) -> Self {
        let mut folded = String::new();
        let mut boundaries = BTreeMap::new();
        let mut offset = 0;
        let mut prior = false;
        for g in text.graphemes(true) {
            boundaries.insert(folded.len(), (offset, prior, latin(g)));
            prior = latin(g);
            offset += g.encode_utf16().count();
            folded.push_str(&fold(g));
        }
        boundaries.insert(folded.len(), (offset, prior, false));
        Self { folded, boundaries }
    }

    fn occurrences(&self, words: &str) -> Vec<(usize, usize)> {
        let head = words.graphemes(true).next().is_some_and(latin);
        let tail = words.graphemes(true).next_back().is_some_and(latin);
        let needle = fold(words);
        self.folded
            .match_indices(&needle)
            .filter_map(|(at, _)| {
                let &(start, before, _) = self.boundaries.get(&at)?;
                let &(end, _, after) = self.boundaries.get(&(at + needle.len()))?;
                (!(head && before || tail && after)).then_some((start, end))
            })
            .collect()
    }
}

fn numbered(name: &str) -> (&str, i64) {
    let words = name.trim_end_matches(|c: char| c.is_ascii_digit());
    if !words.is_empty()
        && let Ok(n) = name[words.len()..].parse::<i64>()
        && n >= 2
    {
        return (words, n);
    }
    (name, 1)
}

pub(super) fn answer(request: &Map<String, Value>) -> Result<Value, Refused> {
    let string = |key| {
        request
            .get(key)
            .and_then(Value::as_str)
            .ok_or_else(|| refused("invalid", key))
    };
    let description = Description::new(string("description")?);
    let mut seen = BTreeSet::new();
    let sections: Vec<_> = inku_ddl::ddl_title_lines(string("ddl")?)
        .into_iter()
        .map(|title| title.name)
        .filter(|name| !name.is_empty() && seen.insert(name.nfc().collect::<String>()))
        .collect();
    let mut wanted = Vec::new();
    for name in &sections {
        let (mut words, mut number) = numbered(name);
        if !seen.contains(&words.nfc().collect::<String>())
            && !description.occurrences(name).is_empty()
        {
            words = name;
            number = 1;
        }
        wanted.push((Reverse(words.graphemes(true).count()), number, words, name));
    }
    // Stable for equal lengths and numbers: the earlier DDL title has priority.
    wanted.sort_by_key(|&(length, number, _, _)| (length, number));
    let mut chosen = BTreeMap::new();
    for (_, _, words, name) in wanted {
        for (start, end) in description.occurrences(words) {
            // Disjoint intervals: only the last interval starting before end can overlap.
            if chosen
                .range(..end)
                .next_back()
                .is_none_or(|(_, &(right, _))| right <= start)
            {
                chosen.insert(start, (end, name));
                break;
            }
        }
    }
    let phrases: Vec<_> = chosen
        .into_iter()
        .map(|(start, (end, name))| json!({"start_utf16":start,"end_utf16":end,"section":name}))
        .collect();
    Ok(json!({"outcome":"ok","sections":sections,"phrases":phrases}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phone_series_instruction_sections() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../../fixtures/phone-series-choices.json"
        ))
        .unwrap();
        for case in fixture["instruction_sections"].as_array().unwrap() {
            let actual: Value = serde_json::from_slice(&crate::saved_work(
                serde_json::to_vec(&case["input"]).unwrap(),
            ))
            .unwrap();
            assert_eq!(actual["outcome"], "ok", "{actual}");
            for field in ["sections", "phrases"] {
                assert_eq!(actual[field], case["expected"][field], "{}", case["name"]);
            }
        }
    }
}

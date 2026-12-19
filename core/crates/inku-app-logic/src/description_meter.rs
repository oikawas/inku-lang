//! Dictionary-backed Server description counts, with no model or Python runtime.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, OnceLock};

use regex::Regex;
use sudachi::analysis::{Mode, Tokenize, stateless_tokenizer::StatelessTokenizer};
use sudachi::config::Config;
use sudachi::dic::dictionary::JapaneseDictionary;

use crate::input_whitespace::trim_input_whitespace;

use crate::description_labels::pipeline_description;

type JapaneseCache = Option<(String, Arc<JapaneseDictionary>)>;
type EnglishCache = Option<(String, Arc<HashMap<String, usize>>)>;
static JAPANESE: OnceLock<Mutex<JapaneseCache>> = OnceLock::new();
static ENGLISH: OnceLock<Mutex<EnglishCache>> = OnceLock::new();

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("static Server meter pattern")
}

static BREAKS: LazyLock<Regex> = LazyLock::new(|| regex(r"[\s、。，．,.!！?？・]+"));
static UNREAD_CATEGORY: LazyLock<Regex> = LazyLock::new(|| regex(r"[\p{L}\p{N}]"));
static KANJI: LazyLock<Regex> = LazyLock::new(|| regex(r"[㐀-䶿一-鿿豈-﫿々〆〇]"));
static ENGLISH_FINAL_LE: LazyLock<Regex> = LazyLock::new(|| regex(r"[^aeiouy]le$"));
static ENGLISH_VOWELS: LazyLock<Regex> = LazyLock::new(|| regex(r"[aeiouy]+"));
static ENGLISH_WORDS: LazyLock<Regex> = LazyLock::new(|| regex(r"[A-Za-z]+(?:'[A-Za-z]+)*"));

/// The cache behind `cell`. A panic while it was held poisons the Mutex; the
/// cache is dropped then, so the next call reads its dictionary again.
fn cache<T>(cell: &'static OnceLock<Mutex<Option<T>>>) -> MutexGuard<'static, Option<T>> {
    let mutex = cell.get_or_init(|| Mutex::new(None));
    mutex.lock().unwrap_or_else(|poisoned| {
        let mut guard = poisoned.into_inner();
        *guard = None;
        mutex.clear_poison();
        guard
    })
}

fn japanese_dictionary(directory: &str) -> Result<Arc<JapaneseDictionary>, String> {
    let mut cache = cache(&JAPANESE);
    if let Some((path, dictionary)) = cache.as_ref()
        && path == directory
    {
        return Ok(dictionary.clone());
    }
    let root = Path::new(directory);
    let config = Config::new(
        Some(root.join("sudachi.json")),
        Some(root.to_path_buf()),
        Some(root.join("system.dic")),
    )
    .map_err(|_| "meter_dictionary_configuration_unavailable")?;
    let dictionary = Arc::new(
        JapaneseDictionary::from_cfg(&config)
            .map_err(|_| "meter_japanese_dictionary_unavailable")?,
    );
    *cache = Some((directory.to_owned(), dictionary.clone()));
    Ok(dictionary)
}

fn kana_mora(reading: &str) -> usize {
    reading
        .chars()
        .filter(|ch| {
            *ch == 'ー' || (('ァ'..='ヺ').contains(ch) && !"ァィゥェォャュョヮ".contains(*ch))
        })
        .count()
}

fn katakana(reading: &str) -> String {
    reading
        .chars()
        .map(|ch| {
            if ('ぁ'..='ゖ').contains(&ch) {
                char::from_u32(ch as u32 + 0x60).unwrap()
            } else {
                ch
            }
        })
        .collect()
}

fn japanese(source: &str, directory: &str) -> Result<serde_json::Value, String> {
    let dictionary = japanese_dictionary(directory)?;
    let tokenizer = StatelessTokenizer::new(dictionary);
    let mut phrases = Vec::new();
    let mut unread = Vec::new();
    for phrase in BREAKS.split(source).filter(|phrase| !phrase.is_empty()) {
        let morphemes = tokenizer
            .tokenize(phrase, Mode::C, false)
            .map_err(|_| "meter_tokenization_failed")?;
        let mut count = 0;
        for morpheme in morphemes.iter() {
            let reading = morpheme.reading_form();
            let reading = if reading.is_empty() {
                katakana(&morpheme.surface())
            } else {
                katakana(reading)
            };
            count += kana_mora(&reading);
            for ch in reading.chars() {
                if ch == 'ー' || ('ァ'..='ヺ').contains(&ch) {
                    continue;
                }
                let single = ch.to_string();
                if UNREAD_CATEGORY.is_match(&single) {
                    count += if KANJI.is_match(&single) { 2 } else { 1 };
                    unread.push(single);
                }
            }
        }
        phrases.push(count);
    }
    Ok(
        serde_json::json!({"mora": phrases.iter().sum::<usize>(), "phrases": phrases, "unread": unread}),
    )
}

fn english_dictionary(directory: &str) -> Result<Arc<HashMap<String, usize>>, String> {
    let mut cache = cache(&ENGLISH);
    if let Some((path, dictionary)) = cache.as_ref()
        && path == directory
    {
        return Ok(dictionary.clone());
    }
    let text = std::fs::read_to_string(Path::new(directory).join("cmudict.dict"))
        .map_err(|_| "meter_english_dictionary_unavailable")?;
    let mut entries = HashMap::new();
    for line in text.lines() {
        let mut pieces = line.split('#').next().unwrap_or("").split_whitespace();
        if let Some(word) = pieces.next()
            && !word.contains('(')
        {
            entries.insert(
                word.to_owned(),
                pieces
                    .filter(|phoneme| phoneme.chars().last().is_some_and(|ch| ch.is_ascii_digit()))
                    .count(),
            );
        }
    }
    let entries = Arc::new(entries);
    *cache = Some((directory.to_owned(), entries.clone()));
    Ok(entries)
}

fn estimated_syllables(word: &str) -> usize {
    let mut word = word.to_lowercase().replace('\'', "");
    if word.len() > 2 && word.ends_with('e') && !ENGLISH_FINAL_LE.is_match(&word) {
        word.pop();
    }
    ENGLISH_VOWELS.find_iter(&word).count().max(1)
}

fn english(source: &str, directory: &str) -> Result<serde_json::Value, String> {
    let dictionary = english_dictionary(directory)?;
    let mut lines = Vec::new();
    let mut unknown = Vec::new();
    for line in source
        .split('\n')
        .filter(|line| !trim_input_whitespace(line).is_empty())
    {
        let mut count = 0;
        for word in ENGLISH_WORDS.find_iter(line).map(|word| word.as_str()) {
            count += match dictionary.get(&word.to_lowercase()) {
                Some(count) => *count,
                None => {
                    unknown.push(word.to_owned());
                    estimated_syllables(word)
                }
            };
        }
        lines.push(count);
    }
    Ok(
        serde_json::json!({"syllables": lines.iter().sum::<usize>(), "lines": lines, "unknown": unknown}),
    )
}

/// A missing dictionary is an explicit failure, never a character-count reading.
pub fn count_description_meter(
    text: String,
    language_code: String,
    dictionary_directory: String,
) -> Vec<u8> {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if text.chars().count() > 4000 {
            return Err("meter_text_too_long".to_owned());
        }
        let source = pipeline_description(&text);
        match language_code.as_str() {
            "ja" => japanese(trim_input_whitespace(&source), &dictionary_directory),
            "en" => english(trim_input_whitespace(&source), &dictionary_directory),
            _ => Err("meter_language_invalid".to_owned()),
        }
    }))
    .unwrap_or_else(|_| Err("meter_internal_invariant".to_owned()));
    serde_json::to_vec(&result.unwrap_or_else(|code| serde_json::json!({"error": code})))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn poison<T: Send + 'static>(cell: &'static OnceLock<Mutex<Option<T>>>) {
        let mutex = cell.get_or_init(|| Mutex::new(None));
        let _ = std::thread::spawn(move || {
            let _guard = mutex
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            panic!("poison the cache");
        })
        .join();
        assert!(mutex.is_poisoned());
    }

    // A panic while a dictionary cache is held poisons its Mutex. The next
    // call must read the dictionary again, not answer `meter_internal_invariant`
    // until the process restarts.
    #[test]
    fn a_poisoned_dictionary_cache_is_read_again() {
        poison(&ENGLISH);
        poison(&JAPANESE);
        let missing = |language: &str| {
            serde_json::from_slice::<serde_json::Value>(&count_description_meter(
                "古池や hello".to_owned(),
                language.to_owned(),
                "/missing-inku-meter-resource".to_owned(),
            ))
            .unwrap()
        };
        assert_eq!(
            missing("en")["error"],
            "meter_english_dictionary_unavailable"
        );
        assert_eq!(
            missing("ja")["error"],
            "meter_dictionary_configuration_unavailable"
        );
    }

    // Concrete failure: character counts misname a kanji haiku, and vowel-group
    // estimates miss CMU's pronunciation. One fixture checks both native dictionaries.
    #[test]
    fn counts_match_server_dictionary_readings() {
        // CI points at the prepared dictionaries; by default use the copy the
        // Apple package ships, which is the same place CI points at.
        let directory = std::env::var("INKU_METER_TEST_RESOURCES").unwrap_or_else(|_| {
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../../apple/Packages/InkuHost/Sources/InkuHost/Resources/description-meter"
            )
            .to_owned()
        });
        let count = |text: &str, language: &str| {
            serde_json::from_slice::<serde_json::Value>(&count_description_meter(
                text.to_owned(),
                language.to_owned(),
                directory.clone(),
            ))
            .unwrap()
        };
        assert_eq!(
            count("１．古池や[季語は蛙]\n蛙飛び込む\n水の音", "ja"),
            serde_json::json!({"mora":17,"phrases":[5,7,5],"unread":[]})
        );
        assert_eq!(count("今日は東京で雨", "ja")["mora"], 10);
        assert_eq!(
            count("濡", "ja"),
            serde_json::json!({"mora":2,"phrases":[2],"unread":["濡"]})
        );
        assert_eq!(
            count(
                "1. An old silent pond[not read]\nA frog jumps into the pond\nSplash! Silence again.",
                "en"
            ),
            serde_json::json!({"syllables":17,"lines":[5,7,5],"unknown":[]})
        );
        assert_eq!(
            count("zzqvblat", "en"),
            serde_json::json!({"syllables":1,"lines":[1],"unknown":["zzqvblat"]})
        );
        assert_eq!(count("\u{feff}古池や\u{feff}", "ja"), count("古池や", "ja"));
        assert_eq!(
            count("hello\n\u{feff}\nhello", "en"),
            serde_json::json!({"syllables":4,"lines":[2,2],"unknown":[]})
        );
        assert_eq!(
            count("\u{1c}\u{1d}\nhello\n\u{1e}\u{1f}", "en"),
            serde_json::json!({"syllables":2,"lines":[0,2,0],"unknown":[]})
        );
        assert_eq!(kana_mora(&katakana("きゃっとラーメン")), 7);
        let missing = count_description_meter(
            "古池や".to_owned(),
            "ja".to_owned(),
            "/missing-inku-meter-resource".to_owned(),
        );
        assert!(
            serde_json::from_slice::<serde_json::Value>(&missing)
                .unwrap()
                .get("error")
                .is_some()
        );
    }
}

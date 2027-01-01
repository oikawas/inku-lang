//! Resolve the plugin references in an editor buffer without starting a run.

use inku_ddl::{
    MacroDefinition, MacroInvocationResolutionDiagnosticKind as Kind, SAIJIKI_ASSET_ID,
    resolve_macro_invocations,
};
use inku_pipeline::{
    core_boundary::{CompilerOptions, compile_committed},
    machine::{LockedDefinition, VisibleDocument},
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::plugin_diagnostics::{MAX_INPUT_BYTES, PluginName, explain_all};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    source: String,
    language: inku_ddl::ResolvedInstructionLanguage,
    definitions: Vec<MacroDefinition>,
    #[serde(default)]
    summaries: Vec<String>,
    #[serde(default)]
    pictures: std::collections::BTreeMap<String, String>,
    locks: Vec<LockedDefinition>,
    compiler: Option<CompilerOptions>,
    #[serde(default)]
    enabled: Vec<String>,
    #[serde(default)]
    disabled: Vec<String>,
    #[serde(default)]
    plugin_names: Vec<Value>,
}

/// The UTF-16 offset of each asked byte position of a source, which must be a
/// character boundary or the end, counted in one pass.
struct Utf16Offsets {
    /// Sorted, distinct byte positions with their UTF-16 offsets; empty when
    /// the source is ASCII, where the two are the same.
    table: Vec<(usize, usize)>,
}

impl Utf16Offsets {
    fn new(source: &str, mut positions: Vec<usize>) -> Self {
        if source.is_ascii() {
            return Self { table: Vec::new() };
        }
        positions.sort_unstable();
        positions.dedup();
        let mut table = Vec::with_capacity(positions.len());
        let mut wanted = positions.into_iter().peekable();
        let mut units = 0;
        for (byte, character) in source.char_indices() {
            while let Some(position) = wanted.next_if(|position| *position <= byte) {
                table.push((position, units));
            }
            units += character.len_utf16();
        }
        for position in wanted {
            table.push((position, units));
        }
        Self { table }
    }

    fn at(&self, byte: usize) -> usize {
        if self.table.is_empty() {
            return byte;
        }
        self.table
            .binary_search_by_key(&byte, |(position, _)| *position)
            .map_or(byte, |found| self.table[found].1)
    }
}

fn run(bytes: &[u8]) -> Result<Value, ()> {
    if bytes.len() > 16 * 1024 * 1024 {
        return Err(());
    }
    let input: Input = serde_json::from_slice(bytes).map_err(|_| ())?;
    let identities: Vec<_> = input
        .definitions
        .iter()
        .map(|definition| definition.identity())
        .collect();
    let mut locks = input.locks;
    for lock in &mut locks {
        if let Some((definition, _)) =
            input
                .definitions
                .iter()
                .zip(&identities)
                .find(|(_, identity)| {
                    identity.as_ref().is_ok_and(|identity| {
                        identity.qualified_name() == lock.qualified_name
                            && identity.version() == lock.version
                            && format!("sha256:{}", identity.full_digest_hex()) == lock.digest
                    })
                })
        {
            for alias in definition.alias_qualified_names() {
                if !lock.aliases.contains(&alias) {
                    lock.aliases.push(alias);
                }
            }
        }
    }
    let visible = VisibleDocument {
        source: input.source.clone(),
        language: input.language,
        macro_locks: locks,
        saijiki: SAIJIKI_ASSET_ID.into(),
    };
    let entries: Vec<Value> = input.definitions.iter().zip(&identities).enumerate().filter_map(|(index, (definition, identity))| {
        let identity = identity.as_ref().ok()?;
        if !visible.macro_locks.iter().any(|lock| lock.qualified_name == identity.qualified_name()) { return None; }
        let (ja, en) = inku_pipeline::plugin_offer::visible_names(definition);
        let note = input.summaries.get(index).cloned().unwrap_or_default();
        let ja_written = inku_pipeline::plugin_offer::primary_name(definition, inku_ddl::ResolvedInstructionLanguage::Ja);
        let en_written = inku_pipeline::plugin_offer::primary_name(definition, inku_ddl::ResolvedInstructionLanguage::En);
        Some(json!({"qualified_name": identity.qualified_name(), "surface_ja": ja, "surface_en": en,
                    "word_kind": definition.plugin_v2.as_ref().map_or("scene", |v| v.kind.as_str()),
                    "written_ja": ja_written, "written_en": en_written,
                    "example_ja": format!("{}。", ja_written), "example_en": format!("{}.", en_written),
                "note_ja": note, "note_en": note,
                "preview_url": input.pictures.get(identity.qualified_name()).cloned().unwrap_or_default()}))
    }).collect();
    let document = visible
        .document()
        .map_err(|_| ())?
        .with_definition_names(&input.definitions);
    let resolution = resolve_macro_invocations(&document, &input.definitions).map_err(|_| ())?;
    // Find visible spellings through the same resolver even when the saved lock
    // identifies another version. Then ask it to classify that original lock.
    let mut shadow = visible.clone();
    for lock in &mut shadow.macro_locks {
        if let Some(identity) = identities
            .iter()
            .filter_map(|identity| identity.as_ref().ok())
            .find(|identity| identity.qualified_name() == lock.qualified_name)
        {
            lock.version = identity.version().to_owned();
            lock.digest = format!("sha256:{}", identity.full_digest_hex());
        }
    }
    let shadow_document = shadow
        .document()
        .map_err(|_| ())?
        .with_definition_names(&input.definitions);
    let shadow_resolution =
        resolve_macro_invocations(&shadow_document, &input.definitions).map_err(|_| ())?;
    let mut diagnostics: Vec<Value> = resolution.diagnostics.iter().map(|item| {
        let mut kind = item.kind;
        if kind == Kind::MissingLock && item.surface.starts_with(['{', '｛'])
            && let Some(found) = shadow_resolution.resolved.iter().find(|found| found.span == item.span)
            && let Some(lock) = visible.macro_locks.iter().find(|lock| lock.qualified_name == found.lock.qualified_name)
            && let Some(identity) = identities.iter().filter_map(|identity| identity.as_ref().ok()).find(|identity| identity.qualified_name() == lock.qualified_name)
        {
            if identity.version() != lock.version { kind = Kind::VersionMismatch; }
            else if format!("sha256:{}", identity.full_digest_hex()) != lock.digest { kind = Kind::DigestMismatch; }
        }
        let reason = match kind {
            Kind::OldNotation => "plugin_old_notation",
            Kind::AmbiguousLockPrefix => "macro_resolution_ambiguous_lock_prefix",
            Kind::VersionMismatch => "macro_resolution_version_mismatch",
            Kind::DigestMismatch => "macro_resolution_digest_mismatch",
            Kind::MissingDefinition => "macro_resolution_missing_definition",
            _ => "macro_resolution_missing_lock",
        };
        json!({"reason": reason, "span": {"start_byte": item.span.start_byte, "end_byte": item.span.end_byte}})
    }).collect();
    if let Some(compiler) = input.compiler
        && let Ok(delivery) = compile_committed(document, &input.definitions, &compiler)
    {
        diagnostics.extend(
            delivery
                .upstream_diagnostics
                .into_iter()
                .filter(|d| d["reason"] == "macro_binding_count_out_of_range"),
        );
    }
    // The explanations are asked of the function itself, not of a JSON round
    // trip, but the round trip's two ways to fail are kept: a `plugin_names`
    // entry the diagnostics do not read, and an input over their 4 MiB.
    let plugin_names = input
        .plugin_names
        .iter()
        .map(PluginName::deserialize)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| ())?;
    {
        #[derive(serde::Serialize)]
        struct Asked<'a> {
            source: &'a str,
            upstream_diagnostics: &'a [Value],
            enabled: &'a [String],
            disabled: &'a [String],
            plugin_names: &'a [Value],
        }
        struct Counted(usize);
        impl std::io::Write for Counted {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                self.0 += bytes.len();
                Ok(bytes.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let mut counted = Counted(0);
        serde_json::to_writer(
            &mut counted,
            &Asked {
                source: &input.source,
                upstream_diagnostics: &diagnostics,
                enabled: &input.enabled,
                disabled: &input.disabled,
                plugin_names: &input.plugin_names,
            },
        )
        .map_err(|_| ())?;
        if counted.0 > MAX_INPUT_BYTES {
            return Err(());
        }
    }
    let explained = explain_all(
        &input.source,
        &diagnostics,
        &input.enabled,
        &input.disabled,
        &plugin_names,
    );
    let mut calls = Vec::new();
    for resolved in resolution.resolved {
        calls.push(json!({"start_byte":resolved.span.start_byte,"end_byte":resolved.span.end_byte,"status":"resolved","qualified_name":resolved.lock.qualified_name}));
    }
    for item in &explained {
        let mut start = item.start_byte as u64;
        let mut end = item.end_byte as u64;
        let name = item.name.as_str();
        if !name.starts_with(['{', '｛']) {
            let text = input.source.get(start as usize..end as usize).ok_or(())?;
            if let Some(offset) = text.find(name) {
                start += offset as u64;
                end = start + name.len() as u64;
            }
        }
        calls.retain(|call| {
            !(call["start_byte"].as_u64().unwrap_or(0) < end
                && call["end_byte"].as_u64().unwrap_or(0) > start)
        });
        let locked_suggestion = if item.reason == "plugin_old_notation" && item.suggestion.is_none()
        {
            resolution
                .diagnostics
                .iter()
                .find(|d| d.span.start_byte == start as usize && d.span.end_byte == end as usize)
                .and_then(|d| {
                    if d.matching_locks.len() == 1 {
                        Some(&d.matching_locks[0].qualified_name)
                    } else {
                        None
                    }
                })
                .filter(|name| {
                    entries
                        .iter()
                        .any(|entry| entry["qualified_name"] == name.as_str())
                })
                .map(|name| json!(name))
        } else {
            None
        };
        let candidates = if item.candidates.is_empty() {
            Value::Null
        } else {
            json!(item.candidates)
        };
        calls.push(json!({"start_byte":start,"end_byte":end,"status":item.reason,"suggestion":locked_suggestion.unwrap_or_else(|| item.suggestion.as_ref().map_or(Value::Null, |suggestion| json!(suggestion))),"candidates":candidates}));
    }
    // Every position is checked first (a bad one fails the whole answer), then
    // the UTF-16 offsets of all of them come from one walk over the source.
    let mut ends = Vec::with_capacity(calls.len() * 2);
    for call in &calls {
        let start = call["start_byte"].as_u64().ok_or(())? as usize;
        let end = call["end_byte"].as_u64().ok_or(())? as usize;
        input.source.get(start..end).ok_or(())?;
        ends.push(start);
        ends.push(end);
    }
    let offsets = Utf16Offsets::new(&input.source, ends);
    for call in &mut calls {
        let start = call["start_byte"].as_u64().ok_or(())? as usize;
        let end = call["end_byte"].as_u64().ok_or(())? as usize;
        let text = input.source.get(start..end).ok_or(())?;
        call["start_utf16"] = json!(offsets.at(start));
        call["end_utf16"] = json!(offsets.at(end));
        call["text"] = json!(text);
        call["spelling"] = json!(if text.starts_with(['{', '｛']) {
            "braced"
        } else {
            "legacy"
        });
    }
    calls.sort_by_key(|call| call["start_byte"].as_u64().unwrap_or(0));
    Ok(json!({"schema":"inku.plugin-calls.v1", "calls":calls, "entries":entries}))
}

pub fn plugin_calls(bytes: Vec<u8>) -> Vec<u8> {
    std::panic::catch_unwind(|| run(&bytes))
        .ok()
        .and_then(Result::ok)
        .and_then(|value| serde_json::to_vec(&value).ok())
        .unwrap_or_else(|| {
            br#"{"schema":"inku.plugin-calls.v1","error":"invalid_request"}"#.to_vec()
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sha256_hex(bytes: &[u8]) -> String {
        use sha2::{Digest, Sha256};
        Sha256::digest(bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    /// The answers' bytes (length and SHA-256) as they were before the
    /// diagnostics were asked of the function, not of a JSON round trip:
    /// Japanese and English sources, characters of one and two UTF-16 units,
    /// every kind of diagnostic, a `plugin_names` entry the diagnostics do not
    /// read, and a source at and just over the 4 MiB the round trip allowed.
    // Run when changing plugin call diagnostics, UTF-16 offsets, size limits or response encoding.
    #[test]
    #[ignore = "プラグイン呼び出しの診断・文字位置・サイズ制限・応答の計算を変えた時だけ --ignored で回す"]
    fn answers_keep_their_bytes() {
        let package: Value = serde_json::from_str(inku_ddl::NATURE_LEAVES_V2_JSON).unwrap();
        let definition: MacroDefinition =
            serde_json::from_value(package["words"][0]["definition"].clone()).unwrap();
        let identity = definition.identity().unwrap();
        let lock = json!({"qualified_name":identity.qualified_name(),"version":identity.version(),"digest":format!("sha256:{}", identity.full_digest_hex())});
        let stale = json!({"qualified_name":identity.qualified_name(),"version":identity.version(),"digest":format!("sha256:{}", "0".repeat(64))});
        let names = json!([{"name":"若葉","qualified_name":"Nature.YoungLeaves","enabled":true},
            {"name":"young leaves","qualified_name":"Nature.YoungLeaves","enabled":true},
            {"name":"花","qualified_name":"Garden.Flower","enabled":true},
            {"name":"花","qualified_name":"Sky.Flower","enabled":true},
            {"name":"葉","qualified_name":"Tree.Leaf","enabled":false}]);
        let ask = |source: &str, language: &str, locks: &Value, names: &Value| {
            json!({"source":source, "language":language, "definitions":[definition.clone()],
                "summaries":["若葉を描く。"], "pictures":{"Nature.YoungLeaves":"/preview"},
                "locks":locks, "compiler":null,
                "enabled":["Nature.YoungLeaves"], "disabled":["Tree.Leaf"], "plugin_names":names})
        };
        let one = json!([lock]);
        let stale_lock = json!([stale]);
        let empty = json!([]);
        let mut inputs = vec![
            ask(
                "😀｛若葉｝。Nature.YoungLeaves。｛若刃｝。{}。{\"x\":1}。｛未完",
                "ja",
                &one,
                &names,
            ),
            ask(
                "😀 {young leaves}. Nature.YoungLeaves. {unknown word}. 日本語 {young leaf}.",
                "en",
                &one,
                &names,
            ),
            ask("｛若葉｝。", "ja", &stale_lock, &names),
            ask(
                "あ😀い｛若葉｝。𝔸｛花｝。𝔸😀｛葉｝。｛未登録の語｝。Nature.若葉。",
                "ja",
                &one,
                &names,
            ),
            ask(
                "ab {young leaves}. 😀😀 {flower}. {leaf} é {young leaves}.",
                "en",
                &empty,
                &names,
            ),
            ask("", "ja", &one, &names),
            ask(
                "｛若葉｝。",
                "ja",
                &one,
                &json!([{"name":"若葉","qualified_name":"Nature.YoungLeaves","enabled":true,"extra":1}]),
            ),
            ask("｛若葉｝。", "ja", &one, &json!([{"name":"若葉"}])),
            ask("｛若葉｝。", "ja", &one, &json!(["若葉"])),
        ];
        // The diagnostics' input is capped at 4 MiB; measure what the plain
        // filler adds to it, then sit at the cap and one byte over.
        let overhead = serde_json::to_vec(&json!({"source":"","upstream_diagnostics":[],
            "enabled":[],"disabled":[],"plugin_names":[]}))
        .unwrap()
        .len();
        let cap = 4 * 1024 * 1024 - overhead;
        let plain = |filler: usize| json!({"source":" ".repeat(filler), "language":"en", "definitions":[], "locks":[], "compiler":null});
        inputs.push(plain(cap));
        inputs.push(plain(cap + 1));
        let mut wide = "😀。".repeat(50_000);
        wide.push_str("｛若葉｝。😀 Nature.若葉。");
        inputs.push(ask(&wide, "ja", &one, &names));
        assert_eq!(inputs.len(), EXPECTED.len());
        let invalid = (
            59,
            "7912c987fb97bbd5690e56abbc672b41f91a29877f9ee725fef3ee693dd6f9d3",
        );
        let expected = [
            EXPECTED[0],
            EXPECTED[1],
            EXPECTED[2],
            EXPECTED[3],
            EXPECTED[4],
            EXPECTED[5],
            invalid,
            invalid,
            invalid,
            EXPECTED[9],
            invalid,
            EXPECTED[11],
        ];
        for (index, input) in inputs.iter().enumerate() {
            let answer = plugin_calls(serde_json::to_vec(input).unwrap());
            assert_eq!(
                (answer.len(), sha256_hex(&answer).as_str()),
                expected[index],
                "input {index}"
            );
        }
    }

    const EXPECTED: [(usize, &str); 12] = [
        (
            934,
            "19cae90c389c6b50474ee91ca336813bdaae9f4f53a109f4868ef180dffcef44",
        ),
        (
            1110,
            "c9297fd8a10835adcb21aed26093c9eca2ab5d9f0b599d6035ae4147e8d62faf",
        ),
        (
            575,
            "4d2b5b62f4f451aba95a0de73f3275e226033dcc1b4a01bca7e69c47e68190e4",
        ),
        (
            1300,
            "1c3062942300d459d6cf7789d4d7113d7dbedd7bec18839893bd72b67af9317c",
        ),
        (
            744,
            "f2e2ef96ad3b2a771ac99676424ade84cf572bb42688fb332543b3e4ee2e3529",
        ),
        (
            402,
            "0cb97640d10e73b3895d32a79c0de948783dc6fc6a460291bbef806e74bd2e85",
        ),
        (0, ""),
        (0, ""),
        (0, ""),
        (
            57,
            "b0d07479d33a745b63623807554d46ec4a539839e4a7bc5155152f395f191051",
        ),
        (0, ""),
        (
            787,
            "85848dae476404d43746a17bde093513eef2aedd9d41357067c763b27724b3e4",
        ),
    ];

    #[test]
    fn utf16_offsets_counted_in_one_pass_match_counting_from_the_start() {
        for source in ["", "abc", "あ😀い｛若葉｝。𝔸😀 é", "😀😀", "x😀"] {
            let boundaries: Vec<usize> = source
                .char_indices()
                .map(|(byte, _)| byte)
                .chain([source.len()])
                .collect();
            // Asked out of order and twice.
            let asked: Vec<usize> = boundaries
                .iter()
                .rev()
                .chain(&boundaries)
                .copied()
                .collect();
            let offsets = Utf16Offsets::new(source, asked.clone());
            for byte in asked {
                assert_eq!(
                    offsets.at(byte),
                    source[..byte].encode_utf16().count(),
                    "{source} at {byte}"
                );
            }
        }
    }

    #[test]
    fn editor_resolves_names_and_excludes_json_and_incomplete_braces() {
        let package: Value = serde_json::from_str(inku_ddl::NATURE_LEAVES_V2_JSON).unwrap();
        let definition: MacroDefinition =
            serde_json::from_value(package["words"][0]["definition"].clone()).unwrap();
        let identity = definition.identity().unwrap();
        let lock = json!({"qualified_name":identity.qualified_name(),"version":identity.version(),"digest":format!("sha256:{}", identity.full_digest_hex())});
        let result = run(&serde_json::to_vec(&json!({
            "source":"😀｛若葉｝。Nature.YoungLeaves。｛若刃｝。{}。{\"x\":1}。｛未完",
            "language":"ja", "definitions":[definition], "summaries":["若葉を描く。"], "pictures":{"Nature.YoungLeaves":"/preview"}, "locks":[lock], "compiler":null,
            "enabled":["Nature.YoungLeaves"], "plugin_names":[{"name":"若葉","qualified_name":"Nature.YoungLeaves","enabled":true}]
        })).unwrap()).unwrap();
        let calls = result["calls"].as_array().unwrap();
        assert_eq!(calls.len(), 3, "{calls:?}");
        assert_eq!(calls[0]["status"], "resolved");
        assert_eq!(calls[0]["start_utf16"], 2);
        assert_eq!(calls[1]["status"], "plugin_old_notation");
        assert_eq!(calls[1]["text"], "Nature.YoungLeaves");
        assert_eq!(calls[1]["suggestion"], "Nature.YoungLeaves");
        assert_eq!(calls[2]["status"], "plugin_name_mismatch");
        assert_eq!(result["entries"][0]["written_ja"], "｛若葉｝");
        assert_eq!(result["entries"][0]["written_en"], "{young leaves}");
        assert_eq!(result["entries"][0]["note_ja"], "若葉を描く。");
        assert_eq!(result["entries"][0]["preview_url"], "/preview");
    }

    #[test]
    fn stale_lock_explains_the_braced_name_as_a_version_mismatch() {
        let package: Value = serde_json::from_str(inku_ddl::NATURE_LEAVES_V2_JSON).unwrap();
        let definition: MacroDefinition =
            serde_json::from_value(package["words"][0]["definition"].clone()).unwrap();
        let identity = definition.identity().unwrap();
        let result = run(&serde_json::to_vec(&json!({
            "source":"｛若葉｝。", "language":"ja", "definitions":[definition],
            "locks":[{"qualified_name":identity.qualified_name(),"version":identity.version(),"digest":format!("sha256:{}", "0".repeat(64))}],
            "compiler":null, "plugin_names":[{"name":"若葉","qualified_name":"Nature.YoungLeaves","enabled":true}]
        })).unwrap()).unwrap();
        assert_eq!(result["calls"][0]["status"], "plugin_version_mismatch");
    }

    #[test]
    fn old_alias_has_one_diagnostic_on_its_exact_span() {
        let package: Value = serde_json::from_str(include_str!(
            "../../inku-ddl/tests/fixtures/nature-leaves-2.1-v1.json"
        ))
        .unwrap();
        let definition: MacroDefinition =
            serde_json::from_value(package["entries"][0]["definition"].clone()).unwrap();
        let identity = definition.identity().unwrap();
        let result = run(&serde_json::to_vec(&json!({"source":"Nature.若葉。｛若葉｝。", "language":"ja", "definitions":[definition],
            "locks":[{"qualified_name":identity.qualified_name(),"version":identity.version(),"digest":format!("sha256:{}",identity.full_digest_hex())}],
            "compiler":null,"enabled":["Nature.YoungLeaves","Nature.若葉"], "plugin_names":[{"name":"若葉","qualified_name":"Nature.YoungLeaves","enabled":true}]})).unwrap()).unwrap();
        let calls = result["calls"].as_array().unwrap();
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0]["status"], "plugin_old_notation");
        assert_eq!(calls[0]["text"], "Nature.若葉");
        assert_eq!(calls[0]["suggestion"], "Nature.YoungLeaves");
        assert_eq!(calls[1]["status"], "resolved");
    }

    #[test]
    fn editor_explains_disabled_unknown_and_ambiguous_names() {
        let result = run(&serde_json::to_vec(&json!({
            "source":"｛若葉｝。｛花｝。｛未登録の語｝。", "language":"ja", "definitions":[], "locks":[], "compiler":null,
            "plugin_names":[
                {"name":"若葉", "qualified_name":"Nature.YoungLeaves", "enabled":false},
                {"name":"花", "qualified_name":"Garden.Flower", "enabled":true},
                {"name":"花", "qualified_name":"Sky.Flower", "enabled":true}
            ]
        })).unwrap()).unwrap();
        let calls = result["calls"].as_array().unwrap();
        assert_eq!(
            calls
                .iter()
                .map(|call| call["status"].as_str().unwrap())
                .collect::<Vec<_>>(),
            [
                "plugin_disabled",
                "plugin_name_ambiguous",
                "plugin_not_installed"
            ]
        );
        assert_eq!(
            calls[1]["candidates"],
            json!(["Garden.Flower", "Sky.Flower"])
        );
    }
}

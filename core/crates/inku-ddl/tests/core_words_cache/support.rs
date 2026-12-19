//! Shared by `core_words_cache.rs` and `core_words_cache_across_threads.rs`.

use inku_ddl::plugin_names::plugin_name_is_core_word;
use inku_ddl::work_plan::{WorkPlanSlot, work_plan_vocabulary};
use inku_ddl::*;

/// What the v4 migration does first on a device with a named plugin: it compiles a retired
/// document under the v4 reader, which checks the plugin's name against the core words. The
/// plan vocabulary is then asked under the same reader.
pub fn fill_caches_from_the_v4_reader() {
    let definition = MacroDefinition::from_json(
        &serde_json::json!({
            "schema":"inku.macro-definition.v1","namespace":"Scene","heading":"枯草",
            "version":"1.0.0","parameters":{},"components":{},
            "body":[{"op":"emit","binding":null,"fields":{
                "shape":{"expr":"semantic_ref","category":"shape","id":"circle"},
                "movement":{"expr":"semantic_ref","category":"movement","id":"place"},
                "color":{"expr":"semantic_ref","category":"color","id":"red"},
                "position_x":{"expr":"exact_decimal","value":"0.5"},
                "position_y":{"expr":"exact_decimal","value":"0.5"},
                "radius":{"expr":"exact_decimal","value":"0.1"}
            }}]
        })
        .to_string(),
    )
    .unwrap();
    let id = definition.identity().unwrap();
    let lock = MacroLock::new(
        id.qualified_name(),
        id.version(),
        format!("sha256:{}", id.full_digest_hex()),
    )
    .unwrap();
    let document = NormalizedDdlDocument::new(
        "下端に｛枯草｝を置く。",
        ResolvedInstructionLanguage::Ja,
        vec![lock],
    )
    .unwrap();
    migrate_document_from_saijiki_v4(
        &document,
        std::slice::from_ref(&definition),
        Some(23),
        ScoreLoweringContext::resolve("square", inku_score::Color::White).unwrap(),
    );
    run_with_saijiki_v4_reader_for_tests(|| {
        let _ = plugin_name_is_core_word("small");
        let _ = work_plan_vocabulary();
    });
}

/// Saijiki v5 has no relative-size words (`小さな`・`small` ...), so neither may be a core
/// word a plugin name is refused for, and the plan vocabulary has no size terms.
pub fn assert_current_edition_words() {
    for name in ["小さな", "大きな", "small", "very small", "normal-sized"] {
        assert!(
            !plugin_name_is_core_word(name),
            "{name} is not a Saijiki v5 core word"
        );
    }
    assert!(plugin_name_is_core_word("細い"), "a v5 thickness word is");
    assert!(plugin_name_is_core_word("thin"), "a v5 thickness word is");
    assert!(
        work_plan_vocabulary().terms(WorkPlanSlot::Size).is_empty(),
        "{:?}",
        work_plan_vocabulary().terms(WorkPlanSlot::Size)
    );
}

//! Shared interpretation of saved draw options and per-tab defaults.
use crate::model_catalog::{LEGACY_DRAW_KEYS, draw_option_providers, qualify_ref, split_ref};
use serde_json::{Map, Value, json};
use std::sync::OnceLock;

/// The complete set of draw options and whether each has an off state.
pub const DRAW_OPTIONS: &[(&str, bool)] = &[
    ("route", false),
    ("sketch", true),
    ("composition", true),
    ("kotei", true),
    ("placement", false),
    ("wild", true),
    ("catalog", false),
    ("canvas_aspect", false),
    ("models", false),
];
const TABS: &[&str] = &["describe", "image", "batch_text", "batch_image"];

/// The route that writes a work's DDL from a reading of its description.
pub const ROUTE_READ_AND_DRAW: &str = "read_and_draw";
/// The route through the stages: the work plan, its composition, the laws and
/// the colors.
pub const ROUTE_STAGES: &str = "stages";
/// The routes a work is drawn by.
pub const DRAW_ROUTES: [&str; 2] = [ROUTE_READ_AND_DRAW, ROUTE_STAGES];
/// The ways a run writes positions (A20): words with numbers, or numbers.
pub const PLACEMENT_MODES: [&str; 2] = ["words", "numbers"];
/// The ways a work's colors are chosen, as a saved work records them.
pub const CATALOG_MODES: [&str; 3] = ["fixed", "auto", "random"];
/// The ways the draw options choose a catalog: a work chosen at random is a
/// saved work's record, never an option.
pub const OPTION_CATALOG_MODES: [&str; 2] = ["auto", "fixed"];

/// The first drawing options of a user who saved no drawing setting. The
/// release decides them: the release procedure shows this file to the author
/// and records the version it was reviewed for (`scripts/release-defaults.py`).
const RELEASE_DEFAULTS: &str = include_str!("../data/release-defaults.json");

/// The release file as shipped: `schema`, `reviewed_for_version` and `tabs`.
#[must_use]
pub fn release_defaults() -> &'static Value {
    static PARSED: OnceLock<Value> = OnceLock::new();
    PARSED
        .get_or_init(|| serde_json::from_str(RELEASE_DEFAULTS).expect("embedded release defaults"))
}

const LEGACY_DRAW_DEFAULTS: &str = include_str!("../data/legacy-draw-defaults.json");

/// The per-tab defaults of v2.15.454, the base for a user who saved a drawing
/// setting (`saved_draw_settings`). Author 12-08: those users stay as they
/// were; a new release default applies only to the others.
/// A20 exception (author 12-16): both bases start placement at words.
#[must_use]
pub fn legacy_draw_defaults() -> Value {
    static PARSED: OnceLock<Value> = OnceLock::new();
    PARSED.get_or_init(|| {
        serde_json::from_str(LEGACY_DRAW_DEFAULTS).expect("embedded legacy defaults")
    })["tabs"]
        .clone()
}

/// Whether `user`, the stored settings before normalization, holds a drawing
/// setting: a drawing or Vision model, the color catalog, or the per-tab
/// defaults. A blank or null value is not one. Other settings (text size,
/// captions, the okugaki model) do not count (author 12-29).
fn saved_draw_settings(user: &Value) -> bool {
    LEGACY_DRAW_KEYS
        .iter()
        .any(|key| text(&user[*key]).is_some())
        || user["draw_defaults"].is_object()
}

/// The base defaults for `user`: the fixed legacy ones for a user who saved a
/// drawing setting, otherwise the release's.
fn base_draw_defaults(user: &Value) -> Value {
    if saved_draw_settings(user) {
        legacy_draw_defaults()
    } else {
        release_draw_defaults()
    }
}

/// The release's per-tab defaults, before any user's own choices.
#[must_use]
pub fn release_draw_defaults() -> Value {
    release_defaults()["tabs"].clone()
}

fn image_tab(tab: &str) -> bool {
    matches!(tab, "image" | "batch_image")
}
fn text(value: &Value) -> Option<&str> {
    value.as_str().map(str::trim).filter(|s| !s.is_empty())
}
fn field<'a>(record: &'a Value, first: &str, fallback: &str) -> &'a Value {
    record
        .get(first)
        .filter(|v| !v.is_null())
        .unwrap_or(&record[fallback])
}
fn toggle(value: &Value) -> Value {
    match value.as_str() {
        Some("1") => json!("on"),
        Some("0") => json!("off"),
        _ => Value::Null,
    }
}

/// The position notation (`words` or `numbers`) a saved work's context recorded
/// for its description DDL, from `config.description_ddl.placement`; `null` when
/// it recorded none or something else. Every host reads the same place, so the
/// record [`options_of_work`] takes is built from this and not from a host's own
/// reading of the context (S7, 02:P-11).
#[must_use]
pub fn placement_of_context(context: &Value) -> Value {
    json!(valid_string(
        &context["config"]["description_ddl"]["placement"],
        &PLACEMENT_MODES
    ))
}

/// Read only recorded facts; do not infer missing options from the DDL.
///
/// `resolved_catalog_mode` (optional) is the mode the run resolved, as the
/// saved context's `config.compiler.host.catalog_mode` keeps it. When an
/// automatic choice fell back to the default (`auto_fallback_default`) and the
/// work asked for `auto`, the catalog carries `"fallback": true`, so a host
/// shows that the automatic choice failed (I-730, 2026-12-07). The requested
/// mode stays as it was; [`options_for_recorded`] copies only `id` and `mode`,
/// so a work drawn again never takes the mark.
#[must_use]
pub fn options_of_work(record: &Value) -> Value {
    let mut out: Map<String, Value> = DRAW_OPTIONS
        .iter()
        .map(|(key, _)| ((*key).into(), Value::Null))
        .collect();
    out.insert(
        "route".into(),
        record["draw_route"]
            .as_str()
            .filter(|s| DRAW_ROUTES.contains(s))
            .map_or(Value::Null, |s| json!(s)),
    );
    if out["route"] == ROUTE_READ_AND_DRAW {
        out.insert(
            "placement".into(),
            json!(valid_string(&record["placement"], &PLACEMENT_MODES)),
        );
    }
    for (key, source) in [
        ("sketch", "sketch_requested"),
        ("composition", "composition_requested"),
        ("kotei", "kotei_requested"),
        ("wild", "render_wild"),
    ] {
        out.insert(key.into(), toggle(&record[source]));
    }
    let id = text(field(record, "render_color_catalog_id", "catalog_id"));
    let mode = record["catalog_mode"]
        .as_str()
        .filter(|s| ["fixed", "auto", "random"].contains(s));
    if id.is_some() || mode.is_some() {
        let mut catalog = json!({"id":id,"mode":mode});
        if mode == Some("auto") && record["resolved_catalog_mode"] == "auto_fallback_default" {
            catalog["fallback"] = json!(true);
        }
        out.insert("catalog".into(), catalog);
    }
    if let Some(aspect) = text(field(
        record,
        "render_canvas_aspect_id",
        "render_canvas_aspect",
    )) {
        out.insert("canvas_aspect".into(), json!(aspect));
    }
    let stage1 = text(&record["stage1_model"]);
    let stage2 = text(&record["stage2_model"]);
    if !record["image_ddl"].is_null() {
        if stage1.is_some() {
            out.insert("models".into(), json!({"vision":stage1}));
        }
    } else if stage1.is_some() || stage2.is_some() {
        out.insert("models".into(), json!({"stage1":stage1,"stage2":stage2}));
    }
    Value::Object(out)
}

/// The legacy model and color settings a release fills in for a user who
/// never chose them: the describe tab's drawing model and catalog and the
/// image tab's vision model.
#[must_use]
pub fn release_legacy_settings() -> Value {
    // Author 12-08: users who saved a drawing setting stay as they were, so
    // the fill comes from the fixed legacy defaults.
    let tabs = legacy_draw_defaults();
    let providers = draw_option_providers(&Value::Null, &Value::Null);
    let split = |reference: &str| {
        let (provider, model) = split_ref(reference, &providers);
        (provider.unwrap_or("").to_owned(), model.to_owned())
    };
    let (stage1_provider, stage1_model) =
        split(tabs["describe"]["models"]["stage1"].as_str().unwrap_or(""));
    let (vision_provider, vision_model) =
        split(tabs["image"]["models"]["vision"].as_str().unwrap_or(""));
    let catalog = &tabs["describe"]["catalog"];
    let color = if catalog["mode"] == "auto" {
        "auto"
    } else {
        catalog["id"].as_str().unwrap_or("default")
    };
    json!({"stage1_provider":stage1_provider, "stage1_model":stage1_model,
        "stage2_provider":stage1_provider, "stage2_model":stage1_model,
        "vision_provider":vision_provider, "vision_model":vision_model, "color_catalog_id":color})
}

/// The legacy model a user chose themselves, qualified. A value equal to the
/// release's fill-in is not a choice: older builds saved the filled value
/// whenever any setting was saved.
fn chosen_model(user: &Value, image: bool, providers: &Value) -> Option<String> {
    let (provider_key, model_key) = if image {
        ("vision_provider", "vision_model")
    } else {
        ("stage1_provider", "stage1_model")
    };
    let model = text(&user[model_key])?;
    let legacy = release_legacy_settings();
    // A stored model without its provider was read with the filled provider,
    // as `normalize_user` reads it.
    let provider = text(&user[provider_key]).unwrap_or(legacy[provider_key].as_str().unwrap_or(""));
    let reference = qualify_ref(provider, model, providers);
    split_ref(&reference, providers).0?;
    let fill = qualify_ref(
        legacy[provider_key].as_str().unwrap_or(""),
        legacy[model_key].as_str().unwrap_or(""),
        providers,
    );
    (reference != fill).then_some(reference)
}

/// Build defaults from the user's base (`base_draw_defaults`), with the model
/// and color catalog a user saved themselves in the legacy settings laid over
/// it. `user` is the stored settings before normalization, so a value the
/// normalizer filled in is not taken for the user's choice. `host_providers`
/// are the host's own providers (see `draw_option_providers`); `Value::Null` when it has none to add.
#[must_use]
pub fn default_draw_defaults(user: &Value, host_providers: &Value) -> Value {
    let mut tabs = base_draw_defaults(user);
    let providers = draw_option_providers(user, host_providers);
    let stage1 = chosen_model(user, false, &providers);
    let vision = chosen_model(user, true, &providers);
    let color = text(&user["color_catalog_id"])
        .filter(|color| *color != release_legacy_settings()["color_catalog_id"]);
    for &tab in TABS {
        if image_tab(tab) {
            if let Some(vision) = &vision {
                tabs[tab]["models"] = json!({"vision":vision});
            }
        } else if let Some(stage1) = &stage1 {
            tabs[tab]["models"] = json!({"stage1":stage1,"stage2":stage1});
        }
        if let Some(color) = color {
            tabs[tab]["catalog"] = if color == "auto" {
                json!({"id":tabs[tab]["catalog"]["id"].clone(),"mode":"auto"})
            } else {
                json!({"id":color,"mode":"fixed"})
            };
        }
    }
    tabs
}

fn valid_string<'a>(value: &'a Value, valid: &[&str]) -> Option<&'a str> {
    value.as_str().filter(|s| valid.contains(s))
}

fn model_ref(value: &Value, user: &Value, image: bool, providers: &Value) -> Option<String> {
    let candidate = text(value)?;
    if split_ref(candidate, providers).0.is_some() {
        return Some(candidate.to_owned());
    }
    let (model_key, provider_key) = if image {
        ("vision_model", "vision_provider")
    } else {
        ("stage1_model", "stage1_provider")
    };
    if text(&user[model_key]) == Some(candidate) {
        return text(&user[provider_key])
            .map(|provider| qualify_ref(provider, candidate, providers));
    }
    let owners: Vec<&str> = providers
        .as_object()?
        .iter()
        .filter(|(_, row)| {
            row["models"].as_array().is_some_and(|models| {
                models
                    .iter()
                    .any(|model| model["id"].as_str() == Some(candidate))
            })
        })
        .map(|(id, _)| id.as_str())
        .collect();
    if owners.len() == 1 {
        Some(qualify_ref(owners[0], candidate, providers))
    } else {
        None
    }
}

/// Normalize each field separately, using the provided existing user settings as fallback.
#[must_use]
pub fn normalize_draw_defaults(
    input: &Value,
    user: &Value,
    color_ids: &Value,
    host_providers: &Value,
) -> Value {
    let mut result = default_draw_defaults(user, host_providers);
    let providers = draw_option_providers(user, host_providers);
    let known = |id: &str| {
        id == "auto"
            || color_ids
                .as_array()
                .is_none_or(|ids| ids.iter().any(|v| v.as_str() == Some(id)))
    };
    let release = base_draw_defaults(user);
    for &tab in TABS {
        // A legacy catalog the server no longer has falls back to the base's.
        if !result[tab]["catalog"]["id"].as_str().is_some_and(known) {
            result[tab]["catalog"] = release[tab]["catalog"].clone();
        }
        let source = &input[tab];
        for &(key, on_off) in DRAW_OPTIONS {
            let value = &source[key];
            if on_off {
                if let Some(v) = valid_string(value, &["on", "off"]) {
                    result[tab][key] = json!(v);
                }
            } else {
                match key {
                    "placement" => {
                        if let Some(v) = valid_string(value, &PLACEMENT_MODES) {
                            result[tab][key] = json!(v);
                        }
                    }
                    "route" => {
                        if let Some(v) = valid_string(value, &DRAW_ROUTES) {
                            result[tab][key] = json!(v);
                        }
                    }
                    "canvas_aspect" => {
                        if let Some(v) = text(value).filter(|v| {
                            *v == "image" || inku_score::validate_canvas_format_id(v).is_ok()
                        }) {
                            result[tab][key] = json!(v);
                        }
                    }
                    "catalog" => {
                        let id = text(&value["id"]).filter(|id| {
                            *id == "auto"
                                || color_ids
                                    .as_array()
                                    .is_none_or(|ids| ids.iter().any(|v| v.as_str() == Some(id)))
                        });
                        let mode = valid_string(&value["mode"], &OPTION_CATALOG_MODES);
                        if let (Some(id), Some(mode)) = (id, mode) {
                            result[tab][key] = json!({"id":id,"mode":mode});
                        }
                    }
                    "models" => {
                        let model = if image_tab(tab) { "vision" } else { "stage1" };
                        if let Some(v) = model_ref(&value[model], user, image_tab(tab), &providers)
                        {
                            result[tab][key][model] = json!(v);
                        }
                        if !image_tab(tab) {
                            result[tab][key]["stage2"] = result[tab][key]["stage1"].clone();
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    result
}

/// Combine recorded values with the specified tab's defaults without changing them.
#[must_use]
pub fn options_for_tab(record: &Value, tab: &str, defaults: &Value) -> Option<Value> {
    options_for_recorded(&options_of_work(record), tab, defaults)
}

/// The same as [`options_for_tab`], from options already read with
/// [`options_of_work`] (what the history API returns as `draw_options`).
///
/// Lifting the stroke limit (`wild`) is never taken from the work: the next
/// drawing always uses the tab's default, so opening a work does not change it
/// (2026-11-18 author's ruling). The recorded value is only shown with the work.
/// The process words (`kotei`) follow the same rule (P9, 2026-12-06): no input
/// panel shows them, so a work that never recorded them must not turn the
/// tab's default off. A child of a work takes the work's record on the host,
/// not through this selection.
#[must_use]
pub fn options_for_recorded(work: &Value, tab: &str, defaults: &Value) -> Option<Value> {
    if !TABS.contains(&tab) {
        return None;
    }
    let defaults = if defaults.get(tab).is_some() {
        &defaults[tab]
    } else {
        defaults
    };
    let mut result = Map::new();
    for &(key, on_off) in DRAW_OPTIONS {
        if key == "placement" {
            result.insert(
                key.into(),
                json!(valid_string(&defaults[key], &PLACEMENT_MODES).unwrap_or("words")),
            );
            continue;
        }
        if key == "wild" || key == "kotei" {
            let default = valid_string(&defaults[key], &["on", "off"]).unwrap_or("off");
            result.insert(key.into(), json!(default));
            continue;
        }
        let value = &work[key];
        let mut selected = if value.is_null() {
            if on_off {
                json!("off")
            } else {
                defaults[key].clone()
            }
        } else {
            value.clone()
        };
        if key == "catalog" || key == "models" {
            let names: &[&str] = if key == "catalog" {
                &["id", "mode"]
            } else if image_tab(tab) {
                &["vision"]
            } else {
                &["stage1", "stage2"]
            };
            let mut fields = Map::new();
            for name in names {
                let v = selected
                    .get(*name)
                    .filter(|v| !v.is_null())
                    .unwrap_or(&defaults[key][*name]);
                fields.insert((*name).into(), v.clone());
            }
            selected = Value::Object(fields);
        }
        if key == "catalog" && selected["mode"] == "random" {
            selected["mode"] = json!("fixed");
        }
        result.insert(key.into(), selected);
    }
    Some(Value::Object(result))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model_catalog::model_catalog_json;

    fn call(mut request: Value) -> Value {
        request["schema"] = json!("inku.model-catalog-request.v1");
        serde_json::from_slice(&model_catalog_json(&serde_json::to_vec(&request).unwrap())).unwrap()
    }

    #[test]
    fn all_registered_options_distinguish_recorded_missing_and_tab_defaults() {
        let record = json!({"draw_route":"stages", "sketch_requested":"1", "composition_requested":"0", "kotei_requested":"1",
            "render_wild":"1", "render_color_catalog_id":"ink", "catalog_mode":"random", "render_canvas_aspect_id":"a4",
            "stage1_model":"first", "stage2_model":"second"});
        let expected = json!({"route":"stages", "sketch":"on", "composition":"off", "kotei":"on", "wild":"on",
            "catalog":{"id":"ink","mode":"random"}, "canvas_aspect":"a4", "models":{"stage1":"first","stage2":"second"}});
        let defaults = call(json!({"action":"default_draw_defaults"}))["draw_defaults"].clone();
        let actual = call(json!({"action":"options_of_work","record":record}));
        let missing = call(json!({"action":"options_of_work","record":{}}));
        let adopted = call(
            json!({"action":"options_for_tab","record":{},"tab":"describe","defaults":defaults}),
        );
        let present = call(
            json!({"action":"options_for_tab","record":record,"tab":"describe","defaults":defaults}),
        );
        assert_eq!(
            actual["options"].as_object().unwrap().len(),
            DRAW_OPTIONS.len()
        );
        for &(key, on_off) in DRAW_OPTIONS {
            if key == "placement" {
                assert!(actual["options"][key].is_null());
                assert_eq!(present["options"][key], "words");
                continue;
            }
            assert!(!expected[key].is_null(), "test fixture missing {key}");
            assert_eq!(actual["options"][key], expected[key], "{key}");
            assert!(missing["options"][key].is_null(), "{key}");
            assert_eq!(
                adopted["options"][key],
                if key == "wild" || key == "kotei" {
                    defaults["describe"][key].clone()
                } else if on_off {
                    json!("off")
                } else {
                    defaults["describe"][key].clone()
                },
                "{key}"
            );
            assert_eq!(
                present["options"][key],
                if key == "catalog" {
                    json!({"id":"ink","mode":"fixed"})
                } else if key == "wild" || key == "kotei" {
                    defaults["describe"][key].clone()
                } else {
                    expected[key].clone()
                },
                "{key}"
            );
        }
        let image = json!({"image_ddl":"image", "stage1_model":"vision-model", "catalog_id":"ink", "catalog_mode":"fixed", "render_canvas_aspect":"wide"});
        assert_eq!(
            options_of_work(&image)["models"],
            json!({"vision":"vision-model"})
        );
        assert_eq!(
            options_for_tab(&image, "batch_image", &defaults).unwrap()["models"],
            json!({"vision":"vision-model"})
        );
        assert_eq!(options_of_work(&image)["canvas_aspect"], "wide");
        assert_eq!(
            options_of_work(&image)["catalog"],
            json!({"id":"ink","mode":"fixed"})
        );
        let partial = options_for_tab(
            &json!({"stage1_model":"kept", "catalog_id":"ink"}),
            "describe",
            &defaults,
        )
        .unwrap();
        assert_eq!(partial["models"]["stage1"], "kept");
        assert_eq!(
            partial["models"]["stage2"],
            defaults["describe"]["models"]["stage2"]
        );
        assert_eq!(partial["catalog"]["id"], "ink");
        assert_eq!(
            partial["catalog"]["mode"],
            defaults["describe"]["catalog"]["mode"]
        );
        assert_eq!(
            call(json!({"action":"options_for_tab","tab":"unknown"}))["reason"],
            "invalid_tab"
        );
    }

    /// I-730: a requested automatic choice that fell back to the default is
    /// marked; nothing else is, and drawing the work again does not take it.
    #[test]
    fn an_automatic_choice_that_fell_back_is_marked() {
        let defaults = release_draw_defaults();
        let row = |mode: &str, resolved: Option<&str>| {
            let mut row = json!({"catalog_id":"default", "catalog_mode":mode});
            if let Some(resolved) = resolved {
                row["resolved_catalog_mode"] = json!(resolved);
            }
            row
        };
        let fell_back = options_of_work(&row("auto", Some("auto_fallback_default")));
        assert_eq!(
            fell_back["catalog"],
            json!({"id":"default","mode":"auto","fallback":true})
        );
        let mut image = row("auto", Some("auto_fallback_default"));
        image["image_ddl"] = json!("image");
        assert_eq!(options_of_work(&image)["catalog"]["fallback"], true);
        for (mode, resolved) in [
            ("auto", None),
            ("auto", Some("auto_selected")),
            ("auto", Some("default")),
            ("fixed", Some("auto_fallback_default")),
            ("random", Some("auto_fallback_default")),
        ] {
            let options = options_of_work(&row(mode, resolved));
            assert!(
                options["catalog"].get("fallback").is_none(),
                "{mode} {resolved:?}"
            );
        }
        assert!(
            options_of_work(&json!({"resolved_catalog_mode":"auto_fallback_default"}))["catalog"]
                .is_null()
        );
        for tab in ["describe", "image"] {
            let next = options_for_recorded(&fell_back, tab, &defaults).unwrap();
            assert_eq!(
                next["catalog"],
                json!({"id":"default","mode":"auto"}),
                "{tab}"
            );
        }
    }

    /// P9 (2026-12-06): opening a work never changes the next work's process
    /// words; an unrecorded work does not turn a tab's "on" off.
    #[test]
    fn opening_a_work_keeps_the_tabs_process_words() {
        let mut defaults = release_draw_defaults();
        defaults["describe"]["kotei"] = json!("on");
        for record in [
            json!({}),
            json!({"draw_route":"read_and_draw", "kotei_requested":"0"}),
        ] {
            let options = options_for_tab(&record, "describe", &defaults).unwrap();
            assert_eq!(options["kotei"], "on", "{record}");
        }
        let options = options_for_tab(
            &json!({"kotei_requested":"1"}),
            "describe",
            &release_draw_defaults(),
        )
        .unwrap();
        assert_eq!(options["kotei"], "off");
        assert_eq!(options_of_work(&json!({}))["kotei"], Value::Null);
        assert_eq!(
            options_of_work(&json!({"kotei_requested":"0"}))["kotei"],
            "off"
        );
        // A saved default without the key is read as the release's off.
        let ids = json!(["default"]);
        let old = json!({"describe":{"route":"read_and_draw","sketch":"on","composition":"on","wild":"off"}});
        assert_eq!(
            normalize_draw_defaults(&old, &Value::Null, &ids, &Value::Null)["describe"]["kotei"],
            "off"
        );
    }

    #[test]
    fn user_migration_normalization_and_update_keep_tab_defaults() {
        let legacy = json!({"stage1_model":"first", "stage2_model":"second", "vision_model":"vision", "color_catalog_id":"auto"});
        let normalized = call(
            json!({"action":"normalize_user","settings":legacy,"color_ids":["default","ink"]}),
        );
        for &tab in TABS {
            let d = &normalized["settings"]["draw_defaults"][tab];
            assert_eq!(d.as_object().unwrap().len(), DRAW_OPTIONS.len());
            assert_eq!(d["catalog"]["mode"], "auto");
            assert_eq!(
                d["models"],
                if image_tab(tab) {
                    json!({"vision":"nvidia:vision"})
                } else {
                    json!({"stage1":"nvidia:first","stage2":"nvidia:first"})
                }
            );
            assert_eq!(
                d["canvas_aspect"],
                if image_tab(tab) { "image" } else { "square" }
            );
        }
        let custom = json!({"describe":{"route":"stages", "sketch":"bad", "composition":"on", "wild":"on", "catalog":{"id":"ink","mode":"fixed"}, "canvas_aspect":"a4", "models":{"stage1":"openai:custom", "stage2":""}}, "image":{"canvas_aspect":"not-a-format"}});
        let clean = call(
            json!({"action":"normalize_draw_defaults","draw_defaults":custom,"color_ids":["default","ink"]}),
        );
        let d = &clean["draw_defaults"]["describe"];
        assert_eq!(d["route"], "stages");
        assert_eq!(d["sketch"], "on");
        assert_eq!(d["composition"], "on");
        assert_eq!(d["catalog"]["id"], "ink");
        assert_eq!(d["canvas_aspect"], "a4");
        assert_eq!(d["models"]["stage1"], "openai:custom");
        assert_eq!(d["models"]["stage2"], "openai:custom");
        assert_eq!(clean["draw_defaults"]["image"]["canvas_aspect"], "image");
        let updated = call(
            json!({"action":"update_user","settings":normalized["settings"],"color_ids":["default","ink"],"patch":{"draw_defaults":clean["draw_defaults"]}}),
        );
        assert_eq!(updated["settings"]["draw_defaults"], clean["draw_defaults"]);
    }

    #[test]
    fn the_release_file_names_every_option_for_every_tab() {
        let release = release_defaults();
        assert_eq!(release["schema"], "inku.release-draw-defaults.v1");
        assert!(release["reviewed_for_version"].is_string());
        let tabs = release["tabs"].as_object().unwrap();
        assert_eq!(tabs.len(), TABS.len());
        for &tab in TABS {
            let options = tabs[tab].as_object().unwrap();
            let keys: Vec<&str> = options.keys().map(String::as_str).collect();
            for &(key, _) in DRAW_OPTIONS {
                assert!(keys.contains(&key), "{tab} lacks {key}");
            }
            assert_eq!(
                options.len(),
                DRAW_OPTIONS.len(),
                "{tab} has an unknown key"
            );
        }
        // The file survives the core's own validation unchanged.
        let ids = json!(["default"]);
        assert_eq!(
            normalize_draw_defaults(&release_draw_defaults(), &Value::Null, &ids, &Value::Null),
            release_draw_defaults()
        );
    }

    /// Author 12-08: a release default that moves to another provider does not
    /// move an existing user. A legacy model without its provider is still
    /// qualified with nvidia.
    #[test]
    fn a_legacy_model_without_a_provider_stays_on_nvidia() {
        assert!(
            release_draw_defaults()["describe"]["models"]["stage1"]
                .as_str()
                .is_some_and(|m| !m.starts_with("nvidia:"))
        );
        let normalized = call(json!({"action":"normalize_user",
            "settings":{"stage1_model":"first","vision_model":"vision"},"color_ids":["default"]}));
        let d = &normalized["settings"]["draw_defaults"];
        assert_eq!(
            d["describe"]["models"],
            json!({"stage1":"nvidia:first","stage2":"nvidia:first"})
        );
        assert_eq!(d["image"]["models"], json!({"vision":"nvidia:vision"}));
    }

    /// Author 12-29: only a saved drawing setting keeps the old defaults. Any
    /// other saved setting leaves the release's defaults in effect.
    #[test]
    fn saving_an_unrelated_setting_keeps_the_release_defaults() {
        let ids = json!(["default", "ink"]);
        let release = release_draw_defaults();
        for (key, value) in [
            ("okugaki_provider", json!("openai")),
            ("okugaki_model", json!("gpt-4")),
            ("model_inspection_selected_models", json!(["a"])),
            ("instruction_caption_visible", json!(false)),
            ("instruction_caption_writing_mode", json!("vertical")),
            ("instruction_caption_position", json!("right")),
            ("ui_text_size", json!(2)),
            ("sketch_open", json!(false)),
            ("generation_info_follows_selection", json!(false)),
            ("generation_info_token_detail", json!(true)),
            ("composition_open", json!(true)),
            ("auto_title", json!(true)),
        ] {
            let mut patch = json!({});
            patch[key] = value.clone();
            let stored = call(
                json!({"action":"update_user","settings":{},"patch":patch,"color_ids":ids}),
            )["settings"]
                .clone();
            assert_eq!(stored[key], value, "{key}");
            let read = call(json!({"action":"normalize_user","settings":stored,"color_ids":ids}));
            assert_eq!(read["settings"]["draw_defaults"], release, "{key}");
            // A first, partial save of the drawing defaults is filled from the release.
            let saved = call(
                json!({"action":"update_user","settings":stored,"color_ids":ids,
                "patch":{"draw_defaults":{"describe":{"wild":"on"}}}}),
            )["settings"]
                .clone();
            let mut expected = release.clone();
            expected["describe"]["wild"] = json!("on");
            assert_eq!(saved["draw_defaults"], expected, "{key}");
            let read = call(json!({"action":"normalize_user","settings":saved,"color_ids":ids}));
            assert_eq!(read["settings"]["draw_defaults"], expected, "{key}");
        }
    }

    /// A blank or null drawing setting is the same as none.
    #[test]
    fn a_blank_drawing_setting_is_not_a_saved_one() {
        for key in LEGACY_DRAW_KEYS.iter().chain(&["draw_defaults"]) {
            for blank in [json!(""), json!("  "), Value::Null] {
                let mut user = json!({"ui_text_size":2});
                user[*key] = blank;
                assert_eq!(
                    default_draw_defaults(&user, &Value::Null),
                    release_draw_defaults(),
                    "{user}"
                );
            }
        }
    }

    /// Each saved drawing setting keeps the v2.15.454 defaults for the rest,
    /// also after another setting is saved.
    #[test]
    fn a_saved_drawing_setting_keeps_the_old_defaults() {
        let ids = json!(["default", "ink"]);
        for (key, value) in [
            ("stage1_provider", "nvidia"),
            ("stage1_model", "google/gemma-4-31b-it"),
            ("stage2_provider", "nvidia"),
            ("stage2_model", "google/gemma-4-31b-it"),
            ("vision_provider", "nvidia"),
            ("vision_model", "meta/llama-3.2-90b-vision-instruct"),
            ("color_catalog_id", "default"),
        ] {
            let mut user = json!({});
            user[key] = json!(value);
            assert_eq!(
                default_draw_defaults(&user, &Value::Null),
                legacy_draw_defaults(),
                "{key}"
            );
        }
        for patch in [
            json!({"stage1_provider":"openai","stage1_model":"chosen"}),
            json!({"vision_provider":"openai","vision_model":"seen"}),
            json!({"color_catalog_id":"ink"}),
        ] {
            let mut expected = legacy_draw_defaults();
            for &tab in TABS {
                if patch.get("color_catalog_id").is_some() {
                    expected[tab]["catalog"] = json!({"id":"ink","mode":"fixed"});
                } else if image_tab(tab) && patch.get("vision_model").is_some() {
                    expected[tab]["models"] = json!({"vision":"openai:seen"});
                } else if !image_tab(tab) && patch.get("stage1_model").is_some() {
                    expected[tab]["models"] =
                        json!({"stage1":"openai:chosen","stage2":"openai:chosen"});
                }
            }
            let mut stored = json!({});
            for step in [&patch, &json!({"ui_text_size":2})] {
                stored = call(
                    json!({"action":"update_user","settings":stored,"patch":step,"color_ids":ids}),
                )["settings"]
                    .clone();
                let read =
                    call(json!({"action":"normalize_user","settings":stored,"color_ids":ids}));
                assert_eq!(read["settings"]["draw_defaults"], expected, "{stored}");
            }
        }
        // Saved drawing defaults stay as saved; what they lack is read as before.
        let mut partial = legacy_draw_defaults();
        partial["describe"]
            .as_object_mut()
            .unwrap()
            .remove("models");
        let read = call(json!({"action":"normalize_user","color_ids":ids,
            "settings":{"ui_text_size":2,"draw_defaults":partial}}));
        assert_eq!(read["settings"]["draw_defaults"], legacy_draw_defaults());
    }

    #[test]
    fn a_new_user_gets_the_release_and_a_saved_choice_is_kept() {
        let ids = json!(["default", "ink"]);
        let new_user = call(json!({"action":"normalize_user","settings":{},"color_ids":ids}));
        assert_eq!(
            new_user["settings"]["draw_defaults"],
            release_draw_defaults()
        );
        // Older builds stored the filled values on any save; those are not choices.
        let legacy = release_legacy_settings();
        let filled = call(json!({"action":"normalize_user","settings":legacy,"color_ids":ids}));
        assert_eq!(filled["settings"]["draw_defaults"], legacy_draw_defaults());
        let chose = call(
            json!({"action":"normalize_user","settings":{"stage1_provider":"openai","stage1_model":"chosen","color_catalog_id":"ink"},"color_ids":ids}),
        );
        let d = &chose["settings"]["draw_defaults"];
        for &tab in TABS {
            assert_eq!(
                d[tab]["catalog"],
                json!({"id":"ink","mode":"fixed"}),
                "{tab}"
            );
            if image_tab(tab) {
                assert_eq!(
                    d[tab]["models"],
                    legacy_draw_defaults()[tab]["models"],
                    "{tab}"
                );
            } else {
                assert_eq!(
                    d[tab]["models"],
                    json!({"stage1":"openai:chosen","stage2":"openai:chosen"}),
                    "{tab}"
                );
            }
            assert_eq!(
                d[tab]["sketch"],
                legacy_draw_defaults()[tab]["sketch"],
                "{tab}"
            );
        }
        let retired = call(
            json!({"action":"normalize_user","settings":{"color_catalog_id":"retired"},"color_ids":ids}),
        );
        assert_eq!(retired["settings"]["draw_defaults"], legacy_draw_defaults());
    }

    #[test]
    fn saving_one_setting_stores_no_defaults_and_a_partial_patch_keeps_the_rest() {
        let ids = json!(["default", "ink"]);
        let saved = call(
            json!({"action":"update_user","settings":{},"patch":{"ui_text_size":2},"color_ids":ids}),
        );
        let stored = saved["settings"].as_object().unwrap();
        assert!(!stored.contains_key("draw_defaults"));
        for key in [
            "stage1_model",
            "stage2_model",
            "vision_model",
            "color_catalog_id",
        ] {
            assert!(!stored.contains_key(key), "{key}");
        }
        assert_eq!(stored["ui_text_size"], 2);
        let mut defaults = release_draw_defaults();
        defaults["describe"]["wild"] = json!("on");
        let first = call(
            json!({"action":"update_user","settings":{},"patch":{"draw_defaults":defaults},"color_ids":ids}),
        );
        assert_eq!(first["settings"]["draw_defaults"]["describe"]["wild"], "on");
        let partial = call(
            json!({"action":"update_user","settings":first["settings"],"patch":{"draw_defaults":{"batch_text":{"composition":"on"}}},"color_ids":ids}),
        );
        let d = &partial["settings"]["draw_defaults"];
        assert_eq!(d["describe"]["wild"], "on");
        assert_eq!(d["batch_text"]["composition"], "on");
        assert_eq!(
            d["batch_text"]["wild"],
            release_draw_defaults()["batch_text"]["wild"]
        );
        let model = call(
            json!({"action":"update_user","settings":{},"patch":{"stage1_provider":"openai","stage1_model":"chosen"},"color_ids":ids}),
        );
        assert_eq!(model["settings"]["stage1_model"], "chosen");
        assert_eq!(model["settings"]["stage2_model"], "chosen");
        assert!(model["settings"].get("vision_model").is_none());
    }

    #[test]
    fn the_placement_a_context_recorded_is_read_in_one_place() {
        let context = |value: Value| json!({"config":{"description_ddl":{"placement":value}}});
        assert_eq!(placement_of_context(&context(json!("words"))), "words");
        assert_eq!(placement_of_context(&context(json!("numbers"))), "numbers");
        for other in [json!("both"), json!(""), json!(1), json!(null)] {
            assert!(placement_of_context(&context(other)).is_null());
        }
        assert!(placement_of_context(&json!({"config":{}})).is_null());
        assert!(placement_of_context(&Value::Null).is_null());
        // The saved row's draw options take it from the snapshot's config.
        let record = json!({"draw_route":"read_and_draw","placement":
            placement_of_context(&context(json!("numbers")))});
        assert_eq!(options_of_work(&record)["placement"], "numbers");
    }

    #[test]
    fn placement_is_a_tab_preference_and_only_explicit_work_facts_are_visible() {
        for user in [Value::Null, json!({"stage1_model":"old"})] {
            let d = normalize_draw_defaults(
                &json!({"describe":{"placement":"numbers"}}),
                &user,
                &Value::Null,
                &Value::Null,
            );
            assert_eq!(d["batch_text"]["placement"], "words");
            let record = json!({"draw_route":"read_and_draw","placement":"words"});
            assert_eq!(options_of_work(&record)["placement"], "words");
            assert_eq!(
                options_for_tab(&record, "describe", &d).unwrap()["placement"],
                "numbers"
            );
            assert_eq!(
                options_for_tab(&record, "describe", &json!({})).unwrap()["placement"],
                "words"
            );
        }
        assert!(options_of_work(&json!({"draw_route":"read_and_draw"}))["placement"].is_null());
    }

    #[test]
    fn wild_always_comes_from_the_tab_default_not_the_work() {
        let mut defaults = release_draw_defaults();
        for (recorded, default) in [("1", "off"), ("0", "on"), ("1", "on")] {
            defaults["describe"]["wild"] = json!(default);
            let record = json!({"render_wild": recorded, "sketch_requested": "1"});
            let options = options_for_tab(&record, "describe", &defaults).unwrap();
            assert_eq!(options["wild"], default, "recorded {recorded}");
            assert_eq!(
                options["sketch"], "on",
                "other on/off choices still come from the work"
            );
        }
        let unknown = options_for_recorded(&json!({}), "describe", &json!({})).unwrap();
        assert_eq!(unknown["wild"], "off");
    }

    #[test]
    fn recorded_options_adopt_as_the_raw_record_does() {
        let record = json!({"draw_route":"stages", "sketch_requested":"0", "render_wild":"1", "catalog_id":"ink", "catalog_mode":"auto"});
        let defaults = release_draw_defaults();
        for &tab in TABS {
            assert_eq!(
                options_for_recorded(&options_of_work(&record), tab, &defaults),
                options_for_tab(&record, tab, &defaults),
                "{tab}"
            );
        }
        let answer = call(
            json!({"action":"options_for_recorded","options":options_of_work(&record),"tab":"describe","defaults":defaults}),
        );
        assert_eq!(answer["options"]["route"], "stages");
        assert_eq!(answer["options"]["composition"], "off");
        assert_eq!(
            call(json!({"action":"options_for_recorded","tab":"nope"}))["reason"],
            "invalid_tab"
        );
    }

    #[test]
    fn models_are_qualified_and_unresolvable_names_fall_back() {
        let user = json!({"stage1_provider":"openai","stage1_model":"same", "vision_provider":"gemini", "vision_model":"same"});
        let defaults = default_draw_defaults(&user, &Value::Null);
        assert_eq!(
            defaults["describe"]["models"],
            json!({"stage1":"openai:same","stage2":"openai:same"})
        );
        assert_eq!(defaults["image"]["models"], json!({"vision":"gemini:same"}));
        let input = json!({"describe":{"models":{"stage1":"same", "stage2":"gemini:other"}}, "image":{"models":{"vision":"unresolvable-model"}}, "batch_text":{"models":{"stage1":"ollama:chosen","stage2":"broken"}}});
        let normalized = normalize_draw_defaults(&input, &user, &Value::Null, &Value::Null);
        assert_eq!(
            normalized["describe"]["models"],
            json!({"stage1":"openai:same","stage2":"openai:same"})
        );
        assert_eq!(
            normalized["image"]["models"],
            json!({"vision":"gemini:same"})
        );
        assert_eq!(
            normalized["batch_text"]["models"],
            json!({"stage1":"ollama:chosen","stage2":"ollama:chosen"})
        );
    }

    /// Found on the macOS host (2026-11-05): a tab's model on a provider
    /// only the host knows fell back to the legacy setting's model.
    #[test]
    fn a_host_provider_keeps_its_tab_default() {
        let settings = json!({"stage1_provider":"custom-a","stage1_model":"model-a",
            "vision_provider":"custom-c","vision_model":"model-c"});
        let patch = json!({"draw_defaults":{
            "describe":{"models":{"stage1":"custom-a:model-a","stage2":"custom-a:model-a"}},
            "batch_text":{"models":{"stage1":"custom-b:model-b","stage2":"custom-b:model-b"}},
            "image":{"models":{"vision":"custom-c:model-c"}}}});
        let request = |providers: Value| {
            call(
                json!({"action":"update_user","settings":settings,"patch":patch,
                "color_ids":["default"],"providers":providers}),
            )["settings"]["draw_defaults"]
                .clone()
        };
        // Without the host's providers: what the probe saw.
        assert_eq!(
            request(Value::Null)["batch_text"]["models"]["stage1"],
            "custom-a:model-a"
        );
        let host = json!({"custom-a":{"models":[{"id":"model-a"}]},
            "custom-b":{"models":[{"id":"model-b"}]},"custom-c":{}});
        let kept = request(host.clone());
        assert_eq!(
            kept["batch_text"]["models"],
            json!({"stage1":"custom-b:model-b","stage2":"custom-b:model-b"})
        );
        assert_eq!(
            kept["describe"]["models"],
            json!({"stage1":"custom-a:model-a","stage2":"custom-a:model-a"})
        );
        assert_eq!(
            kept["image"]["models"],
            json!({"vision":"custom-c:model-c"})
        );
        // Reading the stored value back keeps it too; a bare model the host's
        // provider alone lists is qualified with it.
        let stored = json!({"draw_defaults":kept});
        let read = call(json!({"action":"normalize_user","settings":stored,
            "color_ids":["default"],"providers":host}))["settings"]["draw_defaults"]
            .clone();
        assert_eq!(read["batch_text"]["models"]["stage1"], "custom-b:model-b");
        let bare = normalize_draw_defaults(
            &json!({"batch_image":{"models":{"vision":"model-b"}}}),
            &Value::Null,
            &Value::Null,
            &host,
        );
        assert_eq!(bare["batch_image"]["models"]["vision"], "custom-b:model-b");
        // The two other actions take the same field.
        let defaults = call(json!({"action":"normalize_draw_defaults","draw_defaults":
            {"describe":{"models":{"stage1":"custom-b:model-b"}}},"providers":host}));
        assert_eq!(
            defaults["draw_defaults"]["describe"]["models"]["stage1"],
            "custom-b:model-b"
        );
        assert!(
            call(json!({"action":"default_draw_defaults","providers":host}))["draw_defaults"]
                .is_object()
        );
    }
}

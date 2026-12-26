//! Assemble a pipeline configuration from host-selected inputs.
//!
//! The host selects `kind`, `language`, `catalog` (id and fixed/auto
//! mode), decimal `render_seed`, `composition_read`, `route` and
//! `reads_images`. Optional canvas, fit and composition seed override a
//! parent's values; optional limits, plugin definitions, summaries and
//! installation overrides supply the remaining host decisions. `parent`
//! holds an optional saved `config`, `composition_seed`, and the
//! `catalog_id` and `color_map` recorded when the parent was drawn.
//! `description` is the text the work is drawn from, when it has one: a color
//! it says outright fixes that paint in `color_maps` (`description_paints`). A
//! `ddl` child in its parent's catalog keeps the parent's `recolor:` entries.
//! The answer carries `config`, `color_maps`, `catalog_id` and the initial
//! `render` template. After delivery, `render_options` completes that
//! template from the delivery's `compiler_options` and the `color_maps`,
//! optionally using the host's `render` template.
use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::description_paints::NamedPaints;
use crate::shipping_defaults::{Refused, refused};
use inku_pipeline::core_boundary::{ResolvedPaletteColorDto, ResolvedPaletteDto};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CatalogSelection {
    id: Option<String>,
    mode: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Parent {
    #[serde(default)]
    config: Option<Value>,
    #[serde(default)]
    composition_seed: Option<String>,
    #[serde(default)]
    catalog_id: Option<String>,
    #[serde(default)]
    color_map: Option<BTreeMap<String, String>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    action: String,
    kind: String,
    language: String,
    #[serde(default)]
    canvas_format_id: Option<String>,
    catalog: CatalogSelection,
    render_seed: String,
    #[serde(default)]
    composition_seed: Option<String>,
    #[serde(default)]
    canvas_fit: Option<String>,
    composition_read: bool,
    #[serde(default)]
    limits: Option<Map<String, Value>>,
    #[serde(default)]
    definitions: Vec<Value>,
    #[serde(default)]
    macro_summaries: Vec<String>,
    route: String,
    reads_images: bool,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    kotei: bool,
    #[serde(default)]
    placement: Option<inku_pipeline::machine::PlacementMode>,
    #[serde(default)]
    parent: Option<Parent>,
    #[serde(default)]
    overrides: Option<Map<String, Value>>,
}

fn invalid(reason: impl Into<String>) -> Refused {
    refused("invalid", reason)
}

fn seed(value: &str, field: &str) -> Result<String, Refused> {
    value
        .parse::<u64>()
        .map(|n| n.to_string())
        .map_err(|_| invalid(field))
}

fn call(action: &str, mut input: Map<String, Value>) -> Result<Value, Refused> {
    input.insert("action".into(), json!(action));
    crate::shipping_defaults::answer(action, &input).expect("known shared action")
}

fn palette(
    catalog: &Value,
    seed: &str,
    background: &Value,
    language: &str,
    paints: bool,
) -> Result<Value, Refused> {
    let map: BTreeMap<String, String> = serde_json::from_value(catalog["render_color_map"].clone())
        .map_err(|_| invalid("catalog map"))?;
    let bg: inku_score::Color =
        serde_json::from_value(background.clone()).map_err(|_| invalid("background"))?;
    let number = seed.parse::<i128>().map_err(|_| invalid("render_seed"))?;
    let id = catalog["id"]
        .as_str()
        .ok_or_else(|| invalid("catalog id"))?;
    let context = inku_render::palette::work_palette_context(&map, Some(number), Some(id), bg)
        .map_err(|_| invalid("palette"))?;
    let dto = |color: inku_score::ResolvedPaletteColor| ResolvedPaletteColorDto {
        abstract_color: color.abstract_color(),
        concrete_rgb: color.concrete_rgb(),
        oklch_lightness: color.oklch_lightness(),
    };
    let observations = context.observations().map(|colors| colors.map(dto));
    let names = if paints {
        let entries = catalog["palette"]
            .as_array()
            .ok_or_else(|| invalid("catalog palette"))?;
        Some(
            observations
                .as_ref()
                .ok_or_else(|| invalid("palette observations"))?
                .iter()
                .map(|color| {
                    let [r, g, b] = color.concrete_rgb;
                    let hex = format!("#{r:02x}{g:02x}{b:02x}");
                    entries
                        .iter()
                        .rev()
                        .find(|entry| {
                            entry["code"]
                                .as_str()
                                .is_some_and(|code| code.eq_ignore_ascii_case(&hex))
                        })
                        .and_then(|entry| {
                            let key = if language == "ja" { "name_ja" } else { "name" };
                            entry[key]
                                .as_str()
                                .filter(|name| !name.is_empty())
                                .or_else(|| entry["name"].as_str())
                        })
                        .map(str::to_owned)
                })
                .collect(),
        )
    } else {
        None
    };
    serde_json::to_value(ResolvedPaletteDto {
        background: dto(context.background()),
        black: dto(context.black()),
        white: dto(context.white()),
        observations,
        paints: names,
    })
    .map_err(|_| invalid("palette"))
}

/// The `recolor:` entries of the work's color map in one catalog.
///
/// A child that draws its parent's instructions in the parent's catalog keeps
/// the entries the parent was drawn with, whether a word of its description or
/// a changed color arrangement made them, and gains none. Any other work with
/// a description takes the paints its words fix. An image has no words: its
/// note says where it came from.
fn recolors(
    request: &Request,
    saved: Option<&Value>,
    named: Option<&NamedPaints>,
    catalog_id: &str,
) -> BTreeMap<String, String> {
    if request.kind == "ddl"
        && let Some(parent) = &request.parent
        && parent.catalog_id.as_deref() == Some(catalog_id)
    {
        return parent
            .color_map
            .iter()
            .flatten()
            .filter(|(key, _)| key.starts_with("recolor:"))
            .map(|(key, paint)| (key.clone(), paint.clone()))
            .collect();
    }
    let from_image =
        request.kind == "ddl" && saved.is_some_and(|config| !config["image"].is_null());
    match named {
        Some(named) if request.kind != "image" && !from_image => named.recolors(catalog_id),
        _ => BTreeMap::new(),
    }
}

fn manifest(request: Request) -> Result<Value, Refused> {
    if request.action != "pipeline_manifest" {
        return Err(invalid("action"));
    }
    if !["description", "ddl", "image"].contains(&request.kind.as_str()) {
        return Err(invalid("kind"));
    }
    if !["ja", "en"].contains(&request.language.as_str()) {
        return Err(invalid("language"));
    }
    if !["stages", "read_and_draw"].contains(&request.route.as_str()) {
        return Err(invalid("route"));
    }
    if !["fixed", "auto"].contains(&request.catalog.mode.as_str()) {
        return Err(invalid("catalog.mode"));
    }
    if request
        .canvas_fit
        .as_deref()
        .is_some_and(|fit| !["contain", "none"].contains(&fit))
    {
        return Err(invalid("canvas_fit"));
    }
    let render_seed = seed(&request.render_seed, "render_seed")?;
    let composition_seed = request
        .composition_seed
        .as_ref()
        .or_else(|| {
            request
                .parent
                .as_ref()
                .and_then(|p| p.composition_seed.as_ref())
        })
        .map(|s| seed(s, "composition_seed"))
        .transpose()?;
    let defaults = call(
        "pipeline_defaults",
        Map::from_iter([("overrides".into(), json!(request.overrides))]),
    )?;
    let saved = request.parent.as_ref().and_then(|p| p.config.as_ref());
    if saved.is_some_and(|c| !c.is_object()) {
        return Err(invalid("parent.config"));
    }
    let mut config = if let Some(saved) = saved {
        saved.clone()
    } else {
        let mut maximum = defaults["limits"]["structural"]
            .as_object()
            .ok_or_else(|| invalid("structural defaults"))?
            .clone();
        let values = &defaults["limits"]["defaults"];
        for (budget, field) in defaults["limits"]["budget_mapping"]
            .as_object()
            .ok_or_else(|| invalid("budget mapping"))?
        {
            let name = field.as_str().ok_or_else(|| invalid("budget mapping"))?;
            let value = request
                .limits
                .as_ref()
                .and_then(|m| m.get(name))
                .unwrap_or(&values[name]);
            if value.as_u64().is_none_or(|n| n == 0) {
                return Err(invalid(format!("limits.{name}")));
            }
            maximum.insert(budget.clone(), value.clone());
        }
        let budget = json!({"maximum": maximum});
        let canonical = serde_json::to_vec(&budget).map_err(|_| invalid("budget"))?;
        let digest = Sha256::digest(canonical);
        let identity = format!(
            "host-settings:{}",
            digest
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        );
        let mut config = json!({
            "envelope_limits": defaults["envelope_limits"], "language": request.language,
            "compiler": {"host":{"canvas_format_id":"square","canvas_format_registry_id":inku_score::CANVAS_FORMAT_REGISTRY_ID,
                "canvas_format_registry_digest":inku_score::canvas_format_registry_digest().map_err(|_| invalid("canvas registry"))?,
                "resolved_catalog_id":"default","catalog_mode":"default","background":"white"},
                "composition_seed":null, "macro_expansion_limits":defaults["macro_expansion_limits"],
                "error_policy":"omit_and_continue", "hard_resource_policy":{"identity":identity,"budget":budget},
                "operational_resource_budget":budget},
            "definitions":[], "macro_summaries":[], "catalogs":[], "prompt_limits":defaults["prompt_limits"],
            "composition":{"read":request.composition_read}
        });
        for stage in [
            "catalog",
            "stage1",
            "hole",
            "sketch",
            "composition",
            "laws",
            "colors",
        ] {
            config[format!("{stage}_retry")] = defaults["retry"][stage].clone();
        }
        if request.composition_read {
            config["laws"] = json!({});
            config["colors"] = json!({});
        }
        config
    };
    config["language"] = json!(request.language);
    if saved.is_none() || request.kind == "description" {
        config["definitions"] = json!(request.definitions);
        config["macro_summaries"] = json!(request.macro_summaries);
    }
    if let Some(composition) = config.get_mut("composition").and_then(Value::as_object_mut) {
        composition.insert("read".into(), json!(request.composition_read));
    }
    if request.kind == "image" && config.get("image").is_none() {
        config["image"] = json!({"review":true});
    }
    if request.kind == "description" && request.route == "read_and_draw" {
        // The host chooses the current tab even for a child. A parent config
        // also accompanies fresh Server runs and is not a source of defaults.
        let placement = request
            .placement
            .unwrap_or(inku_pipeline::machine::PlacementMode::Words);
        config["description_ddl"] =
            json!({"review":request.reads_images,"colors":true,"placement":placement});
        if request.kotei {
            config["description_ddl"]["kotei"] = json!(true);
        }
    }
    if let Some(colors) = config.get_mut("colors").and_then(Value::as_object_mut) {
        colors.insert("render_seed".into(), json!(render_seed));
    }
    let compiler = config
        .get_mut("compiler")
        .and_then(Value::as_object_mut)
        .ok_or_else(|| invalid("parent.config.compiler"))?;
    compiler.remove("stage15_variation");
    compiler.insert("composition_seed".into(), json!(composition_seed));
    let host = compiler
        .get("host")
        .and_then(Value::as_object)
        .ok_or_else(|| invalid("parent.config.compiler.host"))?
        .clone();
    let canvas_id = request
        .canvas_format_id
        .as_deref()
        .or_else(|| host.get("canvas_format_id").and_then(Value::as_str))
        .unwrap_or("square");
    inku_score::lookup_canvas_format(canvas_id)
        .map_err(|_| refused("unknown_canvas_format", canvas_id))?;
    let catalog_id = request
        .catalog
        .id
        .as_deref()
        .or_else(|| host.get("resolved_catalog_id").and_then(Value::as_str))
        .unwrap_or("default");
    let all = call("color_catalogs", Map::new())?;
    let current = all["catalogs"]
        .as_array()
        .ok_or_else(|| invalid("catalogs"))?;
    let current_catalog = current.iter().find(|catalog| catalog["id"] == catalog_id);
    let eligible_parent = request.catalog.mode == "fixed"
        && request
            .parent
            .as_ref()
            .is_some_and(|parent| parent.catalog_id.as_deref() == Some(catalog_id));
    let (selected_id, snapshot) = if current_catalog.is_some() {
        (catalog_id.to_owned(), None)
    } else if eligible_parent {
        match request
            .parent
            .as_ref()
            .and_then(|parent| parent.color_map.as_ref())
        {
            Some(map) => (
                catalog_id.to_owned(),
                Some(json!({"id":catalog_id,"render_color_map":map,"palette":[]})),
            ),
            None => ("default".to_owned(), None),
        }
    } else {
        return Err(refused("unknown_color_catalog", catalog_id));
    };
    let mut catalogs = if let Some(snapshot) = snapshot {
        vec![snapshot]
    } else {
        current.clone()
    };
    // Before any color is resolved, so the compiler's palette, the stages'
    // prompts and the drawing all read the same map.
    let named = request.description.as_deref().map(NamedPaints::read);
    for catalog in &mut catalogs {
        let id = catalog["id"].as_str().unwrap_or_default().to_owned();
        let entries = recolors(&request, saved, named.as_ref(), &id);
        if let Some(map) = catalog["render_color_map"].as_object_mut() {
            map.extend(entries.into_iter().map(|(key, paint)| (key, json!(paint))));
        }
    }
    let background = host.get("background").cloned().unwrap_or(json!("white"));
    let use_paints = config.get("colors").is_some_and(|v| !v.is_null());
    let mut resolved = BTreeMap::new();
    let mut color_maps = Map::new();
    let registry_digest =
        inku_score::canvas_format_registry_digest().map_err(|_| invalid("canvas registry"))?;
    for catalog in &catalogs {
        let id = catalog["id"]
            .as_str()
            .ok_or_else(|| invalid("catalog id"))?;
        if request.catalog.mode != "auto" && id != selected_id {
            continue;
        }
        let mut new_host = host.clone();
        new_host.insert("canvas_format_id".into(), json!(canvas_id));
        new_host.insert(
            "canvas_format_registry_id".into(),
            json!(inku_score::CANVAS_FORMAT_REGISTRY_ID),
        );
        new_host.insert(
            "canvas_format_registry_digest".into(),
            json!(registry_digest),
        );
        new_host.insert("resolved_catalog_id".into(), json!(id));
        new_host.insert(
            "catalog_mode".into(),
            json!(if id == selected_id && id == "default" {
                "default"
            } else {
                "explicit"
            }),
        );
        new_host.insert("background".into(), background.clone());
        new_host.insert(
            "palette".into(),
            palette(
                catalog,
                &render_seed,
                &background,
                &request.language,
                use_paints,
            )?,
        );
        match request.canvas_fit.as_deref() {
            Some("none") => {
                new_host.remove("canvas_fit");
            }
            Some("contain") => {
                new_host.insert("canvas_fit".into(), json!("contain"));
            }
            _ => {}
        }
        color_maps.insert(id.to_owned(), catalog["render_color_map"].clone());
        resolved.insert(id.to_owned(), Value::Object(new_host));
    }
    config["compiler"]["host"] = resolved
        .get(&selected_id)
        .ok_or_else(|| invalid("selected catalog"))?
        .clone();
    config["catalogs"] = if request.catalog.mode == "auto" {
        json!(
            catalogs
                .iter()
                .map(|catalog| {
                    let id = catalog["id"].as_str().expect("static catalog id");
                    json!({"prompt":{"catalog_id":id,"label":catalog["name"],
                "description":catalog[if request.language == "ja" {"sub_ja"} else {"sub"}]},
                "resolved":resolved[id]})
                })
                .collect::<Vec<_>>()
        )
    } else {
        json!([])
    };
    if request.catalog.mode == "auto" && request.kind == "description" {
        config["catalog_seed"] = json!(render_seed);
    } else {
        config
            .as_object_mut()
            .expect("config object")
            .remove("catalog_seed");
    }
    serde_json::from_value::<inku_pipeline::machine::PipelineConfig>(config.clone())
        .map_err(|error| invalid(format!("config: {error}")))?;
    Ok(
        json!({"outcome":"ok","config":config,"color_maps":color_maps,"catalog_id":selected_id,
        "render":{"options":{"canvas":{"width":1000,"height":1000},"svg_profile":"display"},"clip":defaults["clip"]}}),
    )
}

fn render_options(request: &Map<String, Value>) -> Result<Value, Refused> {
    let compiler = request
        .get("compiler_options")
        .and_then(Value::as_object)
        .ok_or_else(|| invalid("compiler_options"))?;
    let host = compiler
        .get("host")
        .and_then(Value::as_object)
        .ok_or_else(|| invalid("compiler_options.host"))?;
    let canvas_id = host
        .get("canvas_format_id")
        .and_then(Value::as_str)
        .ok_or_else(|| invalid("compiler_options.host.canvas_format_id"))?;
    let catalog_id = host
        .get("resolved_catalog_id")
        .and_then(Value::as_str)
        .ok_or_else(|| invalid("compiler_options.host.resolved_catalog_id"))?;
    let composition_seed = compiler
        .get("composition_seed")
        .ok_or_else(|| invalid("compiler_options.composition_seed"))?;
    let error_policy = compiler
        .get("error_policy")
        .ok_or_else(|| invalid("compiler_options.error_policy"))?;
    let color_maps = request
        .get("color_maps")
        .and_then(Value::as_object)
        .ok_or_else(|| invalid("color_maps"))?;
    let format = inku_score::lookup_canvas_format(canvas_id)
        .map_err(|_| refused("unknown_canvas_format", canvas_id))?;
    let mut render = match request.get("render") {
        Some(render) => render.clone(),
        None => {
            let defaults = call("pipeline_defaults", Map::new())?;
            json!({"options":{"canvas":{"width":1000,"height":1000},"svg_profile":"display"},
                "clip":defaults["clip"]})
        }
    };
    if !render.is_object() || render.get("clip").is_none() {
        return Err(invalid("render"));
    }
    let options = render
        .get_mut("options")
        .and_then(Value::as_object_mut)
        .ok_or_else(|| invalid("render.options"))?;
    let height = options
        .get("canvas")
        .and_then(Value::as_object)
        .and_then(|canvas| canvas.get("height"))
        .filter(|height| height.as_f64().is_some_and(f64::is_finite))
        .ok_or_else(|| invalid("render.options.canvas.height"))?
        .clone();
    let raw_width = (height.as_f64().expect("checked height") * f64::from(format.width_units)
        / f64::from(format.height_units))
    .round_ties_even();
    if !raw_width.is_finite() || raw_width < i64::MIN as f64 || raw_width >= -(i64::MIN as f64) {
        return Err(invalid("render.options.canvas.width"));
    }
    options.insert(
        "canvas".into(),
        json!({"width":raw_width as i64,"height":height}),
    );
    options.insert("catalog_id".into(), json!(catalog_id));
    options.insert("canvas_aspect_id".into(), json!(canvas_id));
    options.insert("composition_seed".into(), composition_seed.clone());
    options.insert("error_policy".into(), error_policy.clone());
    if let Some(map) = color_maps.get(catalog_id) {
        options.insert("resolved_color_map".into(), map.clone());
    }
    render["outcome"] = json!("ok");
    Ok(render)
}

pub(crate) fn answer(action: &str, request: &Map<String, Value>) -> Option<Result<Value, Refused>> {
    if action == "render_options" {
        return Some(render_options(request));
    }
    if action != "pipeline_manifest" {
        return None;
    }
    Some(
        serde_json::from_value::<Request>(Value::Object(request.clone()))
            .map_err(|error| invalid(format!("request: {error}")))
            .and_then(manifest),
    )
}

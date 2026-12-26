//! A regression driver for the description prompts (the prompt optimisation
//! plan S0a, 2026-12-08). It runs the shared machine (`step_owned`) the way the
//! Server runs it and stops at every LLM request; no model is ever called.
//!
//! ```text
//! cargo run -p inku-app-logic --example prompt_driver -- init   DIR SPEC.json
//! cargo run -p inku-app-logic --example prompt_driver -- answer DIR ANSWER.json
//! cargo run -p inku-app-logic --example prompt_driver -- feed   DIR ANSWERS.json
//! cargo run -p inku-app-logic --example prompt_driver -- status DIR
//! cargo run -p inku-app-logic --example prompt_driver -- unread SPEC.json ITEMS.jsonl
//! ```
//!
//! `init` builds the configuration as the Server's `PipelineSettings.config_for`
//! and `ProductPipelineEffects.prepare` build it for a new work (the installation
//! manifest, the limits, the plugins switched on now, then `pipeline_manifest`
//! with that parent), starts the run and advances to the first request.
//!
//! Each request is written to `DIR/requests/NNN-<tag>-a<attempt>.json` with the
//! prompt as the machine built it (system, message, response schema, images,
//! prompt_id, prompt_digest) and the action identity. `DIR/state.json` keeps the
//! snapshot and the host context between calls; `DIR/pending.json` names the
//! request waiting for its answer.
//!
//! An answer is `{"response": "<text>"}` or `{"failure": "<provider failure>"}`,
//! with an optional `"expect": "<tag>"` that must match the waiting request
//! (`feed` takes a JSON array of them and stops at the first that does not
//! match). The time a send took is always passed as 0 ms, so a retry budget is
//! decided by the attempt count alone (PLAN-REVIEW R5).
//!
//! Between requests the driver performs the host effects itself: it commits
//! the visible DDL as the Server's store would, and it draws the review picture
//! (`draw_image_review`) through `image_review_svg` and the shared resvg at the
//! size the machine asks, encoded as `tiny_skia::Pixmap::encode_png` encodes it
//! (the Server's `inku_analysis.rasterizer.svg_to_png`). The PNG is written to
//! `DIR/images/<sha256>.png`. A spec may name a `review_drawing` reference
//! instead; the driver then answers with that reference (to reproduce a saved
//! run's digest) and still writes its own PNG beside it for comparison.
//!
//! `unread` compiles each item's DDL with the spec's compiler and lists, for
//! every `unresolved_clause` hole and every `upstream_unknown` diagnostic, the
//! words the compiler could not read inside it (the same walk as
//! `inku_pipeline::hole_completion::unread_words`).
use std::fs;
use std::path::{Path, PathBuf};

use inku_ddl::{NormalizedDdlDocument, ResolvedInstructionLanguage, SourceSpan};
use inku_pipeline::image_ddl::check_image_document;
use inku_pipeline::prompts::LlmStage;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

type Failure = Box<dyn std::error::Error>;
type Outcome<T> = Result<T, Failure>;

fn fail<T>(message: impl Into<String>) -> Outcome<T> {
    Err(message.into().into())
}

fn shipping(request: Value) -> Outcome<Value> {
    let map = request
        .as_object()
        .ok_or("shipping request must be an object")?
        .clone();
    let action = map["action"].as_str().ok_or("action")?.to_owned();
    match inku_app_logic::shipping_defaults::answer(&action, &map) {
        Some(Ok(value)) => Ok(value),
        Some(Err(refused)) => fail(format!(
            "{action} refused: {} {}",
            refused.code, refused.reason
        )),
        None => fail(format!("{action} is not a shipping action")),
    }
}

fn saved_work(request: Value) -> Outcome<Value> {
    let answer: Value =
        serde_json::from_slice(&inku_app_logic::saved_work(serde_json::to_vec(&request)?))?;
    if answer["outcome"] != "ok" {
        return fail(format!("{} refused: {answer}", request["action"]));
    }
    Ok(answer)
}

fn read_json(path: &Path) -> Outcome<Value> {
    Ok(serde_json::from_slice(&fs::read(path).map_err(
        |error| format!("{}: {error}", path.display()),
    )?)?)
}

fn write_json(path: &Path, value: &Value) -> Outcome<()> {
    fs::write(path, serde_json::to_vec_pretty(value)?)?;
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The spec of one run: what the Server takes from the request and the
/// account. Every field but `description` has the Server's default.
struct Spec(Value);

impl Spec {
    fn str_or<'a>(&'a self, key: &str, default: &'a str) -> &'a str {
        self.0[key].as_str().unwrap_or(default)
    }
}

/// `PipelineSettings.config_for` for a new work, then the plugin context and
/// `pipeline_manifest` of `ProductPipelineEffects.prepare`.
fn build_config(spec: &Spec) -> Outcome<(Value, Value, Value)> {
    let language = spec.str_or("language", "ja");
    // pipeline_defaults.default_manifest: the installation template.
    let installation = shipping(json!({
        "action": "pipeline_manifest", "kind": "description", "language": "en",
        "catalog": {"id": "default", "mode": "fixed"}, "render_seed": "0",
        "composition_read": true, "route": "stages", "reads_images": false,
        "overrides": {},
    }))?;
    let mut config = installation["config"].clone();
    let render_template = installation["render"].clone();
    config["colors"] = json!({});
    config["compiler"]["composition_seed"] = Value::Null;
    config["compiler"]["hard_resource_policy"]["identity"] = json!("installation-default.v1");
    // config_for: the account's limits, as the settings normalize them.
    let limits = shipping(json!({
        "action": "normalize_limits", "mode": "round",
        "settings": spec.0.get("limits").cloned().unwrap_or(Value::Null),
    }))?["limits"]
        .clone();
    let budgets = shipping(json!({
        "action": "pipeline_manifest", "kind": "description", "language": "en",
        "catalog": {"id": "default", "mode": "fixed"}, "render_seed": "0",
        "composition_read": true, "route": "stages", "reads_images": false,
        "limits": limits,
    }))?;
    for field in ["hard_resource_policy", "operational_resource_budget"] {
        config["compiler"][field] = budgets["config"]["compiler"][field].clone();
    }
    config["language"] = json!(language);
    // macro_catalog.work_plugin_context(work_kind="new"): the installed
    // packages switched on now. The bundled Nature.leaves is added by the core
    // unless it is named as disabled.
    let packages = spec.0.get("packages").cloned().unwrap_or(json!([]));
    let disabled = spec
        .0
        .get("disabled_packages")
        .cloned()
        .unwrap_or(json!([]));
    let plugin_manifest = json!({
        "kind": "description", "language": language,
        "catalog": {"id": "default", "mode": "fixed"},
        "render_seed": config["colors"].get("render_seed").cloned().unwrap_or(json!("0")),
        "composition_read": true, "route": "stages", "reads_images": false,
        "parent": {"config": config},
    });
    let catalog = saved_work(json!({
        "action": "work_plugin_context", "work_kind": "new", "language": language,
        "packages": packages, "disabled_packages": disabled, "imported": [],
        "maximum_entries": config["prompt_limits"]["max_catalog_entries"].as_u64().unwrap_or(64),
        "manifest": plugin_manifest,
    }))?;
    config["definitions"] = catalog["definitions"].clone();
    config["macro_summaries"] = catalog["summaries"].clone();
    config["compiler"] = catalog["compiler"].clone();
    let composition_read = config["composition"]
        .get("read")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let catalog_spec = spec.0.get("catalog").cloned().unwrap_or(json!({}));
    let mode = catalog_spec["mode"].as_str().unwrap_or("fixed");
    let catalog_id = catalog_spec["id"]
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| {
            config["compiler"]["host"]["resolved_catalog_id"]
                .as_str()
                .unwrap_or("default")
                .to_owned()
        });
    let route = spec.str_or("route", "read_and_draw");
    let answer = shipping(json!({
        "action": "pipeline_manifest", "kind": "description", "language": language,
        "canvas_format_id": spec.str_or("canvas_aspect", "square"),
        "catalog": {"id": catalog_id, "mode": if mode == "auto" {"auto"} else {"fixed"}},
        "render_seed": spec.str_or("render_seed", "0"),
        "composition_seed": spec.0.get("composition_seed").cloned().unwrap_or(Value::Null),
        "canvas_fit": Value::Null,
        "composition_read": composition_read,
        "definitions": config["definitions"], "macro_summaries": config["macro_summaries"],
        "route": route,
        "reads_images": spec.0["reads_images"].as_bool().unwrap_or(false),
        "description": spec.0["description"],
        "kotei": spec.0["kotei"].as_bool().unwrap_or(false) && route == "read_and_draw",
        "parent": {"config": config, "catalog_id": Value::Null, "color_map": Value::Null},
    }))?;
    Ok((
        answer["config"].clone(),
        answer["color_maps"].clone(),
        render_template,
    ))
}

/// The Start authoring a Server description run sends (`pipeline_api.start`).
fn authoring(spec: &Spec) -> Value {
    let mut authoring = json!({
        "tag": "description",
        "description": spec.0["description"],
        "auto_catalog": spec.0["catalog"]["mode"] == "auto",
    });
    if spec.str_or("route", "read_and_draw") == "read_and_draw" {
        authoring["route"] = json!("read_and_draw");
        authoring["source_labels"] = spec.0.get("source_labels").cloned().unwrap_or(json!([]));
        if let Some(composition) = spec.0.get("composition").filter(|value| !value.is_null()) {
            authoring["composition"] = composition.clone();
        }
    }
    if let Some(sketch) = spec
        .0
        .get("sketch")
        .filter(|value| value["mode"] != "off" && !value.is_null())
    {
        authoring["sketch"] = sketch.clone();
    }
    if spec.0["auto_title"].as_bool() == Some(true) {
        authoring["auto_title"] = json!(true);
    }
    authoring
}

struct Run {
    dir: PathBuf,
    state: Value,
}

impl Run {
    fn load(dir: &Path) -> Outcome<Self> {
        Ok(Self {
            dir: dir.to_owned(),
            state: read_json(&dir.join("state.json"))?,
        })
    }

    fn save(&self) -> Outcome<()> {
        write_json(&self.dir.join("state.json"), &self.state)
    }

    fn snapshot(&self) -> &Value {
        &self.state["snapshot"]
    }

    fn action(&self) -> Option<&Value> {
        self.snapshot()
            .get("action")
            .filter(|action| !action.is_null())
    }

    /// One machine step, as `CandidateExecution._advance` sends it.
    fn step(&mut self, payload: Value) -> Outcome<Value> {
        let snapshot = self.snapshot();
        let (snapshot_bytes, execution_id, sequence) = if snapshot.is_null() {
            (Vec::new(), "new".to_owned(), 0)
        } else {
            (
                serde_json::to_vec(snapshot)?,
                snapshot["execution_id"]
                    .as_str()
                    .ok_or("execution_id")?
                    .to_owned(),
                snapshot["sequence"]
                    .as_str()
                    .ok_or("sequence")?
                    .parse::<u64>()?
                    + 1,
            )
        };
        let mut payload = payload;
        payload["version"] = json!(1);
        let envelope = json!({
            "protocol": "inku.pipeline", "version": "1.0.0", "kind": "input",
            "execution_id": execution_id, "sequence": sequence.to_string(),
            "message_id": format!("driver-{sequence}"), "payload": payload,
        });
        let output: Value = serde_json::from_slice(&inku_app_logic::step_bytes(
            &snapshot_bytes,
            &serde_json::to_vec(&envelope)?,
        ))?;
        if output["kind"] != "output" {
            return fail(format!("machine refused the step: {output}"));
        }
        let result = output["payload"]["result"].clone();
        self.state["snapshot"] = result["snapshot"].clone();
        let log = self.state["events"].as_array_mut().ok_or("events")?;
        for event in result["events"].as_array().into_iter().flatten() {
            log.push(event.clone());
        }
        Ok(result)
    }

    fn effect_result(&mut self, result: Value) -> Outcome<Value> {
        self.step(json!({"tag": "effect_result", "result": result}))
    }

    /// Perform host effects until the run waits for an LLM answer or stops.
    fn advance(&mut self) -> Outcome<()> {
        loop {
            let Some(action) = self.action().cloned() else {
                return self.stop("no_action");
            };
            let tag = action["tag"].as_str().ok_or("action tag")?.to_owned();
            if LlmStage::ALL.iter().any(|stage| stage.action_name() == tag) {
                return self.write_request(&action);
            }
            match tag.as_str() {
                "commit_visible_normalized_ddl" => {
                    let payload = &action["payload"];
                    self.effect_result(json!({
                        "tag": "visible_normalized_ddl_committed",
                        "identity": action["identity"],
                        "ddl_digest": payload["ddl_digest"],
                        "revision": payload["authority"]["next_state"]["revision"],
                        "authority_digest": payload["authority_digest"],
                    }))?;
                }
                "draw_image_review" => {
                    let drawing = self.draw_review(&action)?;
                    self.effect_result(json!({
                        "tag": "image_review_drawn",
                        "identity": action["identity"],
                        "drawing": drawing,
                    }))?;
                }
                other => return self.stop(other),
            }
        }
    }

    fn stop(&mut self, reason: &str) -> Outcome<()> {
        self.state["done"] = json!(reason);
        let _ = fs::remove_file(self.dir.join("pending.json"));
        self.save()
    }

    fn write_request(&mut self, action: &Value) -> Outcome<()> {
        let count = self.state["requests"].as_u64().unwrap_or(0) + 1;
        self.state["requests"] = json!(count);
        let tag = action["tag"].as_str().ok_or("tag")?;
        let attempt = &action["identity"]["attempt"];
        let name = format!("{count:03}-{tag}-a{attempt}.json");
        let prompt = &action["payload"]["prompt"];
        let images: Vec<Value> = prompt["images"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|image| {
                let sha = image["sha256"].as_str().unwrap_or("");
                let mut image = image.clone();
                let path = self.dir.join("images").join(format!("{sha}.png"));
                image["path"] = json!(path.exists().then(|| path.display().to_string()));
                image
            })
            .collect();
        let request = json!({
            "tag": tag, "attempt": attempt, "identity": action["identity"],
            "thinking": action.get("thinking"),
            "prompt_id": prompt["prompt_id"], "prompt_digest": prompt["prompt_digest"],
            "instruction_language": prompt["instruction_language"],
            "system": prompt["system"], "message": prompt["message"],
            "response_schema": prompt["response_schema"], "images": images,
        });
        write_json(&self.dir.join("requests").join(&name), &request)?;
        write_json(
            &self.dir.join("pending.json"),
            &json!({"request": name, "tag": tag, "attempt": attempt,
                    "prompt_id": prompt["prompt_id"], "prompt_digest": prompt["prompt_digest"]}),
        )?;
        self.state["done"] = Value::Null;
        self.save()
    }

    /// `pipeline_api._image_review` and `pipeline_images.review_drawing`.
    fn draw_review(&mut self, action: &Value) -> Outcome<Value> {
        let width = action["payload"]["width"].as_u64().ok_or("width")? as u32;
        let height = action["payload"]["height"].as_u64().ok_or("height")? as u32;
        let snapshot = self.snapshot();
        let compiler = snapshot["config"]["compiler"].clone();
        let catalog_id = compiler["host"]["resolved_catalog_id"]
            .as_str()
            .ok_or("resolved_catalog_id")?
            .to_owned();
        // PipelineSettings.render_for, then image_review_options.
        let mut render = shipping(json!({
            "action": "render_options", "compiler_options": compiler,
            "color_maps": {}, "render": self.state["context"]["render"],
        }))?;
        render.as_object_mut().ok_or("render")?.remove("outcome");
        render["options"]["resolved_color_map"] =
            self.state["context"]["color_maps"][&catalog_id].clone();
        render["options"]["render_seed"] = self.state["context"]["render_seed"].clone();
        render["options"]["wild"] = json!(false);
        render["max_svg_bytes"] = self.state["context"]["max_svg_bytes"].clone();
        let answer: Value = serde_json::from_slice(&inku_app_logic::image_review_svg_bytes(
            &serde_json::to_vec(snapshot)?,
            &serde_json::to_vec(&render)?,
        ))?;
        let svg = answer["svg"]
            .as_str()
            .ok_or_else(|| format!("no review SVG: {answer}"))?;
        if width.max(height) <= 512 {
            // inku_analysis.texture_fold folds texture runs below 512 px; the
            // review picture has never been that small.
            return fail(
                "review pictures of 512 px or less are folded by the Server; not implemented",
            );
        }
        let png = png_of(svg, width, height)?;
        let sha = hex(&Sha256::digest(&png));
        fs::write(self.dir.join("images").join(format!("{sha}.png")), &png)?;
        fs::write(self.dir.join("images").join(format!("{sha}.svg")), svg)?;
        let drawn = json!({"media_type": "image/png", "width": width, "height": height,
                           "sha256": sha, "byte_len": png.len()});
        let given = self.state["context"]["review_drawing"].clone();
        let log = self.state["drawings"].as_array_mut().ok_or("drawings")?;
        log.push(json!({"drawn": drawn, "given": given}));
        Ok(if given.is_null() { drawn } else { given })
    }
}

/// `inku_render.svg_to_png(svg, width=w, height=h)` with no fonts: the shared
/// resvg at the asked size, demultiplied and encoded as tiny-skia encodes it.
fn png_of(svg: &str, width: u32, height: u32) -> Outcome<Vec<u8>> {
    let raster = inku_svg_raster::rasterize(
        svg,
        inku_svg_raster::RasterOptions {
            target_width: Some(width),
            target_height: Some(height),
        },
    )?;
    if (raster.width, raster.height) != (width, height) {
        return fail(format!(
            "raster is {}x{}, asked {width}x{height}",
            raster.width, raster.height
        ));
    }
    let mut pixels = raster.pixels;
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let alpha = pixel[3];
        if alpha != 255 {
            let a = f64::from(alpha) / 255.0;
            for channel in &mut pixel[..3] {
                *channel = if alpha == 0 {
                    0
                } else {
                    (f64::from(*channel) / a + 0.5) as u8
                };
            }
        }
    }
    let mut data = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut data, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&pixels)?;
    }
    Ok(data)
}

fn init(dir: &Path, spec_path: &Path) -> Outcome<()> {
    let spec = Spec(read_json(spec_path)?);
    if spec.0["description"].as_str().is_none() {
        return fail("spec.description is required");
    }
    fs::create_dir_all(dir.join("requests"))?;
    fs::create_dir_all(dir.join("images"))?;
    let (config, color_maps, render) = build_config(&spec)?;
    let mib = shipping(json!({"action": "normalize_svg_limit", "mode": "round",
                              "value": spec.0.get("max_svg_mib").cloned().unwrap_or(Value::Null)}))?
        ["mib"]
        .as_u64()
        .ok_or("mib")?;
    let mut run = Run {
        dir: dir.to_owned(),
        state: json!({
            "snapshot": null, "events": [], "drawings": [], "requests": 0, "done": null,
            "context": {
                "color_maps": color_maps, "render": render,
                "render_seed": spec.str_or("render_seed", "0"),
                "max_svg_bytes": mib * 1024 * 1024,
                "review_drawing": spec.0.get("review_drawing").cloned().unwrap_or(Value::Null),
            },
        }),
    };
    write_json(&dir.join("spec.json"), &spec.0)?;
    write_json(&dir.join("config.json"), &config)?;
    let variation = spec.str_or("variation_id", "driver");
    run.step(json!({
        "tag": "start", "variation_id": variation,
        "authoring_nonce": format!("{variation}-nonce"), "config": config,
        "authority": {
            "protocol_version": "inku.variation-authority.v1", "revision": "0",
            "origin": "stage1_generated", "authority": "description_authoritative",
        },
        "authoring": authoring(&spec),
    }))?;
    run.advance()?;
    report(&run)
}

fn answer_one(run: &mut Run, answer: &Value) -> Outcome<bool> {
    let Some(action) = run.action().cloned() else {
        return fail("the run waits for no answer");
    };
    let tag = action["tag"].as_str().ok_or("tag")?;
    if let Some(expected) = answer["expect"].as_str()
        && expected != tag
    {
        return Ok(false);
    }
    let stage = LlmStage::ALL
        .into_iter()
        .find(|stage| stage.action_name() == tag)
        .ok_or_else(|| format!("{tag} is not an LLM request"))?;
    let result = if let Some(failure) = answer["failure"].as_str() {
        json!({"tag": "provider_failed", "identity": action["identity"],
               "failure": failure, "elapsed_ms": "0"})
    } else {
        let response = answer["response"]
            .as_str()
            .ok_or("an answer needs response or failure")?;
        json!({"tag": stage.result_tag(), "identity": action["identity"],
               "response": response, "elapsed_ms": "0"})
    };
    run.effect_result(result)?;
    run.advance()?;
    Ok(true)
}

fn report(run: &Run) -> Outcome<()> {
    let pending = if run.dir.join("pending.json").exists() {
        read_json(&run.dir.join("pending.json"))?
    } else {
        Value::Null
    };
    println!(
        "{}",
        json!({"done": run.state["done"], "pending": pending,
               "phase": run.snapshot().get("phase"), "requests": run.state["requests"]})
    );
    Ok(())
}

/// Every hole and upstream diagnostic of the kinds asked, with its line and
/// the unread words inside it, and the problems `check_image_document` names.
fn unread(spec_path: &Path, items_path: &Path) -> Outcome<()> {
    let spec = Spec(read_json(spec_path)?);
    let (config, _, _) = build_config(&spec)?;
    let compiler: inku_pipeline::core_boundary::CompilerOptions =
        serde_json::from_value(config["compiler"].clone())?;
    let definitions: Vec<inku_ddl::MacroDefinition> = config["definitions"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|definition| inku_ddl::MacroDefinition::from_json(&definition.to_string()))
        .collect::<Result<_, _>>()
        .map_err(|error| format!("definition: {error:?}"))?;
    for line in fs::read_to_string(items_path)?.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let item: Value = serde_json::from_str(line)?;
        let language = if item["language"] == "en" {
            ResolvedInstructionLanguage::En
        } else {
            ResolvedInstructionLanguage::Ja
        };
        let source = item["ddl"].as_str().ok_or("ddl")?;
        let out = match unread_of(source, language, &definitions, &compiler) {
            Ok(found) => json!({"key": item["key"], "found": found.0, "problems": found.1}),
            Err(error) => json!({"key": item["key"], "error": error.to_string()}),
        };
        println!("{out}");
    }
    Ok(())
}

fn line_at(source: &str, span: SourceSpan) -> String {
    let start = span.start_byte.min(source.len());
    let begin = source[..start].rfind('\n').map_or(0, |index| index + 1);
    let end = source[start..]
        .find('\n')
        .map_or(source.len(), |index| start + index);
    source[begin..end].trim().to_owned()
}

fn unread_of(
    source: &str,
    language: ResolvedInstructionLanguage,
    definitions: &[inku_ddl::MacroDefinition],
    compiler: &inku_pipeline::core_boundary::CompilerOptions,
) -> Outcome<(Vec<Value>, Value)> {
    let document = NormalizedDdlDocument::new(source, language, Vec::new())
        .map_err(|error| format!("document: {error:?}"))?;
    let check = check_image_document(&document, definitions, compiler)
        .map_err(|error| format!("check: {error:?}"))?;
    let result = inku_ddl::compile_ddl_to_score_with_resources(
        document,
        definitions,
        compiler.composition_seed().map_err(|e| format!("{e:?}"))?,
        compiler.macro_limits().map_err(|e| format!("{e:?}"))?,
        compiler
            .host
            .lowering_context()
            .map_err(|e| format!("{e:?}"))?,
        compiler.error_policy,
        compiler.hard_resource_policy.clone(),
        compiler.operational_resource_budget,
    );
    let compilation = result.compilation();
    // hole_completion::unread_words
    let words = |span: SourceSpan| -> Vec<String> {
        let Some(semantic) = &compilation.semantic_document else {
            return vec![];
        };
        let text = compilation.document.source();
        semantic
            .instruction_association
            .association
            .clause_stream
            .clauses
            .iter()
            .flat_map(|clause| &clause.atoms)
            .filter_map(|atom| match atom {
                inku_ddl::ClauseAtom::UnresolvedDiagnostic(diagnostic)
                    if !diagnostic.recognized
                        && span.start_byte <= diagnostic.span.start_byte
                        && diagnostic.span.end_byte <= span.end_byte =>
                {
                    text.get(diagnostic.span.start_byte..diagnostic.span.end_byte)
                        .map(str::to_owned)
                }
                _ => None,
            })
            .collect()
    };
    let mut found = Vec::new();
    for hole in &compilation.holes {
        found.push(
            json!({"source": "hole", "kind": hole.kind, "line": line_at(source, hole.span),
                          "unread": words(hole.allowed_span)}),
        );
    }
    for diagnostic in result.upstream_diagnostics() {
        if let Some(span) = diagnostic.span {
            found.push(json!({"source": "upstream", "kind": diagnostic.reason,
                              "line": line_at(source, span), "unread": words(span)}));
        }
    }
    Ok((found, serde_json::to_value(&check.problems)?))
}

fn main() -> Outcome<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let usage = "usage: prompt_driver init DIR SPEC | answer DIR ANSWER | feed DIR ANSWERS | status DIR | unread SPEC ITEMS";
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["init", dir, spec] => init(Path::new(dir), Path::new(spec)),
        ["answer", dir, answer] => {
            let mut run = Run::load(Path::new(dir))?;
            let answer = read_json(Path::new(answer))?;
            if !answer_one(&mut run, &answer)? {
                return fail("the waiting request is not the one the answer expects");
            }
            report(&run)
        }
        ["feed", dir, answers] => {
            let mut run = Run::load(Path::new(dir))?;
            let answers = read_json(Path::new(answers))?;
            let mut fed = 0;
            for answer in answers.as_array().ok_or("answers must be an array")? {
                if run.action().is_none() || !answer_one(&mut run, answer)? {
                    break;
                }
                fed += 1;
            }
            run.state["fed"] = json!(fed);
            run.save()?;
            report(&run)
        }
        ["status", dir] => report(&Run::load(Path::new(dir))?),
        ["unread", spec, items] => unread(Path::new(spec), Path::new(items)),
        _ => fail(usage),
    }
}

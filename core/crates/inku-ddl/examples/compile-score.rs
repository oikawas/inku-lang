//! Compile one or many declared-DDL requests from JSON stdin into serializable Score results.
//!
//! ```sh
//! scripts/rust-toolchain.sh run -p inku-ddl --example compile-score --locked --offline <<'JSON'
//! [{"source":"place one red circle at center.","language":"en","canvas":"square"}]
//! JSON
//! ```
//!
//! Each request accepts `source`, `language`, optional `canvas`, optional
//! `composition_seed`, optional `error_policy`, optional raw macro `definitions`,
//! optional `macro_locks` (`qualified_name`, `version`, `digest`), and optional
//! `resources` (`hard_policy`, `operational_budget`) for compact Score output (the
//! installation's default limits when left out). An optional `color_map` (a work's resolved color map), with optional `render_seed`
//! and `catalog_id`, lowers with that work's palette as the Server does, so a
//! color the DDL omits is resolved instead of omitted for want of a palette. A single
//! request object is accepted for convenience; the output is always an array.

use std::collections::BTreeMap;
use std::io::{self, Read};

use inku_ddl::{
    CompilerExecutionDiagnostic, MacroDefinition, MacroExpansionLimits, MacroLock,
    NormalizedDdlDocument, ResolvedInstructionLanguage, ScoreDiagnosticOwner, ScoreErrorPolicy,
    ScoreLoweringContext, ScoreLoweringDiagnostic, compile_ddl_to_score_with_resources,
};
use inku_score::{
    Color, HardResourcePolicy, OperationalResourceBudget, ResourceBudget, ResourceDemand, Seed,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

const LIMITS: MacroExpansionLimits = MacroExpansionLimits {
    max_invocations: 16,
    max_depth: 16,
    max_evaluation_steps: 1_000,
    max_nodes_per_invocation: 100,
    max_total_nodes: 500,
};

#[derive(Deserialize)]
#[serde(untagged)]
enum RequestEnvelope {
    One(Box<Request>),
    Many(Vec<Request>),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    source: String,
    language: ResolvedInstructionLanguage,
    #[serde(default = "default_canvas")]
    canvas: String,
    #[serde(default)]
    composition_seed: u64,
    #[serde(default)]
    error_policy: ScoreErrorPolicy,
    #[serde(default)]
    definitions: Vec<Value>,
    #[serde(default)]
    macro_locks: Vec<MacroLockRequest>,
    #[serde(default)]
    resources: Option<ResourceLimits>,
    #[serde(default)]
    color_map: Option<BTreeMap<String, String>>,
    // The untagged envelope buffers the request, and its buffer has no 128-bit
    // integers, so the seed (a saved work's is never negative) is read as an
    // unsigned 64-bit number and widened.
    #[serde(default)]
    render_seed: Option<u64>,
    #[serde(default)]
    catalog_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ResourceLimits {
    hard_policy: HardResourcePolicy,
    operational_budget: OperationalResourceBudget,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MacroLockRequest {
    qualified_name: String,
    version: String,
    digest: String,
}

#[derive(Serialize)]
struct Response {
    original_source: String,
    outcome: String,
    score: Option<Value>,
    diagnostics: Vec<Diagnostic>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    resource_omissions: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    failure: Option<String>,
    definition_identities: Vec<DefinitionIdentity>,
    /// The chunks the title lines name (DDL 27), over the semantic document's
    /// instructions; absent for a DDL without titles.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    chunks: Vec<Chunk>,
    /// Each semantic instruction's shape head, by its first byte, when the DDL
    /// has chunks.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    instruction_heads: Vec<usize>,
}

#[derive(Serialize)]
struct Chunk {
    name: String,
    instruction_indices: Vec<usize>,
}

#[derive(Serialize)]
struct Diagnostic {
    channel: &'static str,
    reason: String,
    disposition: String,
    source_spans: Vec<Span>,
}

#[derive(Serialize)]
struct DefinitionIdentity {
    qualified_name: String,
    version: String,
    digest: String,
}

#[derive(Serialize)]
struct Span {
    start_byte: usize,
    end_byte: usize,
}

/// The limits the product installs unless a host's settings say otherwise.
fn installation_default_resources() -> ResourceLimits {
    let budget = ResourceBudget {
        maximum: ResourceDemand {
            logical_objects: 4096,
            primitive_marks: 400,
            object_templates: 64,
            maximum_per_template_primitive_marks: 240,
            maximum_resolved_count: 2000,
            template_nodes: 128,
            anchor_instances: 4096,
            transform_instances: 4096,
            placement_instances: 64,
            fill_instances: 64,
        },
    };
    ResourceLimits {
        hard_policy: HardResourcePolicy {
            identity: "installation-default.v1".to_owned(),
            budget,
        },
        operational_budget: OperationalResourceBudget(budget),
    }
}

fn default_canvas() -> String {
    "square".to_owned()
}

fn main() -> Result<(), String> {
    let mut input = String::new();
    io::stdin()
        .read_to_string(&mut input)
        .map_err(|error| format!("read stdin: {error}"))?;
    let requests = match serde_json::from_str::<RequestEnvelope>(&input)
        .map_err(|error| format!("parse request JSON: {error}"))?
    {
        RequestEnvelope::One(request) => vec![*request],
        RequestEnvelope::Many(requests) => requests,
    };
    let responses = requests
        .into_iter()
        .map(compile)
        .collect::<Result<Vec<_>, _>>()?;
    serde_json::to_writer_pretty(io::stdout(), &responses)
        .map_err(|error| format!("write response JSON: {error}"))?;
    println!();
    Ok(())
}

fn compile(request: Request) -> Result<Response, String> {
    let definitions = request
        .definitions
        .iter()
        .map(|definition| {
            MacroDefinition::from_json(&definition.to_string())
                .map_err(|error| format!("parse macro definition: {error}"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let definition_identities = definitions
        .iter()
        .map(|definition| {
            let identity = definition
                .identity()
                .map_err(|error| format!("identify macro definition: {error:?}"))?;
            Ok(DefinitionIdentity {
                qualified_name: identity.qualified_name().to_owned(),
                version: identity.version().to_owned(),
                digest: format!("sha256:{}", identity.full_digest_hex()),
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let macro_locks = request
        .macro_locks
        .into_iter()
        .map(|lock| {
            MacroLock::new(lock.qualified_name, lock.version, lock.digest)
                .map_err(|error| format!("parse macro lock: {error}"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let document =
        NormalizedDdlDocument::new(request.source.clone(), request.language, macro_locks)
            .map_err(|error| format!("construct normalized DDL document: {error}"))?;
    let context = match &request.color_map {
        Some(color_map) => {
            let palette = inku_render::palette::work_palette_context(
                color_map,
                request.render_seed.map(Seed::from),
                request.catalog_id.as_deref(),
                Color::White,
            )
            .map_err(|error| format!("observe the work palette: {error:?}"))?;
            ScoreLoweringContext::resolve_with_palette(&request.canvas, Color::White, palette)
        }
        None => ScoreLoweringContext::resolve(&request.canvas, Color::White),
    }
    .map_err(|error| format!("resolve canvas: {error:?}"))?;
    // The product compiles through the resource path only. A request without
    // `resources` takes the installation's default limits.
    let resources = request
        .resources
        .unwrap_or_else(installation_default_resources);
    let execution = compile_ddl_to_score_with_resources(
        document,
        &definitions,
        Some(request.composition_seed),
        LIMITS,
        context,
        request.error_policy,
        resources.hard_policy,
        resources.operational_budget,
    );
    let (outcome, score, upstream, downstream, resource_omissions, failure, ast) = (
        execution.outcome(),
        execution.score().cloned(),
        execution.upstream_diagnostics().to_vec(),
        execution.downstream_diagnostics().to_vec(),
        execution
            .resource_omissions()
            .iter()
            .map(|item| format!("{item:?}"))
            .collect::<Vec<_>>(),
        execution.failure().map(|failure| format!("{failure:?}")),
        execution
            .compilation()
            .semantic_document
            .as_ref()
            .map(|document| document.ast.clone()),
    );
    let mut diagnostics = upstream.iter().map(upstream_diagnostic).collect::<Vec<_>>();
    diagnostics.extend(downstream.iter().map(downstream_diagnostic));
    let (chunks, instruction_heads) = ast
        .filter(|ast| !ast.chunks.is_empty())
        .map(|ast| {
            (
                ast.chunks
                    .iter()
                    .map(|chunk| Chunk {
                        name: chunk.name.clone(),
                        instruction_indices: chunk.instruction_indices.clone(),
                    })
                    .collect(),
                ast.instructions
                    .iter()
                    .map(|instruction| instruction.entity.head.source().span.start_byte)
                    .collect(),
            )
        })
        .unwrap_or_default();
    Ok(Response {
        original_source: request.source,
        outcome: format!("{outcome:?}"),
        score: score
            .map(serde_json::to_value)
            .transpose()
            .map_err(|error| format!("serialize score: {error}"))?,
        diagnostics,
        resource_omissions,
        failure,
        definition_identities,
        chunks,
        instruction_heads,
    })
}

fn upstream_diagnostic(diagnostic: &CompilerExecutionDiagnostic) -> Diagnostic {
    Diagnostic {
        channel: "upstream",
        reason: format!("{:?}", diagnostic.reason),
        disposition: format!("{:?}", diagnostic.disposition),
        source_spans: diagnostic.span.iter().copied().map(span).collect(),
    }
}

fn downstream_diagnostic(diagnostic: &ScoreLoweringDiagnostic) -> Diagnostic {
    Diagnostic {
        channel: "downstream",
        reason: format!("{:?}", diagnostic.reason),
        disposition: format!("{:?}", diagnostic.disposition),
        source_spans: diagnostic_owner_spans(&diagnostic.owner),
    }
}

fn diagnostic_owner_spans(owner: &ScoreDiagnosticOwner) -> Vec<Span> {
    let spans = match owner {
        ScoreDiagnosticOwner::SourceInstruction { spans, .. }
        | ScoreDiagnosticOwner::MacroInvocation { spans, .. }
        | ScoreDiagnosticOwner::GeneratedNode { spans, .. }
        | ScoreDiagnosticOwner::Ground { spans }
        | ScoreDiagnosticOwner::CoordinatedGroup { spans, .. } => spans,
    };
    spans.iter().copied().map(span).collect()
}

fn span(span: inku_ddl::SourceSpan) -> Span {
    Span {
        start_byte: span.start_byte,
        end_byte: span.end_byte,
    }
}

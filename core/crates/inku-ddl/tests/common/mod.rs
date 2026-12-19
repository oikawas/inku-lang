//! Shared by this package's integration tests.
#![allow(dead_code)]

use std::panic;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use inku_ddl::{
    CompilerResourceExecutionResult, MacroDefinition, MacroExpansionLimits, NormalizedDdlDocument,
    ScoreLoweringContext, compile_ddl_to_score_with_resources,
};
use inku_render::checked_performance::{
    CheckedPerformanceWithResourcesError, resolve_checked_performance_with_resources,
};
use inku_render::performance::{PerformancePlan, PerformanceRequest};
use inku_score::{
    HardResourcePolicy, Instruction, OperationalResourceBudget, ResourceBudget, ResourceDemand,
    Score, ScoreErrorPolicy,
};

/// A limit no test source comes near, so an outcome is never decided by the budget.
const UNBOUNDED: u64 = 1 << 40;

pub fn unbounded_budget() -> ResourceBudget {
    ResourceBudget {
        maximum: ResourceDemand {
            logical_objects: UNBOUNDED,
            primitive_marks: UNBOUNDED,
            object_templates: UNBOUNDED,
            maximum_per_template_primitive_marks: UNBOUNDED,
            maximum_resolved_count: UNBOUNDED,
            template_nodes: UNBOUNDED,
            anchor_instances: UNBOUNDED,
            transform_instances: UNBOUNDED,
            placement_instances: UNBOUNDED,
            fill_instances: UNBOUNDED,
        },
    }
}

/// Compile once the way the product does (the resource path), under limits
/// that are never reached. The tests of what a source compiles to read their
/// result through this.
pub fn compile_ddl_to_score(
    document: NormalizedDdlDocument,
    definitions: &[MacroDefinition],
    composition_seed: Option<u64>,
    limits: MacroExpansionLimits,
    context: ScoreLoweringContext,
    error_policy: ScoreErrorPolicy,
) -> CompilerResourceExecutionResult {
    let budget = unbounded_budget();
    compile_ddl_to_score_with_resources(
        document,
        definitions,
        composition_seed,
        limits,
        context,
        error_policy,
        HardResourcePolicy {
            identity: "test-unbounded.v1".into(),
            budget,
        },
        OperationalResourceBudget(budget),
    )
}

/// Maps every item on all cores and returns the results in the items' order.
/// An item that fails does not stop the others: each failure prints its own
/// message, and the first is raised again once every worker has finished, so
/// one run names every failing item.
pub fn par_map<T: Sync, R: Send>(items: &[T], map: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let workers = thread::available_parallelism()
        .map_or(1, usize::from)
        .min(items.len())
        .max(1);
    let mut done = Vec::with_capacity(items.len());
    let mut failure = None;
    thread::scope(|scope| {
        let workers: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let index = next.fetch_add(1, Ordering::Relaxed);
                        let Some(item) = items.get(index) else {
                            break done;
                        };
                        done.push((index, map(item)));
                    }
                })
            })
            .collect();
        for worker in workers {
            match worker.join() {
                Ok(part) => done.extend(part),
                Err(payload) => {
                    failure.get_or_insert(payload);
                }
            }
        }
    });
    if let Some(payload) = failure {
        panic::resume_unwind(payload);
    }
    done.sort_unstable_by_key(|&(index, _)| index);
    done.into_iter().map(|(_, result)| result).collect()
}

/// A Score's marks without where each one came from. A direct sentence and a
/// Macro that says the same thing draw the same marks but record different
/// owners (`arrangement.resolved`) in the compact Score.
pub fn geometry(score: Option<&Score>) -> Option<Vec<Instruction>> {
    score.map(|score| {
        score
            .instructions
            .iter()
            .cloned()
            .map(|mut instruction| {
                if let Some(arrangement) = instruction.arrangement.as_mut() {
                    arrangement.resolved = None;
                }
                // A flat Score keeps no arrangement for one mark; a compact one keeps the plain one.
                if instruction.arrangement.as_ref().is_some_and(|arrangement| {
                    arrangement.count == 1
                        && arrangement.group_size == 1
                        && arrangement.layout == inku_score::Layout::Horizontal
                        && arrangement.rows.is_none()
                        && arrangement.cols.is_none()
                        && arrangement.jitter == 0.0
                        && arrangement.path == inku_score::ArrangementPath::None
                        && arrangement.color_cycle.is_empty()
                        && arrangement.margin == 0.0
                        && arrangement.center.is_none()
                        && arrangement.radius.is_none()
                        && arrangement.density == inku_score::Density::None
                        && arrangement.cluster_count.is_none()
                        && arrangement.fade == inku_score::Fade::None
                        && !arrangement.preserve_space
                        && arrangement.rhythm_spacing == inku_score::RhythmSpacing::None
                }) {
                    instruction.arrangement = None;
                }
                instruction
            })
            .collect()
    })
}

/// Resolve a compact Score's checked performance under limits that are never reached.
pub fn perform(
    request: PerformanceRequest<'_>,
    policy: ScoreErrorPolicy,
) -> Result<PerformancePlan, CheckedPerformanceWithResourcesError> {
    let budget = unbounded_budget();
    resolve_checked_performance_with_resources(
        request,
        policy,
        &HardResourcePolicy {
            identity: "test-unbounded.v1".into(),
            budget,
        },
        OperationalResourceBudget(budget),
    )
}

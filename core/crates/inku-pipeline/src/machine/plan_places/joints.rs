use super::*;
use inku_ddl::{numeric_range::number_text, work_plan::NumericPlace};
use inku_render::{
    geometry_export::{JointGeometry, joint_geometry},
    types::CanvasSize,
};
use inku_score::RelationType;

fn geometry(
    state: &PipelineSnapshot,
    plan: &PrintedPlan,
    canvas: CanvasSize,
    seed: Option<i128>,
) -> Option<std::collections::BTreeMap<usize, JointGeometry>> {
    let c = &state.config;
    let source = plan.source(
        c.language,
        &crate::prompts::work_plan_plugins(&c.definitions),
    );
    let (_, compiled) = state.laws_document(source)?;

    let score = compiled.score()?;
    let parts = joint_geometry(
        score,
        canvas,
        seed,
        c.compiler.composition_seed().ok()?.map(i128::from),
        &c.compiler.hard_resource_policy,
        c.compiler.operational_resource_budget,
        c.placement_render.as_ref().is_some_and(|v| v.wild),
    )?;
    let mut out = std::collections::BTreeMap::<usize, JointGeometry>::new();
    for (source, g) in parts {
        let layer = laws::layer_of(score.instructions.get(source)?)?.0;
        out.entry(layer).and_modify(|a| a.include(&g)).or_insert(g);
    }
    Some(out)
}

fn connect(
    state: &PipelineSnapshot,
    plan: &mut PrintedPlan,
    i: usize,
    j: usize,
    kind: RelationType,
) -> Option<()> {
    let ratio = state.paper_ratio().ok()?;
    let canvas = CanvasSize::new(
        f64::from(ratio.width_units) * 1024.,
        f64::from(ratio.height_units) * 1024.,
    );
    let seed = state
        .config
        .placement_render
        .as_ref()
        .and_then(|r| r.render_seed)
        .or(state.config.colors.and_then(|c| c.render_seed))
        .map(|v| i128::from(v.get()));
    let offset = plan.plan.plugins.len();
    let parts = geometry(state, plan, canvas, seed)?;
    let own = parts.get(&(i + offset))?;
    let prior = parts.get(&(j + offset))?;
    let delta = own.joint_translation(prior, kind, canvas, seed.unwrap_or_default(), false)?;
    let moved = |a: inku_score::Point| {
        let p = inku_render::geometry::point_from_short_side_units(
            inku_score::Point::new(a.x + delta.x, a.y + delta.y),
            Some(canvas),
        );
        [number_text(p.x), number_text(p.y)]
    };
    let mut next = plan.clone();
    let layer = next.plan.layers.get_mut(i)?;
    if own.ends.is_some() && matches!(layer.shape.as_str(), "line" | "free_line") {
        layer.attributes.remove(&Slot::Size);
        // The two endpoints now carry both the length and the direction.
        layer.size = None;
        layer.turn = None;
        layer.proportion = None;
    }
    let p = layer.place.as_mut()?;
    if let Some((a, b)) = own.ends {
        p.kind = "segment".into();
        p.numbers = moved(a).into_iter().chain(moved(b)).collect();
    } else {
        p.kind = "point".into();
        p.numbers = moved(own.anchor).to_vec();
    }
    if p.core_name {
        p.words.clear();
        p.core_name = false;
    }
    if p.words.is_empty() {
        if !p
            .numbers
            .iter()
            .all(|n| n.parse::<f64>().is_ok_and(|x| (0.0..=1.0).contains(&x)))
        {
            return None;
        }
    } else if !p.valid(state.config.language) {
        return None;
    }
    p.partner = Some(j);
    p.joint = Some(serde_json::to_value(kind).ok()?.as_str()?.to_owned());
    p.issue = None;
    let checked = geometry(state, &next, canvas, seed)?;
    checked.get(&(i + offset))?.joint_translation(
        checked.get(&(j + offset))?,
        kind,
        canvas,
        seed.unwrap_or_default(),
        true,
    )?;
    *plan = next;
    Some(())
}

pub(in crate::machine) fn attach(
    state: &PipelineSnapshot,
    composed: &mut ComposedPlan,
    jointed: &composition::Jointed,
    reading: &CheckedReading,
) {
    let mut printed = PrintedPlan::composed(composed);
    printed.joints.fill(None);
    for (i, &old) in jointed.order.iter().enumerate() {
        let Some(joint) = reading.joints.iter().find(|x| x.a == old) else {
            continue;
        };
        let Some(j) = jointed.order.iter().position(|&x| x == joint.b) else {
            continue;
        };
        let kind = match joint.kind {
            composition::JointKind::Inside => RelationType::Inside,
            composition::JointKind::Overlaps => RelationType::Overlapping,
            composition::JointKind::Crosses => RelationType::Crossing,
            composition::JointKind::RestsOn => RelationType::RestingOn,
            composition::JointKind::ContinuesFrom => RelationType::Connected,
        };
        if connect(state, &mut printed, i, j, kind).is_none()
            && let Some(p) = &mut printed.plan.layers[i].place
        {
            p.issue = Some("joint_not_representable".into())
        }
    }
    composed.plan = printed.plan;
    composed.joints = printed.joints;
}

pub(crate) fn write_position(p: &mut PlanPhrase, place: NumericPlace) {
    let (kind, nums) = match place {
        NumericPlace::Point { at } => ("point", at.to_vec()),
        NumericPlace::Range {
            bounds: [a, b, c, d],
        } => ("range", vec![a, c, b, d]),
        NumericPlace::Segment { from, to } => ("segment", [from, to].concat()),
    };
    let numbers = nums
        .into_iter()
        .enumerate()
        .map(|(i, v)| {
            let text = number_text(v);
            if p.kind == kind
                && let Some(old) = p.numbers.get(i)
                && let Some(f) = inku_ddl::placement_record::recorded_number(kind, old)
                && number_text(f.numerator() as f64 / f.denominator() as f64) == text
            {
                return old.clone();
            }
            text
        })
        .collect();
    p.kind = kind.into();
    p.numbers = numbers;
}

pub(in crate::machine) fn rejoin(state: &PipelineSnapshot, print: &mut laws::LawsPrint) {
    let mut plan = PrintedPlan::laws(print);
    for (i, l) in plan.plan.layers.iter_mut().enumerate() {
        let Some(n) = &mut plan.numeric[i] else {
            continue;
        };
        if let Some(place) = n.place
            && let Some(p) = &mut l.place
        {
            let previous = p.clone();
            write_position(p, place);
            if l.card.is_none() && previous == *p {
                n.place = None;
                continue;
            }
            p.partner = None;
            p.joint = None;
            if p.core_name || p.words.is_empty() {
                l.place = None
            } else {
                p.law = true;
                n.place = None;
            }
        }
    }
    for i in 0..plan.plan.layers.len() {
        let Some(p) = &plan.plan.layers[i].place else {
            continue;
        };
        let (Some(old), Some(kind)) = (
            p.partner,
            p.joint
                .as_ref()
                .and_then(|s| serde_json::from_value(json!(s)).ok()),
        ) else {
            continue;
        };
        let peers: Vec<_> = print
            .composed
            .iter()
            .enumerate()
            .filter_map(|(j, &k)| (k == old).then_some(j))
            .collect();
        if let [j] = peers.as_slice() {
            plan.plan.layers[i].place.as_mut().unwrap().partner = Some(*j);
            if !print.changed.contains(&old) || connect(state, &mut plan, i, *j, kind).is_some() {
                continue;
            }
        }
        let p = plan.plan.layers[i].place.as_mut().unwrap();
        p.issue = Some("joint_after_law_failed".into());
        p.partner = None;
    }
    print.plan = plan.plan;
    print.numeric = plan.numeric;
}

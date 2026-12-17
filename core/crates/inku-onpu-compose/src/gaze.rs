//! Gaze path, bounded entrances, plucked rests and melodic responses.

use std::collections::{BTreeMap, BTreeSet};

use inku_onpu::{Cycle, Layer, LayerRole};
use inku_render::geometry_export::{GeometryMark, GeometryScene, GeometryShape};
use inku_score::{Color, ResolvedPlacementRecipe, Score};
use serde::{Deserialize, Serialize};

use crate::form::seam_bars;
use crate::harmony::Progression;
use crate::material::MaterialInstruction;
use crate::rules::RuleContext;
use crate::tables::ScaleEntry;

const GRID: f64 = 1024.0;
const MAX_ANALYZE: usize = 64;
const K_MAX_RELAY: usize = 8;
const MAX_SIMUL_MELODIC_TARGET: usize = 5; // leaves 1 slot headroom below MELODIC_AT_ONCE = 6

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GazeHop {
    pub instruction_index: u32,
    pub hop_milli: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GazeStructure {
    pub width_q: i64,
    pub height_q: i64,
    /// Gaze path with standard line-direction lookahead (eff_d2 = d2 * 1/2).
    pub path: Vec<GazeHop>,
    /// Left-right symmetric pairs `[left_instruction_index, right_instruction_index]`.
    pub sym_pairs: Vec<[u32; 2]>,
    /// For overflow nodes beyond K_MAX_RELAY, maps overflow instruction_index -> nearest primary instruction_index.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub overflow_nearest: BTreeMap<u32, u32>,
}

#[derive(Clone, Debug)]
struct NodeGeom {
    idx: u32,
    cx: i64,
    cy: i64,
    area_q: i64,
    center_q: i64,
    salience: i64,
    dir: Option<[i64; 2]>,
    p_end: [i64; 2],
}

fn to_grid(v: f64, unit: f64) -> i64 {
    ((v / unit) * GRID).round() as i64
}

// Score recipes use fractions of each axis, unlike rendered marks.
fn polyline_point(x: f64, y: f64, width: i64, height: i64) -> [i64; 2] {
    [
        (x * width as f64).round() as i64,
        (y * height as f64).round() as i64,
    ]
}

fn apply_tf(tf: [f64; 6], p: [f64; 2], unit: f64) -> [i64; 2] {
    let [a, b, c, d, e, f] = tf;
    [
        to_grid(a * p[0] + c * p[1] + e, unit),
        to_grid(b * p[0] + d * p[1] + f, unit),
    ]
}

fn poly_area2(pts: &[[i64; 2]]) -> i64 {
    if pts.len() < 3 {
        return 0;
    }
    let mut s: i128 = 0;
    for i in 0..pts.len() {
        let j = (i + 1) % pts.len();
        s += (pts[i][0] as i128) * (pts[j][1] as i128) - (pts[j][0] as i128) * (pts[i][1] as i128);
    }
    s.unsigned_abs().min(i64::MAX as u128) as i64
}

fn bg_lightness_chroma(score: &Score) -> (i64, i64) {
    match score.background {
        Color::White => (980, 0),
        Color::Black => (80, 0),
        _ => (850, 80),
    }
}

fn build_node(
    instr: &MaterialInstruction,
    marks: &[&GeometryMark],
    score: &Score,
    unit: f64,
    w_q: i64,
    h_q: i64,
    bg_lc: (i64, i64),
) -> Option<NodeGeom> {
    if instr.geometry == "reserved" || marks.is_empty() {
        return None;
    }
    let mut min_x = i64::MAX;
    let mut min_y = i64::MAX;
    let mut max_x = i64::MIN;
    let mut max_y = i64::MIN;
    let mut sum_area2: i128 = 0;
    let mut sum_cx: i128 = 0;
    let mut sum_cy: i128 = 0;
    let mut count: i128 = 0;
    let mut path_dir: Option<[i64; 2]> = None;
    let mut path_end: Option<[i64; 2]> = None;

    const C12: [(f64, f64); 12] = [
        (1.0, 0.0),
        (0.8660254, 0.5),
        (0.5, 0.8660254),
        (0.0, 1.0),
        (-0.5, 0.8660254),
        (-0.8660254, 0.5),
        (-1.0, 0.0),
        (-0.8660254, -0.5),
        (-0.5, -0.8660254),
        (0.0, -1.0),
        (0.5, -0.8660254),
        (0.8660254, -0.5),
    ];

    // Evenly subsample up to 64 marks across the full list (unbiased for scatter/fill)
    let total_m = marks.len();
    let take_n = total_m.min(64);
    for k in 0..take_n {
        let m = marks[(k * total_m) / take_n];
        let mut m_min_x = i64::MAX;
        let mut m_min_y = i64::MAX;
        let mut m_max_x = i64::MIN;
        let mut m_max_y = i64::MIN;
        let mut add_pt = |p: [i64; 2]| {
            m_min_x = m_min_x.min(p[0]);
            m_min_y = m_min_y.min(p[1]);
            m_max_x = m_max_x.max(p[0]);
            m_max_y = m_max_y.max(p[1]);
        };
        match &m.shape {
            GeometryShape::Round { center, radii } => {
                let pts: Vec<[i64; 2]> = C12
                    .iter()
                    .map(|&(cx, cy)| {
                        apply_tf(
                            m.transform,
                            [center[0] + radii[0] * cx, center[1] + radii[1] * cy],
                            unit,
                        )
                    })
                    .collect();
                for &p in &pts {
                    add_pt(p);
                }
                sum_area2 += i128::from(poly_area2(&pts));
            }
            GeometryShape::Contour { points } => {
                if points.len() < 3 {
                    continue;
                }
                let step = (points.len() / 24).max(1);
                let pts: Vec<[i64; 2]> = points
                    .iter()
                    .step_by(step)
                    .map(|&p| apply_tf(m.transform, p, unit))
                    .collect();
                for &p in &pts {
                    add_pt(p);
                }
                sum_area2 += i128::from(poly_area2(&pts));
            }
            GeometryShape::Path { points } => {
                if points.len() < 2 {
                    continue;
                }
                let step = (points.len() / 16).max(1);
                let mut pts: Vec<[i64; 2]> = points
                    .iter()
                    .step_by(step)
                    .map(|&p| apply_tf(m.transform, p, unit))
                    .collect();
                let last = apply_tf(m.transform, *points.last().unwrap(), unit);
                if *pts.last().unwrap() != last {
                    pts.push(last);
                }
                for &p in &pts {
                    add_pt(p);
                }
                let mut len_q: u128 = 0;
                for w in pts.windows(2) {
                    let dx = (w[1][0] - w[0][0]) as i128;
                    let dy = (w[1][1] - w[0][1]) as i128;
                    len_q += ((dx * dx + dy * dy) as u128).isqrt();
                }
                sum_area2 += (len_q * 24) as i128;
                if path_dir.is_none() {
                    let dx = pts.last().unwrap()[0] - pts[0][0];
                    let dy = pts.last().unwrap()[1] - pts[0][1];
                    if dx * dx + dy * dy >= 16 * 16 {
                        path_dir = Some([dx, dy]);
                        path_end = Some(*pts.last().unwrap());
                    }
                }
            }
        }
        if m_min_x <= m_max_x {
            min_x = min_x.min(m_min_x);
            min_y = min_y.min(m_min_y);
            max_x = max_x.max(m_max_x);
            max_y = max_y.max(m_max_y);
            sum_cx += i128::from((m_min_x + m_max_x) / 2);
            sum_cy += i128::from((m_min_y + m_max_y) / 2);
            count += 1;
        }
    }
    if count == 0 {
        return None;
    }

    // Check Score Polyline recipe for direction if not already set
    if path_dir.is_none()
        && let Some(si) = score.instructions.get(instr.index as usize)
        && let Some(arr) = &si.arrangement
        && let Some(res) = &arr.resolved
        && let ResolvedPlacementRecipe::Polyline { points } = &res.recipe
        && points.len() >= 2
    {
        let last = points.last().unwrap();
        let p0 = polyline_point(points[0].x, points[0].y, w_q, h_q);
        let p1 = polyline_point(last.x, last.y, w_q, h_q);
        let dx = p1[0] - p0[0];
        let dy = p1[1] - p0[1];
        if dx * dx + dy * dy >= 16 * 16 {
            path_dir = Some([dx, dy]);
            path_end = Some(p1);
        }
    }

    let canvas_area = i128::from(w_q) * i128::from(h_q);
    let bbox_area = i128::from((max_x - min_x).max(0)) * i128::from((max_y - min_y).max(0));
    let eff_area = (sum_area2 / 2).min(bbox_area.max(1));
    if canvas_area > 0 && eff_area * 100 > canvas_area * 60 {
        return None;
    }

    let cx = (sum_cx / count) as i64;
    let cy = (sum_cy / count) as i64;
    let mid_x = w_q / 2;
    let mid_y = h_q / 2;
    let half_span = ((w_q + h_q) / 2).max(1);
    let area_q = ((eff_area * 4000) / canvas_area.max(1)).clamp(0, 1000) as i64;
    let center_q =
        (1000 - ((cx - mid_x).abs() + (cy - mid_y).abs()) * 1000 / half_span).clamp(0, 1000);

    // Use OKLab lightness_milli & chroma_milli from MaterialMark (averaged across marks)
    let (l_avg, c_avg) = if !instr.marks.is_empty() {
        let ls: i64 = instr
            .marks
            .iter()
            .map(|m| i64::from(m.lightness_milli))
            .sum();
        let cs: i64 = instr.marks.iter().map(|m| i64::from(m.chroma_milli)).sum();
        let n = instr.marks.len() as i64;
        (ls / n, cs / n)
    } else {
        (500, 150)
    };
    let contrast_q =
        (((l_avg - bg_lc.0).abs() + (c_avg - bg_lc.1).abs() * 2) * 1000 / 1200).clamp(0, 1000);
    let salience = 50 * area_q + 30 * center_q + 20 * contrast_q;

    Some(NodeGeom {
        idx: instr.index,
        cx,
        cy,
        area_q,
        center_q,
        salience,
        dir: path_dir,
        p_end: path_end.unwrap_or([cx, cy]),
    })
}

pub fn analyze_gaze_structure(
    scene: &GeometryScene,
    score: &Score,
    instructions: &[MaterialInstruction],
    mirrors: &[[u32; 2]],
) -> Option<GazeStructure> {
    let unit = scene.canvas[0].min(scene.canvas[1]).max(1.0);
    let w_q = ((scene.canvas[0] / unit) * GRID).round() as i64;
    let h_q = ((scene.canvas[1] / unit) * GRID).round() as i64;
    if w_q <= 0 || h_q <= 0 {
        return None;
    }
    let diag_q = ((i128::from(w_q) * i128::from(w_q) + i128::from(h_q) * i128::from(h_q)) as u128)
        .isqrt()
        .max(1);
    let bg_lc = bg_lightness_chroma(score);

    let mut by_instr: BTreeMap<usize, Vec<&GeometryMark>> = BTreeMap::new();
    for m in &scene.marks {
        by_instr.entry(m.source_index).or_default().push(m);
    }

    let mut nodes: Vec<NodeGeom> = instructions
        .iter()
        .filter_map(|instr| {
            let ms = by_instr.get(&(instr.index as usize))?;
            build_node(instr, ms, score, unit, w_q, h_q, bg_lc)
        })
        .collect();

    if nodes.len() <= 1 {
        return None;
    }

    if nodes.len() > MAX_ANALYZE {
        nodes.sort_by(|a, b| (b.area_q, a.idx).cmp(&(a.area_q, b.idx)));
        nodes.truncate(MAX_ANALYZE);
    }

    // Build single standard gaze path (lookahead 1/2)
    let start = (0..nodes.len())
        .max_by(|&a, &b| {
            let na = &nodes[a];
            let nb = &nodes[b];
            (
                na.salience,
                na.area_q,
                na.center_q,
                -na.cy,
                -na.cx,
                -(na.idx as i64),
            )
                .cmp(&(
                    nb.salience,
                    nb.area_q,
                    nb.center_q,
                    -nb.cy,
                    -nb.cx,
                    -(nb.idx as i64),
                ))
        })
        .unwrap_or(0);

    let mut visited = vec![false; nodes.len()];
    let mut order_idx: Vec<usize> = Vec::with_capacity(nodes.len());
    let mut path = Vec::with_capacity(nodes.len());
    let mut cur = start;
    visited[cur] = true;
    order_idx.push(cur);
    path.push(GazeHop {
        instruction_index: nodes[cur].idx,
        hop_milli: 0,
    });

    while path.len() < nodes.len() {
        let nc = &nodes[cur];
        let next = (0..nodes.len()).filter(|&j| !visited[j]).min_by(|&a, &b| {
            let score_of = |j: usize| {
                let nj = &nodes[j];
                let dx = i128::from(nj.cx - nc.cx);
                let dy = i128::from(nj.cy - nc.cy);
                let d2 = dx * dx + dy * dy;
                let eff_d2 = if let Some([ux, uy]) = nc.dir {
                    let vx = i128::from(nj.cx - nc.p_end[0]);
                    let vy = i128::from(nj.cy - nc.p_end[1]);
                    let dot = vx * i128::from(ux) + vy * i128::from(uy);
                    let v2 = vx * vx + vy * vy;
                    let u2 = i128::from(ux) * i128::from(ux) + i128::from(uy) * i128::from(uy);
                    if dot > 0 && v2 > 0 && u2 > 0 && 4 * dot * dot >= 3 * v2 * u2 {
                        d2 / 2
                    } else {
                        d2
                    }
                } else {
                    d2
                };
                (eff_d2, -nj.salience, nj.cy, nj.cx, nj.idx)
            };
            score_of(a).cmp(&score_of(b))
        });
        let Some(nj_i) = next else {
            break;
        };
        let dx = i128::from(nodes[nj_i].cx - nc.cx);
        let dy = i128::from(nodes[nj_i].cy - nc.cy);
        let dist_q = ((dx * dx + dy * dy) as u128).isqrt();
        let hop_milli = ((dist_q * 1000) / diag_q.max(1)).min(1000) as u16;
        visited[nj_i] = true;
        order_idx.push(nj_i);
        path.push(GazeHop {
            instruction_index: nodes[nj_i].idx,
            hop_milli,
        });
        cur = nj_i;
    }

    // For overflow nodes beyond K_MAX_RELAY, record nearest primary node
    let mut overflow_nearest = BTreeMap::new();
    if order_idx.len() > K_MAX_RELAY {
        let primary_slice = &order_idx[..K_MAX_RELAY];
        for &oi in &order_idx[K_MAX_RELAY..] {
            let no = &nodes[oi];
            if let Some(&pi) = primary_slice.iter().min_by_key(|&&p| {
                let dx = i128::from(nodes[p].cx - no.cx);
                let dy = i128::from(nodes[p].cy - no.cy);
                (dx * dx + dy * dy, nodes[p].idx)
            }) {
                overflow_nearest.insert(no.idx, nodes[pi].idx);
            }
        }
    }

    // Left-right symmetry detection about mid_x = w_q / 2
    let mirror_set: BTreeSet<u32> = mirrors.iter().flat_map(|p| [p[0], p[1]]).collect();
    let mid_x = w_q / 2;
    let min_off_x = ((w_q * 8) / 100).max(60);
    let mut cand_pairs: Vec<(i64, u32, u32)> = Vec::new();
    for i in 0..nodes.len() {
        for j in (i + 1)..nodes.len() {
            let a = &nodes[i];
            let b = &nodes[j];
            if mirror_set.contains(&a.idx) || mirror_set.contains(&b.idx) {
                continue;
            }
            let err_x = (a.cx + b.cx - w_q).abs();
            let err_y = (a.cy - b.cy).abs();
            if err_x <= 40 && err_y <= 40 && (a.cx - mid_x).abs() >= min_off_x {
                let amax = a.area_q.max(b.area_q).max(1);
                let amin = a.area_q.min(b.area_q).max(1);
                if amax <= amin * 2 {
                    let (left, right) = if a.cx < b.cx {
                        (a.idx, b.idx)
                    } else {
                        (b.idx, a.idx)
                    };
                    cand_pairs.push((err_x + err_y, left, right));
                }
            }
        }
    }
    cand_pairs.sort();
    let mut used = BTreeSet::new();
    let mut sym_pairs = Vec::new();
    for (_, l, r) in cand_pairs {
        if !used.contains(&l) && !used.contains(&r) {
            used.insert(l);
            used.insert(r);
            sym_pairs.push([l, r]);
        }
    }

    Some(GazeStructure {
        width_q: w_q,
        height_q: h_q,
        path,
        sym_pairs,
        overflow_nearest,
    })
}

/// Capacity-aware gaze-path window scheduling between `compose.rs:859` and `:900`.
/// Keeps simultaneous melodic layers <= 5 (below `MELODIC_AT_ONCE = 6`) so shapes are not dropped by `focus::cap`.
#[allow(clippy::too_many_arguments)]
pub fn apply_gaze_windows(
    gaze: &GazeStructure,
    cycle: &Cycle,
    bar_samples: u64,
    slot_of: &[usize],
    kept_parts_owners: &[Option<u32>],
    kept_melodic_counts: &[usize],
    kept_pluck_ost_counts: &[usize],
    explicit_rel_instrs: &BTreeSet<u32>,
    windows: &mut [[u64; 2]],
) -> (usize, usize) {
    let slot_count = slot_of.iter().copied().max().map_or(0, |m| m + 1);
    if slot_count <= 1 {
        return (slot_count, 0);
    }

    let mut instr_to_slot: BTreeMap<u32, usize> = BTreeMap::new();
    let mut slot_has_explicit: BTreeSet<usize> = BTreeSet::new();
    let mut slot_mel_count: BTreeMap<usize, usize> = BTreeMap::new();
    let mut slot_pluck_count: BTreeMap<usize, usize> = BTreeMap::new();
    for (part_i, &slot) in slot_of.iter().enumerate() {
        if let Some(ii) = kept_parts_owners[part_i] {
            instr_to_slot.insert(ii, slot);
            if explicit_rel_instrs.contains(&ii) {
                slot_has_explicit.insert(slot);
            }
        }
        *slot_mel_count.entry(slot).or_insert(0) += kept_melodic_counts[part_i];
        *slot_pluck_count.entry(slot).or_insert(0) += kept_pluck_ost_counts[part_i];
    }

    let mut slot_order: Vec<(usize, u16, u32)> = Vec::new();
    let mut seen_slots: BTreeSet<usize> = BTreeSet::new();
    for hop in &gaze.path {
        if let Some(&slot) = instr_to_slot.get(&hop.instruction_index)
            && !slot_has_explicit.contains(&slot)
            && seen_slots.insert(slot)
        {
            slot_order.push((slot, hop.hop_milli, hop.instruction_index));
        }
    }

    if slot_order.len() <= 1 {
        return (slot_count, slot_order.len());
    }

    let (first_bar, last_bar) = seam_bars(u64::from(cycle.bars));
    let usable = last_bar.saturating_sub(first_bar).max(2);
    let min_step = 2_u64;
    let max_step = 6_u64;

    let primary_len = slot_order.len().min(K_MAX_RELAY);
    let primary = &slot_order[..primary_len];
    let mut cum_steps = vec![0_u64; primary_len];
    for k in 1..primary_len {
        let hm = u64::from(primary[k].1);
        let step = min_step + (hm * (max_step - min_step) + 500) / 1000;
        cum_steps[k] = cum_steps[k - 1] + step;
    }

    let max_enter_span = ((usable * 65) / 100).max(1);
    let total_raw = *cum_steps.last().unwrap_or(&0);
    let base_span = ((usable * 45) / 100).max(8);

    // Pre-seed occupancy with non-gaze / explicit slots so we account for them!
    let mut mel_occ: BTreeMap<u64, usize> = BTreeMap::new();
    let mut pluck_occ: BTreeMap<u64, usize> = BTreeMap::new();
    let gaze_slots_set: BTreeSet<usize> = slot_order.iter().map(|x| x.0).collect();
    let mut seeded_slots = BTreeSet::new();
    for (part_i, &slot) in slot_of.iter().enumerate() {
        if !gaze_slots_set.contains(&slot) && seeded_slots.insert(slot) {
            let eb = windows[part_i][0] / bar_samples.max(1);
            let lb = windows[part_i][1] / bar_samples.max(1);
            let mc = *slot_mel_count.get(&slot).unwrap_or(&0);
            let pc = *slot_pluck_count.get(&slot).unwrap_or(&0);
            for b in eb..lb {
                *mel_occ.entry(b).or_insert(0) += mc;
                *pluck_occ.entry(b).or_insert(0) += pc;
            }
        }
    }

    let mut slot_bars: BTreeMap<usize, (u64, u64)> = BTreeMap::new();
    let mut instr_primary_slot: BTreeMap<u32, usize> = BTreeMap::new();

    for k in 0..primary_len {
        let (slot, _, rep_ii) = primary[k];
        instr_primary_slot.insert(rep_ii, slot);
        let mc = *slot_mel_count.get(&slot).unwrap_or(&0);
        let pc = *slot_pluck_count.get(&slot).unwrap_or(&0);

        let desired_enter = if k == 0 {
            first_bar
        } else if total_raw > max_enter_span {
            first_bar + (cum_steps[k] * max_enter_span) / total_raw
        } else {
            first_bar + cum_steps[k]
        }
        .clamp(first_bar, last_bar.saturating_sub(8).max(first_bar));

        // Find earliest bar >= desired_enter where mel_occ + mc <= 5 AND (pc == 0 or pluck_occ + pc <= 2)
        let mut enter_bar = desired_enter;
        let max_start = last_bar.saturating_sub(8).max(first_bar);
        let mut found = false;
        let mut b = desired_enter;
        while b <= max_start {
            let m_cur = *mel_occ.get(&b).unwrap_or(&0);
            let p_cur = *pluck_occ.get(&b).unwrap_or(&0);
            let mel_ok = mc == 0 || m_cur + mc <= MAX_SIMUL_MELODIC_TARGET;
            let plk_ok = pc == 0 || p_cur == 0 || p_cur + pc <= 2;
            if mel_ok && plk_ok {
                enter_bar = b;
                found = true;
                break;
            }
            b += 2;
        }
        if !found {
            // Pick bar in [first_bar..=max_start] with minimum (mel_occ, pluck_occ)
            let mut best_b = desired_enter;
            let mut best_cost = (usize::MAX, usize::MAX);
            for cand in (first_bar..=max_start).step_by(2) {
                let cost = (
                    *mel_occ.get(&cand).unwrap_or(&0),
                    *pluck_occ.get(&cand).unwrap_or(&0),
                );
                if cost < best_cost {
                    best_cost = cost;
                    best_b = cand;
                }
            }
            enter_bar = best_b;
        }

        let desired_leave = if pc > 0 {
            let span = if pc >= 2 {
                (usable / 3).max(8)
            } else {
                (usable / 2).max(8)
            };
            (enter_bar + span).min(last_bar)
        } else if k >= primary_len.saturating_sub(2) {
            last_bar
        } else {
            (enter_bar + base_span).clamp((enter_bar + 8).min(last_bar), last_bar)
        };

        // Trim leave_bar if occupancy exceeds target, keeping at least 8 bars
        let min_leave = (enter_bar + 8).min(last_bar);
        let mut leave_bar = min_leave;
        for tb in min_leave..desired_leave {
            let m_cur = *mel_occ.get(&tb).unwrap_or(&0);
            let p_cur = *pluck_occ.get(&tb).unwrap_or(&0);
            let mel_ok = mc == 0 || m_cur + mc <= MAX_SIMUL_MELODIC_TARGET;
            let plk_ok = pc == 0 || p_cur == 0 || p_cur + pc <= 2;
            if mel_ok && plk_ok {
                leave_bar = tb + 1;
            } else {
                break;
            }
        }
        leave_bar = leave_bar.clamp(min_leave, last_bar);

        for tb in enter_bar..leave_bar {
            *mel_occ.entry(tb).or_insert(0) += mc;
            *pluck_occ.entry(tb).or_insert(0) += pc;
        }
        slot_bars.insert(slot, (enter_bar, leave_bar));
    }

    // Overflow slots (> K_MAX_RELAY) join their nearest primary node's window (if space) or least-occupied band
    if slot_order.len() > primary_len {
        let max_start = last_bar.saturating_sub(8).max(first_bar);
        for &(slot, _, rep_ii) in &slot_order[primary_len..] {
            let mc = *slot_mel_count.get(&slot).unwrap_or(&0);
            let nearest_win = gaze
                .overflow_nearest
                .get(&rep_ii)
                .and_then(|pi| instr_primary_slot.get(pi))
                .and_then(|ps| slot_bars.get(ps))
                .copied();
            let chosen = if let Some((eb, lb)) = nearest_win {
                let m_cur = *mel_occ.get(&eb).unwrap_or(&0);
                if mc == 0 || m_cur + mc <= MAX_SIMUL_MELODIC_TARGET {
                    (eb, lb)
                } else {
                    // Place in least-occupied 8..16 bar band
                    let best_b = (first_bar..=max_start)
                        .step_by(2)
                        .min_by_key(|&cand| *mel_occ.get(&cand).unwrap_or(&0))
                        .unwrap_or(first_bar);
                    (best_b, (best_b + 12).min(last_bar))
                }
            } else {
                let best_b = (first_bar..=max_start)
                    .step_by(2)
                    .min_by_key(|&cand| *mel_occ.get(&cand).unwrap_or(&0))
                    .unwrap_or(first_bar);
                (best_b, (best_b + 12).min(last_bar))
            };
            for tb in chosen.0..chosen.1 {
                *mel_occ.entry(tb).or_insert(0) += mc;
            }
            slot_bars.insert(slot, chosen);
        }
    }

    for (part_i, &slot) in slot_of.iter().enumerate() {
        if let Some(&(eb, lb)) = slot_bars.get(&slot) {
            windows[part_i] = [eb * bar_samples, lb * bar_samples];
        }
    }

    (slot_count, primary_len)
}

/// Apply plucked closed-ostinato relief AFTER `focus::main_melody` and BEFORE `focus::cap`.
/// Covers BOTH `motif.ostinato.closed` AND `form.min_layers.octave` copies of circle instructions.
/// Uses the true pattern period `grid_period_bars(2) * bar_samples` counted from `layer.window[0]`.
pub fn apply_ostinato_relief(
    context: &RuleContext,
    instructions: &[MaterialInstruction],
    layers: &mut [Layer],
    main: Option<usize>,
) -> (usize, bool, Vec<bool>) {
    let circle_instrs: BTreeSet<u32> = instructions
        .iter()
        .filter(|i| i.primitive == "circle")
        .map(|i| i.index)
        .collect();

    let is_target_ostinato = |l: &Layer| -> bool {
        if !l.voice_id.starts_with("pluck.") {
            return false;
        }
        if l.origin.rule == "motif.ostinato.closed" {
            return true;
        }
        if l.origin.rule == "form.min_layers.octave" {
            return l
                .origin
                .instruction_index
                .is_some_and(|ii| circle_instrs.contains(&ii));
        }
        false
    };

    let main_is_pluck_ost = main.is_some_and(|mi| layers.get(mi).is_some_and(is_target_ostinato));
    let period_samples = (context.grid_period_bars(2) * context.bar_samples()).max(1);
    let mut softened = 0_usize;
    let mut softened_flags = vec![false; layers.len()];

    for (idx, layer) in layers.iter_mut().enumerate() {
        if Some(idx) == main {
            continue;
        }
        if is_target_ostinato(layer) {
            let enter = layer.window[0];
            let leave = layer.window[1];
            // Rest on odd pattern cycles counted from window start `enter` (never empties first cycle!)
            let kept_in_win = layer
                .events
                .iter()
                .filter(|e| {
                    e.at >= enter
                        && e.at < leave
                        && ((e.at - enter) / period_samples).is_multiple_of(2)
                })
                .count();
            if kept_in_win > 0 {
                layer.events.retain(|e| {
                    if e.at < enter || e.at >= leave {
                        true
                    } else {
                        ((e.at - enter) / period_samples).is_multiple_of(2)
                    }
                });
            }
            if layer.voice_id == "pluck.bright" {
                layer.voice_id = "pluck.soft".into();
            }
            layer.gain_cdb = layer.gain_cdb.saturating_sub(200);
            softened_flags[idx] = true;
            softened += 1;
        }
    }
    (softened, main_is_pluck_ost, softened_flags)
}

fn snap_degree(
    deg: i16,
    prev_snapped: Option<i16>,
    want_dir: i16,
    at: u64,
    context: &RuleContext,
    scale: &ScaleEntry,
    progression: Option<&Progression>,
) -> i16 {
    let d_per_oct = context.degrees.max(1);
    let candidates: Vec<i32> = if let Some(prog) = progression {
        let bar_samples = context.bar_samples().max(1);
        let bar = (at / bar_samples) as usize;
        let chords = if bar >= prog.section_b[0] as usize && bar < prog.section_b[1] as usize {
            prog.b()
        } else {
            prog.a()
        };
        if chords.is_empty() {
            scale
                .stable_degrees
                .iter()
                .map(|&d| i32::from(d).rem_euclid(d_per_oct))
                .collect()
        } else {
            let cb = (prog.chord_bars as usize).max(1);
            let chord = &chords[(bar / cb) % chords.len()];
            chord
                .tones
                .iter()
                .map(|&t| t.rem_euclid(d_per_oct))
                .collect()
        }
    } else {
        let mut cands: Vec<i32> = scale
            .stable_degrees
            .iter()
            .map(|&d| i32::from(d).rem_euclid(d_per_oct))
            .collect();
        if let Some(&col) = scale.color_degrees.first() {
            let cp = i32::from(col).rem_euclid(d_per_oct);
            if !cands.contains(&cp) {
                cands.push(cp);
            }
        }
        if cands.is_empty() {
            cands.push(0);
        }
        cands
    };

    let mut best = i32::from(deg);
    let mut best_score = (i32::MAX, i32::MAX);
    for pc in candidates {
        let cand = context.nearest_of_class(i32::from(deg), pc);
        let dist = (cand - i32::from(deg)).abs();
        if dist > 2 {
            continue;
        }
        // Prefer candidates that preserve contour direction relative to previous snapped note
        let dir_penalty = if let Some(prev) = prev_snapped {
            let actual_dir = (cand - i32::from(prev)).signum();
            if want_dir != 0 && actual_dir != i32::from(want_dir) {
                1
            } else {
                0
            }
        } else {
            0
        };
        let score = (dir_penalty, dist);
        if score < best_score {
            best_score = score;
            best = cand;
        }
    }
    best as i16
}

fn fold_into_range(deg: i32, center: i32, d_per_oct: i32) -> i16 {
    let mut d = deg;
    let oct = d_per_oct.max(1);
    while d > center + oct {
        d -= oct;
    }
    while d < center - oct {
        d += oct;
    }
    d as i16
}

fn layer_mean_degree(layer: &Layer) -> i32 {
    if layer.events.is_empty() {
        return 0;
    }
    let sum: i64 = layer.events.iter().map(|e| i64::from(e.degree)).sum();
    (sum / layer.events.len() as i64) as i32
}

/// Apply Standard 3-note canon handoff and left-right symmetry inversion AFTER `harmony::harmonize`/`color_modes`.
/// Excludes `is_main` layers (as receivers/inversion targets), `motif.gliss`, and `mirror_relations` followers.
#[allow(clippy::too_many_arguments)]
pub fn apply_canon_and_symmetry(
    gaze: &GazeStructure,
    context: &RuleContext,
    scale: &ScaleEntry,
    progression: Option<&Progression>,
    layers: &mut [Layer],
    main_send_milli: u16,
    mirrors: &[[u32; 2]],
    explicit_rel_instrs: &BTreeSet<u32>,
) -> (usize, BTreeMap<u32, i16>, BTreeSet<usize>) {
    let mut responses = BTreeSet::new();
    let mut pan_overrides: BTreeMap<u32, i16> = BTreeMap::new();
    let mirror_followers: BTreeSet<u32> = mirrors.iter().map(|p| p[1]).collect();
    let d_per_oct = context.degrees.max(1);
    let mut changed_notes = 0_usize;

    let mut instr_layers: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for (li, l) in layers.iter().enumerate() {
        if let Some(ii) = l.origin.instruction_index
            && l.role != LayerRole::Rest
            && !l.events.is_empty()
            && l.origin.rule != "motif.gliss"
        {
            instr_layers.entry(ii).or_default().push(li);
        }
    }

    // 1. Standard 3-note canon handoff along gaze path
    let n_notes = 3_usize;
    let mut prev_motif: Option<Vec<i16>> = None;

    for hop in gaze.path.iter().take(K_MAX_RELAY) {
        let ii = hop.instruction_index;
        let Some(ls) = instr_layers.get(&ii) else {
            continue;
        };
        let can_modify = !mirror_followers.contains(&ii) && !explicit_rel_instrs.contains(&ii);

        if can_modify && let Some(ref motif) = prev_motif {
            for &li in ls {
                // Do not overwrite main melody (preserves main melody & free_line Q&A)
                if layers[li].send_milli == main_send_milli {
                    continue;
                }
                let [enter, leave] = layers[li].window;
                let mean_d = layer_mean_degree(&layers[li]);
                let mut in_win: Vec<usize> = layers[li]
                    .events
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| e.at >= enter && e.at < leave)
                    .map(|(k, _)| k)
                    .collect();
                in_win.truncate(n_notes.min(motif.len()));
                if let Some(&first_k) = in_win.first() {
                    let base_deg = layers[li].events[first_k].degree;
                    let mut prev_snapped: Option<i16> = None;
                    for (m_i, &ev_k) in in_win.iter().enumerate() {
                        let target = i32::from(base_deg) + i32::from(motif[m_i]);
                        let folded = fold_into_range(target, mean_d, d_per_oct);
                        let want_dir = if m_i > 0 {
                            (motif[m_i] - motif[m_i - 1]).signum()
                        } else {
                            0
                        };
                        let snapped = snap_degree(
                            folded,
                            prev_snapped,
                            want_dir,
                            layers[li].events[ev_k].at,
                            context,
                            scale,
                            progression,
                        );
                        if layers[li].events[ev_k].degree != snapped {
                            layers[li].events[ev_k].degree = snapped;
                            // Only the opening response changes.
                            responses.insert(li);
                            changed_notes += 1;
                        }
                        prev_snapped = Some(snapped);
                    }
                }
            }
        }

        // Extract 3-note motif from first layer of this instruction (main melody can serve as source!)
        let src_l = &layers[ls[0]];
        let [enter, leave] = src_l.window;
        let win_evs: Vec<&inku_onpu::Event> = src_l
            .events
            .iter()
            .filter(|e| e.at >= enter && e.at < leave)
            .take(n_notes)
            .collect();
        if win_evs.len() >= 2 {
            let d0 = win_evs[0].degree;
            prev_motif = Some(
                win_evs
                    .iter()
                    .map(|e| (e.degree - d0).clamp(-5, 5))
                    .collect(),
            );
        }
    }

    // 2. Left-right symmetry inversion + pan overrides (±650)
    let pan_sym: i16 = 650;
    for &[left_ii, right_ii] in &gaze.sym_pairs {
        pan_overrides.insert(left_ii, -pan_sym);
        pan_overrides.insert(right_ii, pan_sym);
        if let (Some(lls), Some(rls)) = (instr_layers.get(&left_ii), instr_layers.get(&right_ii)) {
            let axis = layer_mean_degree(&layers[lls[0]]);
            for &ri in rls {
                // Do not invert main melody
                if layers[ri].send_milli == main_send_milli {
                    continue;
                }
                let r_mean = layer_mean_degree(&layers[ri]);
                let is_pluck = layers[ri].voice_id.starts_with("pluck.");
                for e in &mut layers[ri].events {
                    let inv = 2 * axis - i32::from(e.degree);
                    let folded = fold_into_range(inv, r_mean, d_per_oct);
                    let snapped = snap_degree(folded, None, 0, e.at, context, scale, progression);
                    if e.degree != snapped {
                        e.degree = snapped;
                        changed_notes += 1;
                    }
                    if is_pluck {
                        e.velocity_milli = ((u32::from(e.velocity_milli) * 85) / 100) as u16;
                    }
                }
            }
        }
    }

    (changed_notes, pan_overrides, responses)
}

#[test]
fn polyline_endpoints_follow_the_canvas_axes() {
    assert_eq!(polyline_point(0.9, 0.25, 1820, 1024), [1638, 256]);
    assert_eq!(polyline_point(0.25, 0.9, 1024, 1820), [256, 1638]);
    assert_eq!(polyline_point(0.9, 0.25, 1024, 1024), [922, 256]);
}

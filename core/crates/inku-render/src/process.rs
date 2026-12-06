//! Drawing a mark in one making process (相の筆): a scraped mark (削り跡), a
//! reserve (塗り残し), and a mark drawn again (重ね描き).
//!
//! A scraped mark loses paint to the bands of a knife and nothing is added. A
//! reserve is not drawn: the paper keeps its shape bare under the marks that
//! cross it. A restated mark is drawn in several takes that lie thinly over
//! each other. Every one of them only changes how a mark is drawn, never where
//! it lies or how large it is.

use std::f64::consts::PI;

use inku_score::math::DetFloat;

use crate::determinism::hash01;
use crate::surface_geometry::point_in_polygon;
use crate::svg::{Element, closed_polyline_path, format_number};
use crate::types::{Instruction, Point, Process, Seed};

/// How many takes a restated mark is drawn in.
pub(crate) const TAKES: u16 = crate::types::RESTATED_TAKES;
/// The opacity of each take; three takes over each other come near one full mark.
pub(crate) const TAKE_OPACITY: f64 = 0.42;
/// How far, in canvas units, a later take lies beside the first.
const TAKE_OFFSET_UNITS: f64 = 0.0045;
/// The same offset as a share of the mark's shorter side, for large marks.
const TAKE_OFFSET_OF_SIZE: f64 = 0.03;
/// A scraped mark whose paint and residue keep less than this share of its box
/// reads as gone, not scraped.
const RESIDUE_SHARE_FLOOR: f64 = 0.05;
/// A reserve that covers more than this share of another mark's box nearly
/// erases that mark.
pub(crate) const COVERED_SHARE_CEILING: f64 = 0.5;
/// The most knife passes one mark gets, so a long thin mark stays bounded.
const MAX_PASSES: usize = 512;
/// The most edge pairs one cluster of overlapping reserves may test.
const MAX_UNION_PAIRS: usize = 30_000_000;

/// The process a mark is drawn in. A Compat export draws every mark as if it
/// named none (P4b gives Compat its own forms), and an arc of a closed pair
/// drops it (`dropped`).
pub(crate) fn effective(instruction: &Instruction, compat: bool, dropped: bool) -> Option<Process> {
    if compat || dropped {
        None
    } else {
        instruction.process
    }
}

/// The offset of one take of a restated mark; later takes lie on both sides of
/// the first, so the bundle keeps the mark's place.
pub(crate) fn take_offset(take: u16, seed: Seed, unit: f64, size: f64) -> Point {
    if take == 0 {
        return Point::new(0.0, 0.0);
    }
    let angle = hash01(0, seed, "process-take-direction") * 2.0 * PI
        + if take.is_multiple_of(2) { PI } else { 0.0 };
    let distance =
        (unit * TAKE_OFFSET_UNITS).max(size * TAKE_OFFSET_OF_SIZE) * f64::from(take.div_ceil(2));
    Point::new(angle.dcos() * distance, angle.dsin() * distance)
}

/// The box of a line or a free line, in pixels, from its ends; a free line's
/// course wanders, so its box is widened by a third of its length.
pub(crate) fn open_bbox(from: Point, to: Point, free: bool, unit: f64) -> (f64, f64, f64, f64) {
    let length = ((to.x - from.x).powi(2) + (to.y - from.y).powi(2)).sqrt();
    let pad = if free { length * 0.35 } else { unit * 0.012 };
    let (x0, y0) = (from.x.min(to.x) - pad, from.y.min(to.y) - pad);
    let (x1, y1) = (from.x.max(to.x) + pad, from.y.max(to.y) + pad);
    (x0, y0, x1 - x0, y1 - y0)
}

/// The region of the masks this module writes: the paper and as much again on
/// every side, as the surface masks do, so paint beside the paper is kept.
pub(crate) fn mask_region(paper: [f64; 4]) -> [f64; 4] {
    let (width, height) = (paper[2] - paper[0], paper[3] - paper[1]);
    [
        paper[0] - width,
        paper[1] - height,
        paper[2] + width,
        paper[3] + height,
    ]
}

fn alpha_mask(id: &str, region: [f64; 4]) -> Element {
    let [x0, y0, x1, y1] = region;
    Element::new("mask")
        .attr("id", id)
        .attr("maskUnits", "userSpaceOnUse")
        .attr("x", format_number(x0))
        .attr("y", format_number(y0))
        .attr("width", format_number(x1 - x0))
        .attr("height", format_number(y1 - y0))
        .attr("style", "mask-type:alpha")
}

fn rectangle(region: [f64; 4]) -> String {
    let [x0, y0, x1, y1] = region;
    closed_polyline_path(&[
        Point::new(x0, y0),
        Point::new(x1, y0),
        Point::new(x1, y1),
        Point::new(x0, y1),
    ])
}

/// One pass of the knife. `across` is the band's two edges along the
/// direction at right angles to the drag, `start` and `end` where the knife
/// touches down and lifts, and the gaps the ridges of paint it leaves on
/// either side.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ScrapeBand {
    pub(crate) pass: i64,
    pub(crate) across: (f64, f64),
    pub(crate) start: f64,
    pub(crate) end: f64,
    pub(crate) gap_before: f64,
    pub(crate) gap_after: f64,
}

/// The knife's direction and passes over one mark's box. Both the mask of a
/// Display, Editable or Live export and the Compat export draw their bands
/// from this one list; the waver of the band edges and the residue lines are
/// the mask's own.
#[derive(Clone, Debug)]
pub(crate) struct ScrapeBands {
    pub(crate) center: Point,
    pub(crate) along: Point,
    pub(crate) across: Point,
    pub(crate) bands: Vec<ScrapeBand>,
}

impl ScrapeBands {
    fn at(&self, s: f64, t: f64) -> Point {
        Point::new(
            self.center.x + self.along.x * s + self.across.x * t,
            self.center.y + self.along.y * s + self.across.y * t,
        )
    }
}

/// The passes of a knife over a box: each takes the paint off a band, the
/// narrow ridges between passes and the ends a pass stops short of keep it.
/// A band is at most a third of the box's shorter side wide, so a small mark
/// is not covered by one band.
pub(crate) fn scrape_bands(bbox: (f64, f64, f64, f64), seed: Seed, unit: f64) -> ScrapeBands {
    let (x, y, width, height) = bbox;
    let center = Point::new(x + width / 2.0, y + height / 2.0);
    let reach = (width * width + height * height).sqrt() / 2.0 + unit * 0.01;
    let short = width.min(height);
    let angle = hash01(0, seed, "process-scrape-angle") * PI;
    let along = Point::new(angle.dcos(), angle.dsin());
    let across = Point::new(-angle.dsin(), angle.dcos());
    let mut bands = Vec::new();
    let mut t = -reach;
    let mut pass = 0_i64;
    let mut previous_gap = unit;
    while t < reach && bands.len() < MAX_PASSES {
        pass += 1;
        let band = (unit * (0.022 + 0.03 * hash01(pass, seed, "process-scrape-band")))
            .min(short / 3.0)
            .max(unit * 0.002);
        let ridge = unit * (0.002 + 0.02 * hash01(pass, seed, "process-scrape-ridge").powi(2));
        // A pass may start late or stop short, leaving the paint at its ends.
        let start = -reach + reach * 0.9 * hash01(pass, seed, "process-scrape-start").dpowf(1.6);
        let end = reach - reach * 0.9 * hash01(pass, seed, "process-scrape-end").dpowf(1.6);
        bands.push(ScrapeBand {
            pass,
            across: (t, t + band),
            start,
            end,
            gap_before: previous_gap,
            gap_after: ridge,
        });
        previous_gap = ridge;
        t += band + ridge;
    }
    ScrapeBands {
        center,
        along,
        across,
        bands,
    }
}

/// The outline of one band as the mask cuts it: its edges waver along the
/// drag, by less than half of the ridge beside them, so two bands never meet.
fn band_outline(bands: &ScrapeBands, band: &ScrapeBand, seed: Seed) -> Vec<Point> {
    let (t0, t1) = band.across;
    let width = t1 - t0;
    let samples = 9_i64;
    let limit = band.gap_before.min(band.gap_after) * 0.45;
    let edge = |side: i64, k: i64| {
        let wobble = hash01(
            band.pass * 1000 + side * 100 + k,
            seed,
            "process-scrape-edge",
        ) - 0.5;
        (width * 0.22 * wobble).clamp(-limit, limit)
    };
    let mut outline = Vec::new();
    for k in 0..=samples {
        let s = band.start + (band.end - band.start) * k as f64 / samples as f64;
        outline.push(bands.at(s, t0 + edge(0, k)));
    }
    outline.push(bands.at(band.end + width * 0.15, (t0 + t1) / 2.0));
    for k in (0..=samples).rev() {
        let s = band.start + (band.end - band.start) * k as f64 / samples as f64;
        outline.push(bands.at(s, t1 + edge(1, k)));
    }
    outline.push(bands.at(band.start - width * 0.1, (t0 + t1) / 2.0));
    outline
}

fn polygon_area(points: &[Point]) -> f64 {
    let mut sum = 0.0;
    for index in 0..points.len() {
        let (a, b) = (points[index], points[(index + 1) % points.len()]);
        sum += a.x * b.y - b.x * a.y;
    }
    sum.abs() / 2.0
}

fn in_box(point: Point, bbox: (f64, f64, f64, f64)) -> bool {
    point.x >= bbox.0
        && point.x <= bbox.0 + bbox.2
        && point.y >= bbox.1
        && point.y <= bbox.1 + bbox.3
}

/// What a scraping leaves of a mark, as an alpha mask: the whole region stays
/// white except the bands, and thin broken residue lines lie in the bands.
/// Nothing is added to the mark. Also returns the share of the mark's box the
/// mask keeps, from a grid of samples, so a scraping that leaves too little
/// can be reported.
pub(crate) fn scrape_mask(
    id: &str,
    bbox: (f64, f64, f64, f64),
    seed: Seed,
    region: [f64; 4],
    unit: f64,
) -> (Element, f64) {
    let bands = scrape_bands(bbox, seed, unit);
    let mut kept = rectangle(region);
    let mut outlines = Vec::with_capacity(bands.bands.len());
    let mut residue = String::new();
    let mut residue_area = 0.0;
    for band in &bands.bands {
        let outline = band_outline(&bands, band, seed);
        kept.push(' ');
        kept.push_str(&closed_polyline_path(&outline));
        let (t0, t1) = band.across;
        let width = t1 - t0;
        let lines = (width / (unit * 0.004)).floor() as i64;
        for line in 0..lines {
            let index = band.pass * 64 + line;
            if hash01(index, seed, "process-scrape-residue") > 0.45 {
                continue;
            }
            let mid = t0 + width * (line as f64 + 0.5) / lines as f64;
            let half = unit * (0.0004 + 0.0011 * hash01(index, seed, "process-scrape-thin"));
            let mut s = band.start
                + (band.end - band.start) * 0.3 * hash01(index, seed, "process-scrape-from");
            let mut piece = 0_i64;
            while s < band.end {
                piece += 1;
                let key = index * 97 + piece;
                let length = unit * (0.01 + 0.07 * hash01(key, seed, "process-scrape-length"));
                let s1 = (s + length).min(band.end);
                let points = [
                    bands.at(s, mid),
                    bands.at(s + (s1 - s) * 0.3, mid - half),
                    bands.at(s1, mid),
                    bands.at(s + (s1 - s) * 0.6, mid + half),
                ];
                if in_box(points[0], bbox) {
                    residue_area += polygon_area(&points);
                }
                residue.push_str(&closed_polyline_path(&points));
                residue.push(' ');
                s = s1 + unit * (0.004 + 0.03 * hash01(key, seed, "process-scrape-gap"));
            }
        }
        outlines.push(outline);
    }
    let mut mask = alpha_mask(id, region);
    mask.push(
        Element::new("path")
            .attr("d", kept)
            .attr("fill", "white")
            .attr("fill-rule", "evenodd"),
    );
    if !residue.is_empty() {
        mask.push(
            Element::new("path")
                .attr("d", residue.trim_end().to_owned())
                .attr("fill", "white"),
        );
    }
    // The share of the box the mask keeps: samples outside every band, and the
    // residue's area.
    let grid = 24_usize;
    let mut kept_samples = 0_usize;
    for row in 0..grid {
        for column in 0..grid {
            let point = Point::new(
                bbox.0 + bbox.2 * (column as f64 + 0.5) / grid as f64,
                bbox.1 + bbox.3 * (row as f64 + 0.5) / grid as f64,
            );
            if !outlines
                .iter()
                .any(|outline| point_in_polygon(point, outline))
            {
                kept_samples += 1;
            }
        }
    }
    let area = (bbox.2 * bbox.3).max(f64::EPSILON);
    let share = kept_samples as f64 / (grid * grid) as f64 + residue_area / area;
    (mask, share)
}

/// Whether a scraping that keeps `share` of the box leaves too little.
pub(crate) fn residue_is_small(share: f64) -> bool {
    share < RESIDUE_SHARE_FLOOR
}

/// The reserves of a work, melted into pieces that do not overlap: the
/// outlines of the reserved marks, where several overlap as trapezoids of
/// their union. Pieces never overlap, so one evenodd path holds them all.
#[derive(Clone, Debug)]
pub(crate) struct ReserveUnion {
    pieces: Vec<Piece>,
    bbox: (f64, f64, f64, f64),
}

#[derive(Clone, Debug)]
struct Piece {
    points: Vec<Point>,
    bbox: (f64, f64, f64, f64),
}

fn points_bbox(points: &[Point]) -> (f64, f64, f64, f64) {
    let (mut x0, mut y0, mut x1, mut y1) = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    for point in points {
        x0 = x0.min(point.x);
        y0 = y0.min(point.y);
        x1 = x1.max(point.x);
        y1 = y1.max(point.y);
    }
    (x0, y0, x1 - x0, y1 - y0)
}

fn boxes_meet(a: (f64, f64, f64, f64), b: (f64, f64, f64, f64)) -> bool {
    a.0 <= b.0 + b.2 && b.0 <= a.0 + a.2 && a.1 <= b.1 + b.3 && b.1 <= a.1 + a.3
}

fn signed_area(points: &[Point]) -> f64 {
    let mut sum = 0.0;
    for index in 0..points.len() {
        let (a, b) = (points[index], points[(index + 1) % points.len()]);
        sum += a.x * b.y - b.x * a.y;
    }
    sum / 2.0
}

#[derive(Clone, Copy)]
struct Edge {
    a: Point,
    b: Point,
}

impl Edge {
    fn x(self, y: f64) -> f64 {
        self.a.x + (self.b.x - self.a.x) * ((y - self.a.y) / (self.b.y - self.a.y))
    }

    fn winding(self) -> i32 {
        if self.b.y > self.a.y { 1 } else { -1 }
    }
}

/// The union of contours that all wind the same way, as trapezoids between
/// the heights where an edge starts, ends or crosses another. Where an edge
/// order is constant inside a band, the paint is where the winding is not 0.
fn union_trapezoids(contours: &[&[Point]]) -> Option<Vec<Vec<Point>>> {
    let mut edges = Vec::new();
    let mut levels = Vec::new();
    for contour in contours {
        for index in 0..contour.len() {
            let (a, b) = (contour[index], contour[(index + 1) % contour.len()]);
            levels.push(a.y);
            if a.y != b.y {
                edges.push(Edge { a, b });
            }
        }
    }
    let pairs = edges.len().checked_mul(edges.len().saturating_sub(1))? / 2;
    if pairs > MAX_UNION_PAIRS {
        return None;
    }
    for (i, first) in edges.iter().enumerate() {
        for second in &edges[i + 1..] {
            let (dx, dy) = (first.b.x - first.a.x, first.b.y - first.a.y);
            let (ex, ey) = (second.b.x - second.a.x, second.b.y - second.a.y);
            let den = dx * ey - dy * ex;
            if !den.is_finite() {
                return None;
            }
            if den == 0.0 {
                continue;
            }
            let (x, y) = (second.a.x - first.a.x, second.a.y - first.a.y);
            let t = (x * ey - y * ex) / den;
            let u = (x * dy - y * dx) / den;
            if (0.0..1.0).contains(&t) && (0.0..1.0).contains(&u) {
                levels.push(first.a.y + t * dy);
            }
        }
    }
    levels.sort_by(f64::total_cmp);
    levels.dedup();
    let mut output = Vec::new();
    for band in levels.windows(2) {
        let y = band[0] + (band[1] - band[0]) / 2.0;
        if y == band[0] || y == band[1] {
            continue;
        }
        let mut active = edges
            .iter()
            .copied()
            .filter(|edge| y > edge.a.y.min(edge.b.y) && y < edge.a.y.max(edge.b.y))
            .collect::<Vec<_>>();
        active.sort_by(|a, b| a.x(y).total_cmp(&b.x(y)));
        let mut winding = 0_i32;
        let mut left: Option<Edge> = None;
        for edge in active {
            let before = winding;
            winding += edge.winding();
            if before == 0 && winding != 0 {
                left = Some(edge);
            } else if before != 0
                && winding == 0
                && let Some(left) = left.take()
                && left.x(y) < edge.x(y)
            {
                output.push(vec![
                    Point::new(left.x(band[0]), band[0]),
                    Point::new(edge.x(band[0]), band[0]),
                    Point::new(edge.x(band[1]), band[1]),
                    Point::new(left.x(band[1]), band[1]),
                ]);
            }
        }
    }
    Some(output)
}

impl ReserveUnion {
    /// Melt the reserved outlines. A contour that no one can fill (fewer than
    /// three points or one that is not finite) is left out, and so is a cluster
    /// of overlapping contours too large to melt within the work limit.
    pub(crate) fn new(contours: &[Vec<Point>]) -> Option<Self> {
        let mut shapes: Vec<Vec<Point>> = Vec::new();
        for contour in contours {
            if contour.len() < 3
                || contour
                    .iter()
                    .any(|point| !point.x.is_finite() || !point.y.is_finite())
            {
                continue;
            }
            let mut points = contour.clone();
            if signed_area(&points) < 0.0 {
                points.reverse();
            }
            shapes.push(points);
        }
        let boxes = shapes.iter().map(|s| points_bbox(s)).collect::<Vec<_>>();
        // Clusters of contours whose boxes meet; the rest stand alone.
        let mut cluster = (0..shapes.len()).collect::<Vec<_>>();
        fn root(cluster: &mut [usize], mut index: usize) -> usize {
            while cluster[index] != index {
                cluster[index] = cluster[cluster[index]];
                index = cluster[index];
            }
            index
        }
        for i in 0..shapes.len() {
            for j in i + 1..shapes.len() {
                if boxes_meet(boxes[i], boxes[j]) {
                    let (a, b) = (root(&mut cluster, i), root(&mut cluster, j));
                    if a != b {
                        cluster[b.max(a)] = b.min(a);
                    }
                }
            }
        }
        let mut groups: std::collections::BTreeMap<usize, Vec<usize>> = Default::default();
        for index in 0..shapes.len() {
            let key = root(&mut cluster, index);
            groups.entry(key).or_default().push(index);
        }
        let mut pieces = Vec::new();
        for members in groups.into_values() {
            if let [only] = members.as_slice() {
                pieces.push(Piece {
                    bbox: boxes[*only],
                    points: shapes[*only].clone(),
                });
                continue;
            }
            let contours = members
                .iter()
                .map(|&index| shapes[index].as_slice())
                .collect::<Vec<_>>();
            let Some(trapezoids) = union_trapezoids(&contours) else {
                continue;
            };
            for points in trapezoids {
                pieces.push(Piece {
                    bbox: points_bbox(&points),
                    points,
                });
            }
        }
        if pieces.is_empty() {
            return None;
        }
        let all = pieces
            .iter()
            .flat_map(|piece| piece.points.iter().copied())
            .collect::<Vec<_>>();
        Some(Self {
            bbox: points_bbox(&all),
            pieces,
        })
    }

    /// The paper with the reserves left out, as an alpha mask.
    pub(crate) fn mask(&self, id: &str, region: [f64; 4]) -> Element {
        let mut d = rectangle(region);
        for piece in &self.pieces {
            d.push(' ');
            d.push_str(&closed_polyline_path(&piece.points));
        }
        let mut mask = alpha_mask(id, region);
        mask.push(
            Element::new("path")
                .attr("d", d)
                .attr("fill", "white")
                .attr("fill-rule", "evenodd"),
        );
        mask
    }

    /// Whether a box, widened by `margin` for the ink that spreads past a
    /// mark, meets the union's box.
    pub(crate) fn meets(&self, bbox: (f64, f64, f64, f64), margin: f64) -> bool {
        boxes_meet(
            self.bbox,
            (
                bbox.0 - margin,
                bbox.1 - margin,
                bbox.2 + 2.0 * margin,
                bbox.3 + 2.0 * margin,
            ),
        )
    }

    /// The share of a box the reserves cover, from a grid of samples.
    pub(crate) fn covered_share(&self, bbox: (f64, f64, f64, f64)) -> f64 {
        if !boxes_meet(self.bbox, bbox) {
            return 0.0;
        }
        let grid = 16_usize;
        let mut covered = 0_usize;
        for row in 0..grid {
            for column in 0..grid {
                let point = Point::new(
                    bbox.0 + bbox.2 * (column as f64 + 0.5) / grid as f64,
                    bbox.1 + bbox.3 * (row as f64 + 0.5) / grid as f64,
                );
                if self.pieces.iter().any(|piece| {
                    in_box(point, piece.bbox) && point_in_polygon(point, &piece.points)
                }) {
                    covered += 1;
                }
            }
        }
        covered as f64 / (grid * grid) as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scraping_is_small_below_five_per_cent_of_the_box() {
        assert!(residue_is_small(0.0));
        assert!(residue_is_small(0.049));
        assert!(!residue_is_small(0.05));
        assert!(!residue_is_small(0.3));
    }

    #[test]
    fn the_knife_keeps_a_share_of_every_box_well_above_the_floor() {
        // The bands are at most a third of the short side wide and leave
        // ridges and ends, so a mark of any size or shape keeps its paint.
        let unit = 1000.0;
        for (w, h) in [
            (300.0, 300.0),
            (800.0, 10.0),
            (50.0, 50.0),
            (5.0, 5.0),
            (900.0, 900.0),
        ] {
            for seed in 0..40 {
                let (_, share) = scrape_mask(
                    "m",
                    (100.0, 100.0, w, h),
                    seed,
                    [0.0, 0.0, 3000.0, 3000.0],
                    unit,
                );
                assert!(!residue_is_small(share), "{w}x{h} seed {seed}: {share}");
            }
        }
    }

    #[test]
    fn the_bands_never_overlap_so_no_paint_returns() {
        let unit = 1000.0;
        for seed in 0..40 {
            let bands = scrape_bands((100.0, 100.0, 400.0, 300.0), seed, unit);
            for pair in bands.bands.windows(2) {
                assert!(pair[0].across.1 < pair[1].across.0);
            }
            let outlines = bands
                .bands
                .iter()
                .map(|band| band_outline(&bands, band, seed))
                .collect::<Vec<_>>();
            for (index, outline) in outlines.iter().enumerate() {
                for later in &outlines[index + 1..] {
                    assert!(
                        outline.iter().all(|point| !point_in_polygon(*point, later))
                            && later.iter().all(|point| !point_in_polygon(*point, outline)),
                        "seed {seed}: two bands overlap"
                    );
                }
            }
        }
    }

    #[test]
    fn overlapping_contours_melt_into_pieces_that_do_not_overlap() {
        let circle = |cx: f64, cy: f64, r: f64| {
            (0..64)
                .map(|k| {
                    let a = std::f64::consts::TAU * f64::from(k) / 64.0;
                    Point::new(cx + r * a.dcos(), cy + r * a.dsin())
                })
                .collect::<Vec<_>>()
        };
        // One counterclockwise, one clockwise: the union ignores the winding.
        let mut second = circle(130.0, 100.0, 50.0);
        second.reverse();
        let union = ReserveUnion::new(&[circle(100.0, 100.0, 50.0), second]).unwrap();
        // Every sampled point is covered once or not at all.
        for y in 40..160 {
            for x in 40..190 {
                let point = Point::new(f64::from(x) + 0.37, f64::from(y) + 0.41);
                let covering = union
                    .pieces
                    .iter()
                    .filter(|piece| point_in_polygon(point, &piece.points))
                    .count();
                let inside = [(100.0, 50.0), (130.0, 50.0)]
                    .iter()
                    .any(|(cx, r)| (point.x - cx).dhypot(point.y - 100.0) < r - 0.5);
                let outside = [(100.0, 50.0), (130.0, 50.0)]
                    .iter()
                    .all(|(cx, r)| (point.x - cx).dhypot(point.y - 100.0) > r + 0.5);
                assert!(covering <= 1, "{x},{y}: {covering}");
                if inside {
                    assert_eq!(covering, 1, "{x},{y}");
                }
                if outside {
                    assert_eq!(covering, 0, "{x},{y}");
                }
            }
        }
    }
}

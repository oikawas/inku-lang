//! Density inside a single mark. Measure in its unturned axes, then place
//! the ramp in the same space as the ink it modulates.
use std::rc::Rc;

use crate::affine::AffineTransform;
use crate::geometry::point_to_pixels;
use crate::types::{Primitive, SvgProfile};
use inku_score::FadeWithin;
use inku_score::math::DetFloat;

use crate::determinism::hash01;
use crate::mark_geometry::MarkGeometry;
use crate::marks::MarkContext;
use crate::svg::{Element, format_number as n};
use crate::types::{Instruction, Point, Weight};

#[derive(Clone)]
pub(crate) struct Field {
    dir: u8,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    seed: i128,
    to_ink: AffineTransform,
    margin: f64,
    streak: Option<f64>,
    /// The contour a masked outward fade follows (I-871), in the unturned axes.
    outline: Option<Rc<Outline>>,
}
/// A face that is not round, each part of it seen once from its centre.
struct Outline {
    points: Vec<Point>,
    centre: Point,
}
const HOLD_LINE: f64 = 0.08;
const HOLD_OUT: f64 = 0.15;

impl Field {
    fn hold(&self) -> f64 {
        if self.dir == 4 { HOLD_OUT } else { HOLD_LINE }
    }
    pub(crate) fn density_t(&self, t: f64) -> f64 {
        let u = ((t - self.hold()) / (1.0 - self.hold())).clamp(0.0, 1.0);
        (1.0 - u).dpowf(1.25)
    }
    pub(crate) fn t(&self, p: Point) -> f64 {
        let w = (self.x1 - self.x0).max(f64::EPSILON);
        let h = (self.y1 - self.y0).max(f64::EPSILON);
        match self.dir {
            0 => (p.x - self.x0) / w,
            1 => (self.x1 - p.x) / w,
            2 => (p.y - self.y0) / h,
            3 => (self.y1 - p.y) / h,
            _ => ((p.x - (self.x0 + self.x1) / 2.0) / (w / 2.0))
                .dhypot((p.y - (self.y0 + self.y1) / 2.0) / (h / 2.0)),
        }
        .clamp(0.0, 1.0)
    }
    pub(crate) fn local(&self, p: Point) -> Point {
        let m = self.to_ink;
        let (x, y) = (p.x - m.e, p.y - m.f);
        let det = m.a * m.d - m.b * m.c;
        Point::new((m.d * x - m.c * y) / det, (m.a * y - m.b * x) / det)
    }
    pub(crate) fn placed(&self, p: Point) -> Point {
        self.to_ink.apply(p)
    }
    pub(crate) fn mark_density(&self, a: Point, p: Point, b: Point, u: f64) -> f64 {
        let (a, p, b) = (self.local(a), self.local(p), self.local(b));
        // A long ramp with small steps; a mark that reaches the far end of
        // the face is gone, so that no straight edge is left there.
        let far = self.t(a).max(self.t(b)).max(self.t(p));
        let x = ((self.t(p) + far) / 2.0 + (u - 0.5) * 0.22).clamp(0.0, 1.0);
        let body = 1.0 - x * x * (3.0 - 2.0 * x);
        body * ((1.0 - far) / 0.16).clamp(0.0, 1.0)
    }
}
impl Field {
    pub(crate) fn outward(&self) -> bool {
        self.dir == 4
    }
    /// Local angle along which the fade runs (directional fades).
    pub(crate) fn heading(&self) -> f64 {
        use std::f64::consts::{FRAC_PI_2, PI};
        [0.0, PI, FRAC_PI_2, -FRAC_PI_2, 0.0][usize::from(self.dir)]
    }
    pub(crate) fn bounds(&self) -> (f64, f64, f64, f64) {
        (self.x0, self.y0, self.x1, self.y1)
    }
}
fn native(i: &Instruction, face: bool) -> bool {
    face && matches!(i.weight, Weight::OilPastel | Weight::PaintingKnife) && !textured(i)
}
fn textured(i: &Instruction) -> bool {
    i.surface
        .as_ref()
        .is_some_and(|s| crate::surfaces::is_named_texture(s.texture))
}

impl Field {
    fn measure(
        i: &Instruction,
        c: MarkContext<'_>,
        points: &[Point],
        baked: bool,
        pad: f64,
    ) -> Option<Self> {
        let dir = match i.fade_within? {
            FadeWithin::LeftToRight => 0,
            FadeWithin::RightToLeft => 1,
            FadeWithin::TopToBottom => 2,
            FadeWithin::BottomToTop => 3,
            FadeWithin::Outward => 4,
        };
        let pivot = point_to_pixels(
            crate::planning::instruction_anchor_on_canvas(i, Some(c.canvas)),
            c.canvas,
        );
        let m = c.geometry_transform.compose(AffineTransform::around(
            pivot,
            1.,
            1.,
            i.rotation.unwrap_or_default(),
            Point::new(0., 0.),
        ));
        if (m.a * m.d - m.b * m.c).abs() < f64::EPSILON {
            return None;
        }
        let mut f = Self {
            dir,
            x0: f64::MAX,
            y0: f64::MAX,
            x1: f64::MIN,
            y1: f64::MIN,
            seed: c.seed_for(i),
            to_ink: m,
            margin: crate::marks::mark_width(i, c.canvas),
            streak: None,
            outline: None,
        };
        for &point in points {
            let p = if baked { f.local(point) } else { point };
            f.x0 = f.x0.min(p.x - pad);
            f.y0 = f.y0.min(p.y - pad);
            f.x1 = f.x1.max(p.x + pad);
            f.y1 = f.y1.max(p.y + pad);
        }
        if f.x0 >= f.x1 || f.y0 >= f.y1 {
            return None;
        }
        // A stroke fades by distance along the paper, not across its narrow width.
        if f.outward() && is_run(i) {
            let (x, y) = ((f.x0 + f.x1) * 0.5, (f.y0 + f.y1) * 0.5);
            let radius = points
                .iter()
                .map(|&p| {
                    let p = if baked { f.local(p) } else { p };
                    (p.x - x).dhypot(p.y - y)
                })
                .fold(0.0, f64::max)
                + pad;
            f.x0 = x - radius;
            f.x1 = x + radius;
            f.y0 = y - radius;
            f.y1 = y + radius;
        }
        // Oil pastel and the painting knife lay their own marks by the fade
        // and keep to the box.
        if f.outward()
            && !native(i, true)
            && !is_run(i)
            && !matches!(i.primitive, Primitive::Circle | Primitive::Ellipse)
        {
            let local = points
                .iter()
                .map(|&p| if baked { f.local(p) } else { p })
                .collect();
            f.outline = Outline::new(local).map(Rc::new);
        }
        if matches!(i.weight, Weight::Gouache | Weight::OilPaint) {
            let mut paper = i.clone();
            paper.rotation = None;
            let page = points
                .iter()
                .map(|&p| if baked { p } else { f.placed(p) })
                .collect::<Vec<_>>();
            f.streak = crate::brush_dir::angle(&paper, c, &page, f.seed).map(|a| {
                let (s, co) = a.dsin_cos();
                (m.a * s - m.b * co).datan2(m.d * co - m.c * s)
            });
        }
        Some(f)
    }
    pub(crate) fn for_fill(i: &Instruction, c: MarkContext<'_>, points: &[Point]) -> Option<Self> {
        if i.fade_within.is_none() || !native(i, true) || c.profile == SvgProfile::Compat {
            return None;
        }
        // The face as drawn may go past the paper; the fade keeps to the
        // stated face (I-866).
        let stated = crate::page_edge::bleeds(i, c)
            .then(|| stated_face(i, c))
            .flatten();
        let points = stated.as_deref().unwrap_or(points);
        let baked = i.is_outline_face()
            || !c.geometry_transform.is_identity()
            || i.stroke_width.is_some()
            || i.ring_width().is_some()
            || (i.primitive == Primitive::Arc && i.arc_form.is_none());
        let mut f = Self::measure(i, c, points, baked, 0.)?;
        if !baked {
            f.to_ink = AffineTransform::identity();
        }
        Some(f)
    }
    pub(crate) fn mask(
        i: &Instruction,
        g: MarkGeometry,
        c: MarkContext<'_>,
        connected: Option<&[Point]>,
        obstacles: &[crate::free_line::Obstacle],
    ) -> Option<Self> {
        if i.fade_within.is_none() || c.profile == SvgProfile::Compat {
            return None;
        }
        let half = crate::marks::mark_width(i, c.canvas) * 0.5;
        if let Some(width) = i.ring_width()
            && let Some(line) = crate::marks::ring_line(i, g, c)
        {
            if native(i, true) {
                return None;
            }
            return Self::measure(i, c, &band_points(i, c, &line, [width; 2]), true, 0.);
        }
        match g {
            MarkGeometry::Line { from, to } | MarkGeometry::FreeLine { from, to } => {
                if i.is_outline_face() {
                    if native(i, crate::accepted_fills::solid_fill(i)) {
                        return None;
                    }
                    return Self::measure(
                        i,
                        c,
                        &crate::surface_geometry::stated_contour(g, i, c)?,
                        true,
                        0.,
                    );
                }
                if native(i, i.stroke_width.is_some()) {
                    return None;
                }
                if i.path.is_none()
                    && i.stroke_width.is_none()
                    && let Some(line) = connected
                {
                    return Self::measure(i, c, line, true, half);
                }
                let line = crate::marks::stated_centerline(i, from, to, c, obstacles);
                if let Some(width) = i.stroke_width {
                    Self::measure(i, c, &band_points(i, c, &line, width), true, 0.)
                } else {
                    Self::measure(i, c, &line, true, half)
                }
            }
            MarkGeometry::Arc(arc) => {
                let face = i.arc_form.is_some() && crate::accepted_fills::solid_fill(i);
                if native(i, face) {
                    return None;
                }
                let points = crate::marks::performed_arc_centerline(i, arc, c);
                Self::measure(i, c, &points, true, if face { 0. } else { half })
            }
            _ => {
                if native(i, crate::accepted_fills::solid_fill(i)) {
                    return None;
                }
                let points = crate::surface_geometry::stated_contour(g, i, c)?;
                Self::measure(i, c, &points, !c.geometry_transform.is_identity(), 0.)
            }
        }
    }
    pub(crate) fn pair(i: &Instruction, c: MarkContext<'_>, points: &[Point]) -> Option<Self> {
        if c.profile == SvgProfile::Compat || native(i, true) {
            return None;
        }
        Self::measure(i, c, points, true, 0.)
    }
}

/// The points of both banks of a line with width.
fn band_points(i: &Instruction, c: MarkContext<'_>, line: &[Point], width: [f64; 2]) -> Vec<Point> {
    let ratio = if i.weight == Weight::TechnicalPen {
        crate::band::TECHNICAL_OUTLINE
    } else {
        crate::band::STANDARD_OUTLINE
    };
    let unit = c.canvas.unit();
    crate::band::rings(line, width, unit, unit * ratio)
        .into_iter()
        .flatten()
        .collect()
}

/// The face or band a fill paints, as stated.
fn stated_face(i: &Instruction, c: MarkContext<'_>) -> Option<Vec<Point>> {
    let geometry = MarkGeometry::of(i).ok()?;
    if let Some(width) = i.ring_width()
        && let Some(line) = crate::marks::ring_line(i, geometry, c)
    {
        return Some(band_points(i, c, &line, [width; 2]));
    }
    match (i.stroke_width, geometry) {
        (Some(width), MarkGeometry::Line { from, to } | MarkGeometry::FreeLine { from, to })
            if !i.is_outline_face() =>
        {
            let line = crate::marks::stated_centerline(i, from, to, c, &[]);
            Some(band_points(i, c, &line, width))
        }
        _ => crate::surface_geometry::stated_contour(geometry, i, c),
    }
}

fn is_run(i: &Instruction) -> bool {
    !i.is_outline_face()
        && matches!(
            i.primitive,
            Primitive::Line | Primitive::FreeLine | Primitive::Arc
        )
}

pub(crate) fn apply(
    mark: Element,
    field: Option<Field>,
    i: &Instruction,
    c: MarkContext<'_>,
    part: &str,
) -> Element {
    let Some(mut f) = field else { return mark };
    // Expand only across the ramp. Its stops still sit at the measured ends.
    // Both the noise filter and its source must cover the full hand movement.
    if !f.outward() && is_run(i) {
        let extra = 0.02 * c.canvas.unit() + f.margin;
        if f.dir < 2 {
            f.y0 -= extra;
            f.y1 += extra;
        } else {
            f.x0 -= extra;
            f.x1 += extra;
        }
    }
    let kind = if !f.outward() || is_run(i) {
        "linear"
    } else if matches!(i.primitive, Primitive::Circle | Primitive::Ellipse) {
        "round"
    } else {
        "box"
    };
    let id = format!(
        "fade-{kind}-{part}-{}-{}",
        c.instruction_index, c.mark_index
    );
    let unit = c.canvas.unit();
    let mask = match i.weight {
        Weight::Chalk | Weight::Pencil | Weight::Crayon => shifted_mask(&f, &id, unit),
        Weight::OilPastel if !textured(i) => shifted_mask(&f, &id, unit),
        Weight::Gouache | Weight::OilPaint => stretched_mask(&f, &id, unit),
        _ => gradient_mask(&f, &id, 1.),
    };
    wrap(mark, mask, f, &id)
}
fn wrap(mark: Element, mask: Element, f: Field, id: &str) -> Element {
    let mut defs = Element::new("defs");
    if f.to_ink.is_identity() {
        defs.push(mask);
    } else {
        let m = f.to_ink;
        let mut turned = Element::new("g").attr(
            "transform",
            format!("matrix({} {} {} {} {} {})", m.a, m.b, m.c, m.d, m.e, m.f),
        );
        for child in mask.children() {
            turned.push(child.clone());
        }
        let mut outer = mask_element(&f, id);
        outer.push(turned);
        defs.push(outer);
    }
    let mut holder = Element::new("g").attr("mask", format!("url(#{id})"));
    holder.push(mark);
    let mut group = Element::new("g");
    group.push(defs);
    group.push(holder);
    group
}
pub(crate) fn pastel_base(base: Element, f: Field, id: &str) -> Element {
    wrap(base, gradient_mask(&f, id, 2.), f, id)
}
fn mask_element(f: &Field, id: &str) -> Element {
    let (w, h) = (f.x1 - f.x0, f.y1 - f.y0);
    let p = f.placed(Point::new(f.x0 + w / 2., f.y0 + h / 2.));
    let m = f.to_ink;
    // Keep the full apron of the gradient: the hand and texture may
    // wander past the nominal edge. Even a very thin face gets a pen width.
    let x_span = m.a.abs() * w + m.c.abs() * h;
    let y_span = m.b.abs() * w + m.d.abs() * h;
    let dx = x_span * 0.5 + x_span.max(f.margin);
    let dy = y_span * 0.5 + y_span.max(f.margin);
    Element::new("mask")
        .attr("id", id)
        .attr("maskUnits", "userSpaceOnUse")
        .attr("x", n(p.x - dx))
        .attr("y", n(p.y - dy))
        .attr("width", n(dx * 2.))
        .attr("height", n(dy * 2.))
}
/// A gradient mask over the box of the field; `power` above 1 fades faster.
fn gradient_mask(f: &Field, id: &str, power: f64) -> Element {
    if let Some(outline) = &f.outline {
        let (map, sigma) = outline_map(f, outline, |t| f.density_t(t).dpowf(power));
        let filter_id = format!("{id}-soft");
        let (w, h) = (f.x1 - f.x0, f.y1 - f.y0);
        let mut filter = Element::new("filter")
            .attr("id", &filter_id)
            .attr("filterUnits", "userSpaceOnUse")
            .attr("color-interpolation-filters", "sRGB")
            .attr("x", n(f.x0 - w * 0.25))
            .attr("y", n(f.y0 - h * 0.25))
            .attr("width", n(w * 1.5))
            .attr("height", n(h * 1.5));
        filter.push(Element::new("feGaussianBlur").attr("stdDeviation", n(sigma)));
        let mut defs = Element::new("defs");
        defs.push(filter);
        let mut mask = mask_element(f, id);
        mask.push(defs);
        mask.push(map.attr("filter", format!("url(#{filter_id})")));
        return mask;
    }
    let grad = format!("{id}-grad");
    let (w, h) = (f.x1 - f.x0, f.y1 - f.y0);
    let mut g = if f.dir == 4 {
        radial(3.0)
    } else {
        let (a, b) = match f.dir {
            0 => ((f.x0, f.y0), (f.x1, f.y0)),
            1 => ((f.x1, f.y0), (f.x0, f.y0)),
            2 => ((f.x0, f.y0), (f.x0, f.y1)),
            _ => ((f.x0, f.y1), (f.x0, f.y0)),
        };
        Element::new("linearGradient")
            .attr("x1", n(a.0))
            .attr("y1", n(a.1))
            .attr("x2", n(b.0))
            .attr("y2", n(b.1))
            .attr("gradientUnits", "userSpaceOnUse")
    }
    .attr("id", &grad);
    for k in 0..=10 {
        let t = f64::from(k) / 10.0;
        g.push(
            Element::new("stop")
                .attr("offset", n(t))
                .attr("stop-color", "#fff")
                .attr("stop-opacity", n(f.density_t(t).dpowf(power))),
        );
    }
    let mut mask = mask_element(f, id);
    let mut defs = Element::new("defs");
    defs.push(g);
    mask.push(defs);
    mask.push(
        Element::new("rect")
            .attr("x", n(f.x0 - w))
            .attr("y", n(f.y0 - h))
            .attr("width", n(w * 3.0))
            .attr("height", n(h * 3.0))
            .attr("fill", format!("url(#{grad})")),
    );
    mask
}

impl Outline {
    /// `None` for a contour that a ray from its centre crosses more than once
    /// (a deep hollow): its fade stays as it was.
    fn new(points: Vec<Point>) -> Option<Self> {
        if points.len() < 3 {
            return None;
        }
        let (mut area, mut x, mut y) = (0.0, 0.0, 0.0);
        for (a, b) in points.iter().zip(points.iter().cycle().skip(1)) {
            let cross = a.x * b.y - b.x * a.y;
            area += cross;
            x += (a.x + b.x) * cross;
            y += (a.y + b.y) * cross;
        }
        if area.abs() < f64::EPSILON {
            return None;
        }
        let centre = Point::new(x / (3.0 * area), y / (3.0 * area));
        let outline = Self { points, centre };
        (0..OUTLINE_ANGLES)
            .all(|k| {
                let (sin, cos) = (k as f64 * OUTLINE_TURN).dsin_cos();
                outline
                    .crossings(Point::new(centre.x + cos, centre.y + sin))
                    .count()
                    == 1
            })
            .then_some(outline)
    }

    /// Where the ray from the centre through `p` crosses the contour, as the
    /// reciprocal of each distance in units of `p`'s.
    fn crossings(&self, p: Point) -> impl Iterator<Item = f64> + '_ {
        let c = self.centre;
        let (dx, dy) = (p.x - c.x, p.y - c.y);
        self.points
            .iter()
            .zip(self.points.iter().cycle().skip(1))
            .filter_map(move |(a, b)| {
                let (ex, ey) = (b.x - a.x, b.y - a.y);
                let det = ex * dy - ey * dx;
                if det.abs() < f64::EPSILON {
                    return None;
                }
                // c + u (p - c) = a + v e
                let u = (ex * (a.y - c.y) - ey * (a.x - c.x)) / det;
                let v = (dx * (a.y - c.y) - dy * (a.x - c.x)) / det;
                (u > 0.0 && (0.0..1.0).contains(&v)).then(|| 1.0 / u)
            })
    }

    /// How far `p` is from the centre towards the contour, along that ray.
    fn t(&self, p: Point) -> f64 {
        self.crossings(p).fold(0.0, f64::max)
    }
}

const OUTLINE_ANGLES: usize = 96;
const OUTLINE_TURN: f64 = std::f64::consts::TAU / OUTLINE_ANGLES as f64;
const OUTLINE_STEPS: u32 = 24;

/// The value at each place of an outward fade as opaque greys, each painted
/// over the one outside it: the contour shrunk towards its centre step by
/// step. The inner shapes are rounder (each takes the contour's radius averaged
/// over a wider angle the further in it lies, never passing the contour), so
/// that its corners leave no creases inside. Also the blur that melts the
/// steps into a ramp, which would otherwise show as faint rings on dark ground.
fn outline_map(f: &Field, outline: &Outline, value: impl Fn(f64) -> f64) -> (Element, f64) {
    let (w, h) = (f.x1 - f.x0, f.y1 - f.y0);
    let c = outline.centre;
    let radius = (0..OUTLINE_ANGLES)
        .map(|k| {
            let (sin, cos) = (k as f64 * OUTLINE_TURN).dsin_cos();
            let t = outline.t(Point::new(c.x + cos, c.y + sin));
            if t > 0.0 { 1.0 / t } else { 0.0 }
        })
        .collect::<Vec<_>>();
    let mean = radius.iter().sum::<f64>() / radius.len() as f64;
    let grey = |t: f64| {
        let v = (value(t).clamp(0.0, 1.0) * 255.0).round() as u8;
        format!("#{v:02x}{v:02x}{v:02x}")
    };
    let mut group = Element::new("g");
    let mut last = grey(1.0);
    group.push(
        Element::new("rect")
            .attr("x", n(f.x0 - w))
            .attr("y", n(f.y0 - h))
            .attr("width", n(w * 3.0))
            .attr("height", n(h * 3.0))
            .attr("fill", &last),
    );
    for step in (1..=OUTLINE_STEPS).rev() {
        let s = f64::from(step) / f64::from(OUTLINE_STEPS);
        let fill = grey(s - 0.5 / f64::from(OUTLINE_STEPS));
        if fill == last {
            continue;
        }
        let sigma = ((1.0 - s) * 1.2).max(0.02) / OUTLINE_TURN;
        let reach = (sigma * 3.0).ceil() as isize;
        let kernel = (-reach..=reach)
            .map(|d| {
                let x = d as f64 / sigma;
                (d, (1.0 - x * x / 9.0).max(0.0).dpowf(4.0))
            })
            .collect::<Vec<_>>();
        let round = |v: f64| (v * 10.0).round() / 10.0;
        let mut points = (0..OUTLINE_ANGLES)
            .map(|k| {
                let (mut sum, mut weight) = (0.0, 0.0);
                for &(d, g) in &kernel {
                    let at = (k as isize + d).rem_euclid(OUTLINE_ANGLES as isize) as usize;
                    sum += radius[at] * g;
                    weight += g;
                }
                let r = (sum / weight).min(radius[k]) * s;
                let (sin, cos) = (k as f64 * OUTLINE_TURN).dsin_cos();
                Point::new(round(c.x + cos * r), round(c.y + sin * r))
            })
            .collect::<Vec<_>>();
        // Leave out the points a straight or gently curved run does not need.
        points.push(points[0]);
        let mut points = crate::band::simplify(&points, mean * 0.004);
        points.pop();
        group.push(
            Element::new("path")
                .attr("d", crate::mark_paths::polygon_path(&points))
                .attr("fill", &fill),
        );
        last = fill;
    }
    (group, 0.6 * mean / f64::from(OUTLINE_STEPS))
}

/// The grey map blurred, its red read as the alpha the noise filters take.
fn grey_as_alpha(filter: &mut Element, sigma: f64) {
    filter.push(
        Element::new("feGaussianBlur")
            .attr("in", "SourceGraphic")
            .attr("stdDeviation", n(sigma))
            .attr("result", "soft"),
    );
    filter.push(
        Element::new("feColorMatrix")
            .attr("in", "soft")
            .attr("type", "matrix")
            .attr("values", "0 0 0 0 1  0 0 0 0 1  0 0 0 0 1  1 0 0 0 0")
            .attr("result", "src"),
    );
}

fn ramp(x: f64) -> f64 {
    let u = ((x - 0.12) / 0.72).clamp(0.0, 1.0);
    1.0 - u * u * (3.0 - 2.0 * u)
}
fn shifted_mask(f: &Field, id: &str, unit: f64) -> Element {
    let (w, h) = (f.x1 - f.x0, f.y1 - f.y0);
    let size = w.min(h).max(1.0);
    let grain = (size / 130.).max(unit * 0.004);
    let (fx, fy, octaves) = (1. / grain, 1. / grain, 3);
    let grad = format!("{id}-grad");
    let mut g = if f.dir == 4 {
        radial(1.5)
    } else {
        let (a, b) = match f.dir {
            0 => ((f.x0, f.y0), (f.x1, f.y0)),
            1 => ((f.x1, f.y0), (f.x0, f.y0)),
            2 => ((f.x0, f.y0), (f.x0, f.y1)),
            _ => ((f.x0, f.y1), (f.x0, f.y0)),
        };
        Element::new("linearGradient")
            .attr("x1", n(a.0))
            .attr("y1", n(a.1))
            .attr("x2", n(b.0))
            .attr("y2", n(b.1))
            .attr("gradientUnits", "userSpaceOnUse")
    }
    .attr("id", &grad);
    // Alpha 0.25 + 0.5 t, so that the shift has room on both sides.
    for (offset, alpha) in [(0.0, 0.25), (1.0, 0.75)] {
        g.push(
            Element::new("stop")
                .attr("offset", n(offset))
                .attr("stop-color", "#fff")
                .attr("stop-opacity", n(alpha)),
        );
    }
    let region = |e: Element| {
        // The radial gradient is relative to this rectangle. A linear
        // gradient uses absolute coordinates and can extend past the stroke.
        let pad = |size: f64| {
            if f.outward() {
                size * 0.25
            } else {
                (size * 0.25).max(f.margin)
            }
        };
        e.attr("x", n(f.x0 - pad(w)))
            .attr("y", n(f.y0 - pad(h)))
            .attr("width", n(w + 2. * pad(w)))
            .attr("height", n(h + 2. * pad(h)))
    };
    let filter_id = format!("{id}-shift");
    let mut filter = region(
        Element::new("filter")
            .attr("id", &filter_id)
            .attr("filterUnits", "userSpaceOnUse")
            .attr("color-interpolation-filters", "sRGB"),
    );
    filter.push(
        Element::new("feTurbulence")
            .attr("type", "fractalNoise")
            .attr("baseFrequency", format!("{fx:.5} {fy:.5}"))
            .attr("numOctaves", octaves.to_string())
            .attr(
                "seed",
                (1 + (hash01(0, f.seed, "xf-noise") * 9000.0) as u32).to_string(),
            )
            .attr("result", "n"),
    );
    filter.push(
        Element::new("feColorMatrix")
            .attr("in", "n")
            .attr("type", "matrix")
            .attr("values", "0 0 0 0 1  0 0 0 0 1  0 0 0 0 1  1 0 0 0 0")
            .attr("result", "na"),
    );
    // On a contour the ramp is a grey map, not a gradient.
    let map = f.outline.as_ref().map(|outline| {
        let (map, sigma) = outline_map(f, outline, |t| 0.25 + 0.5 * t);
        grey_as_alpha(&mut filter, sigma);
        map.attr("filter", format!("url(#{filter_id})"))
    });
    let amount = 0.5 * 1.3;
    filter.push(
        Element::new("feComposite")
            .attr("in", "na")
            .attr(
                "in2",
                if map.is_some() {
                    "src"
                } else {
                    "SourceGraphic"
                },
            )
            .attr("operator", "arithmetic")
            .attr("k1", "0")
            .attr("k2", n(amount))
            .attr("k3", "1")
            .attr("k4", n(-0.5 * amount))
            .attr("result", "slope"),
    );
    let table = (0..=40)
        .map(|k| ramp((f64::from(k) / 40.0 - 0.25) / 0.5))
        .collect::<Vec<_>>();
    push_curve(&mut filter, &table);
    let mut defs = Element::new("defs");
    defs.push(g);
    defs.push(filter);
    let mut mask = mask_element(f, id);
    mask.push(defs);
    mask.push(map.unwrap_or_else(|| {
        region(Element::new("rect"))
            .attr("fill", format!("url(#{grad})"))
            .attr("filter", format!("url(#{filter_id})"))
    }));
    mask
}
fn stretched_mask(f: &Field, id: &str, unit: f64) -> Element {
    let (w, h) = (f.x1 - f.x0, f.y1 - f.y0);
    let size = w.min(h).max(1.0);
    let long = w.max(h);
    let grain = f.dir == 4;
    let (fx, fy, octaves) = if grain {
        let g = (size / 120.0).max(unit * 0.004);
        (1.0 / g, 1.0 / g, 2)
    } else {
        (
            1.0 / (long * 0.3),
            1.0 / (size * 0.028).max(unit * 0.005),
            2,
        )
    };
    let angle = if grain {
        0.0
    } else {
        f.streak.unwrap_or(if w * 1.15 >= h {
            0.0
        } else {
            std::f64::consts::FRAC_PI_2
        })
    };
    let (cx, cy) = ((f.x0 + f.x1) / 2.0, (f.y0 + f.y1) / 2.0);
    let degrees = angle.to_degrees();
    // The rect is turned with the noise; the gradient is turned back.
    let (sin, cos) = angle.dsin_cos();
    let back = |p: (f64, f64)| {
        let (dx, dy) = (p.0 - cx, p.1 - cy);
        (cx + dx * cos + dy * sin, cy - dx * sin + dy * cos)
    };
    let reach = w.dhypot(h) * 0.75;
    let grad = format!("{id}-grad");
    let mut g = if f.dir == 4 {
        radial(1.5)
    } else {
        let (a, b) = match f.dir {
            0 => ((f.x0, f.y0), (f.x1, f.y0)),
            1 => ((f.x1, f.y0), (f.x0, f.y0)),
            2 => ((f.x0, f.y0), (f.x0, f.y1)),
            _ => ((f.x0, f.y1), (f.x0, f.y0)),
        };
        let (a, b) = (back(a), back(b));
        Element::new("linearGradient")
            .attr("x1", n(a.0))
            .attr("y1", n(a.1))
            .attr("x2", n(b.0))
            .attr("y2", n(b.1))
            .attr("gradientUnits", "userSpaceOnUse")
    }
    .attr("id", &grad);
    // Alpha 0.25 + 0.5 t, so that the shift has room on both sides.
    for (offset, alpha) in [(0.0, 0.25), (1.0, 0.75)] {
        g.push(
            Element::new("stop")
                .attr("offset", n(offset))
                .attr("stop-color", "#fff")
                .attr("stop-opacity", n(alpha)),
        );
    }
    // A lamp's slope is measured on the painted box, 1.5 times the face.
    let (rx, ry) = if grain {
        (w * 0.75, h * 0.75)
    } else {
        (reach, reach)
    };
    let region = |e: Element| {
        e.attr("x", n(cx - rx))
            .attr("y", n(cy - ry))
            .attr("width", n(rx * 2.0))
            .attr("height", n(ry * 2.0))
    };
    let filter_id = format!("{id}-stretch");
    let mut filter = region(
        Element::new("filter")
            .attr("id", &filter_id)
            .attr("filterUnits", "userSpaceOnUse")
            .attr("color-interpolation-filters", "sRGB"),
    );
    filter.push(
        Element::new("feTurbulence")
            .attr("type", "fractalNoise")
            .attr("baseFrequency", format!("{fx:.5} {fy:.5}"))
            .attr("numOctaves", octaves.to_string())
            .attr(
                "seed",
                (1 + (hash01(0, f.seed, "xf-noise") * 9000.0) as u32).to_string(),
            )
            .attr("result", "n"),
    );
    filter.push(
        Element::new("feColorMatrix")
            .attr("in", "n")
            .attr("type", "matrix")
            .attr("values", "0 0 0 0 1  0 0 0 0 1  0 0 0 0 1  1 0 0 0 0")
            .attr("result", "na"),
    );
    // On a contour the ramp is a grey map, not a gradient.
    let map = f.outline.as_ref().map(|outline| {
        let (map, sigma) = outline_map(f, outline, |t| 0.25 + 0.5 * t);
        grey_as_alpha(&mut filter, sigma);
        map.attr("filter", format!("url(#{filter_id})"))
    });
    let amount = 0.5 * 0.28;
    filter.push(
        Element::new("feComposite")
            .attr("in", "na")
            .attr(
                "in2",
                if map.is_some() {
                    "src"
                } else {
                    "SourceGraphic"
                },
            )
            .attr("operator", "arithmetic")
            .attr("k1", "0")
            .attr("k2", n(amount))
            .attr("k3", "1")
            .attr("k4", n(-0.5 * amount))
            .attr("result", "slope"),
    );
    let table = (0..=40)
        .map(|k| f.density_t(((f64::from(k) / 40.0 - 0.25) / 0.5 / 0.93).clamp(0.0, 1.0)))
        .collect::<Vec<_>>();
    push_curve(&mut filter, &table);
    let mut defs = Element::new("defs");
    defs.push(g);
    defs.push(filter);
    let mut mask = mask_element(f, id);
    mask.push(defs);
    let mut turned = Element::new("g").attr(
        "transform",
        format!("rotate({} {} {})", n(degrees), n(cx), n(cy)),
    );
    turned.push(
        region(Element::new("rect"))
            .attr("fill", format!("url(#{grad})"))
            .attr("filter", format!("url(#{filter_id})")),
    );
    mask.push(map.unwrap_or(turned));
    mask
}
fn radial(times: f64) -> Element {
    Element::new("radialGradient")
        .attr("cx", "0.5")
        .attr("cy", "0.5")
        .attr("r", format!("{:.5}", 0.5 / times))
}

/// The falling curve `table` (even steps of alpha from 0 to 1) applied to the
/// alpha of the last result, as a sum of clamped linear ramps.
fn push_curve(filter: &mut Element, table: &[f64]) {
    let last = table.len() - 1;
    let x = |i: usize| i as f64 / last as f64;
    // The fade ends where the table does: without a knot there, a ramp would
    // run past it and leave a trace of the color to the edge.
    let mut knots = vec![0, last];
    knots.extend(table.iter().position(|value| *value <= 0.0));
    knots.sort_unstable();
    knots.dedup();
    while knots.len() < 8 {
        let mut worst = (0.005, None);
        for pair in knots.windows(2) {
            for i in pair[0] + 1..pair[1] {
                let along = (i - pair[0]) as f64 / (pair[1] - pair[0]) as f64;
                let error =
                    (table[pair[0]] + (table[pair[1]] - table[pair[0]]) * along - table[i]).abs();
                if error > worst.0 {
                    worst = (error, Some(i));
                }
            }
        }
        let Some(i) = worst.1 else { break };
        knots.push(i);
        knots.sort_unstable();
    }
    let steps = knots
        .windows(2)
        .map(|p| (x(p[0]), x(p[1]), table[p[0]] - table[p[1]]))
        .filter(|s| s.2 > 1.0e-6)
        .collect::<Vec<_>>();
    for (k, (from, to, weight)) in steps.iter().enumerate() {
        let mut transfer = Element::new("feComponentTransfer")
            .attr("in", "slope")
            .attr("result", format!("s{k}"));
        transfer.push(
            Element::new("feFuncA")
                .attr("type", "linear")
                .attr("slope", format!("{:.5}", -1.0 / (to - from)))
                .attr("intercept", format!("{:.5}", to / (to - from))),
        );
        filter.push(transfer);
        let (first, before) = if k == 0 {
            (format!("s{k}"), 0.0)
        } else {
            (format!("a{}", k - 1), 1.0)
        };
        filter.push(
            Element::new("feComposite")
                .attr("in", format!("s{k}"))
                .attr("in2", first)
                .attr("operator", "arithmetic")
                .attr("k2", format!("{weight:.5}"))
                .attr("k3", n(before))
                .attr("result", format!("a{k}")),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::svg::Node;

    #[test]
    fn the_ramps_of_a_curve_leave_nothing_where_it_has_ended() {
        // A long thin tail that the ramps alone would carry on to the edge.
        let table = (0..=40)
            .map(|k| match k {
                0..=20 => 1.0 - 0.994 * f64::from(k) / 20.0,
                21..=29 => 0.006 * f64::from(30 - k) / 10.0,
                _ => 0.0,
            })
            .collect::<Vec<_>>();
        let mut filter = Element::new("filter");
        push_curve(&mut filter, &table);
        let parts = filter.children().iter().filter_map(|node| match node {
            Node::Element(element) => Some(element),
            _ => None,
        });
        let number =
            |element: &Element, name| -> f64 { element.attribute(name).unwrap().parse().unwrap() };
        let ramps = parts
            .clone()
            .filter(|e| e.name() == "feComponentTransfer")
            .map(|e| match &e.children()[0] {
                Node::Element(f) => (number(f, "slope"), number(f, "intercept")),
                _ => panic!("a function"),
            });
        let weights = parts
            .filter(|e| e.name() == "feComposite")
            .map(|e| number(e, "k2"));
        let terms = ramps.zip(weights).collect::<Vec<_>>();
        assert!(!terms.is_empty());
        for x in [0.75, 1.0] {
            let left: f64 = terms
                .iter()
                .map(|((slope, intercept), w)| w * (slope * x + intercept).clamp(0.0, 1.0))
                .sum();
            assert!(left.abs() < 1.0e-4, "{x}: {left}");
        }
    }
}

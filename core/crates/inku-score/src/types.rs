//! Host-neutral Score value types.
//!
//! Python remains the schema authority. These types receive only a canonical,
//! already validated Score and resolved host data; they are not a second tool
//! schema and deliberately contain no Python or server-registry concepts.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    fmt,
};

use serde::de::{MapAccess, Visitor, value::MapAccessDeserializer};
use serde::{Deserialize, Serialize};

use crate::math::DetFloat;

/// Integer seed domain accepted at the canonical JSON boundary.
///
/// `i128` covers serde_json's signed and unsigned integer range while leaving
/// room for the small deterministic offsets used inside the render engine.
pub type Seed = i128;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "[f64; 2]", into = "[f64; 2]")]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    #[must_use]
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

impl From<[f64; 2]> for Point {
    fn from(value: [f64; 2]) -> Self {
        Self::new(value[0], value[1])
    }
}

impl From<(f64, f64)> for Point {
    fn from(value: (f64, f64)) -> Self {
        Self::new(value.0, value.1)
    }
}

impl From<Point> for [f64; 2] {
    fn from(value: Point) -> Self {
        [value.x, value.y]
    }
}
macro_rules! string_enum {
    ($name:ident { $($variant:ident),+ $(,)? }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($variant),+ }
    };
    // Enums whose stored names the renderer also writes into SVG ids, classes
    // and labels: each name is written once and serves both.
    ($name:ident { $($variant:ident => $stored:literal),+ $(,)? }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
        pub enum $name { $(#[serde(rename = $stored)] $variant),+ }

        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];

            /// The name a Score stores for this value.
            #[must_use]
            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $stored),+
                }
            }
        }
    };
}

string_enum!(Primitive {
    Line => "line",
    Circle => "circle",
    Ellipse => "ellipse",
    Triangle => "triangle",
    Square => "square",
    Polygon => "polygon",
    Arc => "arc",
    Point => "point",
    Cloudform => "cloudform",
    FreeLine => "free_line",
});
string_enum!(ArcForm { Crescent });

/// How many takes a restated mark (重ね描き) is drawn in; the renderer draws
/// that many marks and the resource count of the work counts them.
pub const RESTATED_TAKES: u16 = 3;

string_enum!(Process {
    // 削り跡: drawn, then scraped back with a knife.
    Scraped => "scraped",
    // 塗り残し: not drawn; the other marks are left out inside its shape.
    Reserved => "reserved",
    // 重ね描き: drawn three times, thinly, each shifted a little.
    Restated => "restated",
});

/// The three cubic Bézier segments of the author-approved Saijiki crescent.
///
/// The values stay in the source SVG coordinate space so every host can derive
/// the same physical contour rather than approximating a crescent from an arc.
pub const CRESCENT_REFERENCE_CUBICS: [[Point; 4]; 3] = [
    [
        Point::new(106.0, 18.0),
        Point::new(76.0, 24.0),
        Point::new(62.0, 52.0),
        Point::new(82.0, 74.0),
    ],
    [
        Point::new(82.0, 74.0),
        Point::new(52.0, 63.0),
        Point::new(50.0, 27.0),
        Point::new(82.0, 14.0),
    ],
    [
        Point::new(82.0, 14.0),
        Point::new(92.0, 12.0),
        Point::new(100.0, 14.0),
        Point::new(106.0, 18.0),
    ],
];

/// Actual Bézier extrema of [`CRESCENT_REFERENCE_CUBICS`], not its control box.
pub const CRESCENT_REFERENCE_MIN: Point = Point::new(58.743_954_756_148_575, 13.215_390_309_173_47);
pub const CRESCENT_REFERENCE_MAX: Point = Point::new(106.0, 74.0);
pub const CRESCENT_REFERENCE_WIDTH: f64 = CRESCENT_REFERENCE_MAX.x - CRESCENT_REFERENCE_MIN.x;
pub const CRESCENT_REFERENCE_HEIGHT: f64 = CRESCENT_REFERENCE_MAX.y - CRESCENT_REFERENCE_MIN.y;
pub const CRESCENT_REFERENCE_ASPECT_RATIO: f64 =
    CRESCENT_REFERENCE_WIDTH / CRESCENT_REFERENCE_HEIGHT;

/// The fixed physical width-to-height ratio of the approved crescent contour.
#[must_use]
pub const fn crescent_reference_aspect_ratio() -> f64 {
    CRESCENT_REFERENCE_ASPECT_RATIO
}

/// Area of the shared closed cubic contour divided by its reference bbox area.
/// Integrate x dy - y dx analytically, without another sampled approximation.
#[must_use]
pub fn crescent_reference_area_ratio() -> f64 {
    let coefficients = |p: [f64; 4]| {
        [
            p[0],
            3.0 * (p[1] - p[0]),
            3.0 * (p[2] - 2.0 * p[1] + p[0]),
            p[3] - 3.0 * p[2] + 3.0 * p[1] - p[0],
        ]
    };
    let mut twice_area = 0.0;
    for cubic in CRESCENT_REFERENCE_CUBICS {
        let x = coefficients(cubic.map(|p| p.x));
        let y = coefficients(cubic.map(|p| p.y));
        for i in 0..4 {
            for j in 1..4 {
                twice_area += (x[i] * y[j] - y[i] * x[j]) * j as f64 / (i + j) as f64;
            }
        }
    }
    twice_area.abs() / (2.0 * CRESCENT_REFERENCE_WIDTH * CRESCENT_REFERENCE_HEIGHT)
}

/// Physical bounds of the reference crescent after fitting it into `size` about `center`.
///
/// `size` is the unrotated physical bounding box. The returned bounds include
/// the exact cubic extrema after clockwise SVG-space rotation.
#[must_use]
pub fn crescent_contour_bounds(
    center: Point,
    size: Point,
    rotation_degrees: f64,
) -> (Point, Point) {
    let mut min = Point::new(f64::INFINITY, f64::INFINITY);
    let mut max = Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
    for cubic in CRESCENT_REFERENCE_CUBICS {
        let points =
            cubic.map(|point| crescent_transform_point(point, center, size, rotation_degrees));
        for t in cubic_extrema(points) {
            let point = cubic_point(points, t);
            min.x = min.x.min(point.x);
            min.y = min.y.min(point.y);
            max.x = max.x.max(point.x);
            max.y = max.y.max(point.y);
        }
    }
    (min, max)
}

/// Map a reference SVG coordinate to the centered physical crescent box.
#[must_use]
pub fn crescent_transform_point(
    reference: Point,
    center: Point,
    size: Point,
    rotation_degrees: f64,
) -> Point {
    let local = Point::new(
        (reference.x - CRESCENT_REFERENCE_MIN.x) / CRESCENT_REFERENCE_WIDTH * size.x - size.x / 2.0,
        (reference.y - CRESCENT_REFERENCE_MIN.y) / CRESCENT_REFERENCE_HEIGHT * size.y
            - size.y / 2.0,
    );
    let angle = rotation_degrees.to_radians();
    Point::new(
        center.x + local.x * angle.dcos() - local.y * angle.dsin(),
        center.y + local.x * angle.dsin() + local.y * angle.dcos(),
    )
}

fn cubic_point(points: [Point; 4], t: f64) -> Point {
    let inverse = 1.0 - t;
    Point::new(
        inverse.powi(3) * points[0].x
            + 3.0 * inverse.powi(2) * t * points[1].x
            + 3.0 * inverse * t.powi(2) * points[2].x
            + t.powi(3) * points[3].x,
        inverse.powi(3) * points[0].y
            + 3.0 * inverse.powi(2) * t * points[1].y
            + 3.0 * inverse * t.powi(2) * points[2].y
            + t.powi(3) * points[3].y,
    )
}

fn cubic_extrema(points: [Point; 4]) -> Vec<f64> {
    let mut roots = vec![0.0, 1.0];
    for values in [
        [points[0].x, points[1].x, points[2].x, points[3].x],
        [points[0].y, points[1].y, points[2].y, points[3].y],
    ] {
        let a = -values[0] + 3.0 * values[1] - 3.0 * values[2] + values[3];
        let b = 2.0 * (values[0] - 2.0 * values[1] + values[2]);
        let c = values[1] - values[0];
        if a.abs() <= 1.0e-12 {
            if b.abs() > 1.0e-12 {
                let root = -c / b;
                if (0.0..1.0).contains(&root) {
                    roots.push(root);
                }
            }
        } else {
            let discriminant = b * b - 4.0 * a * c;
            if discriminant >= 0.0 {
                let root = discriminant.sqrt();
                for value in [(-b - root) / (2.0 * a), (-b + root) / (2.0 * a)] {
                    if (0.0..1.0).contains(&value) {
                        roots.push(value);
                    }
                }
            }
        }
    }
    roots
}
string_enum!(LineStyle {
    Solid,
    Dashed,
    Dotted,
    DashDot,
});
string_enum!(Weight {
    Silverpoint => "silverpoint",
    Pencil => "pencil",
    Pen => "pen",
    Rotring => "rotring",
    Crayon => "crayon",
    Chalk => "chalk",
    BrushThin => "brush_thin",
    BrushThick => "brush_thick",
    OilPaint => "oil_paint",
    Burin => "burin",
    Drypoint => "drypoint",
    Computer => "computer",
    // Saijiki v3 (てざわりの整理, 2026-10-31): the tools a document names from
    // then on. The six they replace (rotring, crayon, brush_thin, brush_thick,
    // burin, drypoint) stay readable and drawable for saved Scores.
    Gouache => "gouache",
    Watercolor => "watercolor",
    OilPastel => "oil_pastel",
    PaintingKnife => "painting_knife",
    Etching => "etching",
    TechnicalPen => "technical_pen",
});

impl Weight {
    /// Tools whose marks follow their geometry without a hand stroke.
    #[must_use]
    pub const fn is_geometric_pen(self) -> bool {
        matches!(self, Self::Rotring | Self::TechnicalPen)
    }

    /// Whether this tool came with Saijiki v3, which needs Score 0.24.0.
    #[must_use]
    pub const fn requires_edition_0_24(self) -> bool {
        matches!(
            self,
            Self::Gouache
                | Self::Watercolor
                | Self::OilPastel
                | Self::PaintingKnife
                | Self::Etching
        )
    }
}

string_enum!(Thinness {
    Fine,
    ExtraFine,
    Thick,
    ExtraThick
});
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SurfaceIntensity {
    #[default]
    Normal,
    Dense,
    Faint,
}

impl SurfaceIntensity {
    const fn is_normal(&self) -> bool {
        matches!(self, Self::Normal)
    }
}

string_enum!(Color {
    White => "white",
    Black => "black",
    Blue => "blue",
    Red => "red",
    Green => "green",
    Gray => "gray",
    Yellow => "yellow",
    Orange => "orange",
    Purple => "purple",
});

/// One concrete work-palette observation used before Score materialization.
///
/// This is a non-wire DTO: Score keeps abstract colors, while the DDL resolver
/// needs the exact resolved RGB and the renderer's existing OKLCH lightness.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResolvedPaletteColor {
    abstract_color: Color,
    concrete_rgb: [u8; 3],
    oklch_lightness: f64,
}

impl ResolvedPaletteColor {
    #[must_use]
    pub const fn new(abstract_color: Color, concrete_rgb: [u8; 3], oklch_lightness: f64) -> Self {
        Self {
            abstract_color,
            concrete_rgb,
            oklch_lightness,
        }
    }

    #[must_use]
    pub const fn abstract_color(self) -> Color {
        self.abstract_color
    }

    #[must_use]
    pub const fn concrete_rgb(self) -> [u8; 3] {
        self.concrete_rgb
    }

    #[must_use]
    pub const fn oklch_lightness(self) -> f64 {
        self.oklch_lightness
    }
}

/// Observations from one work palette, including the legacy three-color view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResolvedPaletteContext {
    background: ResolvedPaletteColor,
    black: ResolvedPaletteColor,
    white: ResolvedPaletteColor,
    observations: Option<[ResolvedPaletteColor; 9]>,
}

impl ResolvedPaletteContext {
    #[must_use]
    pub const fn new(
        background: ResolvedPaletteColor,
        black: ResolvedPaletteColor,
        white: ResolvedPaletteColor,
    ) -> Self {
        Self {
            background,
            black,
            white,
            observations: None,
        }
    }

    /// Retain the nine abstract-color observations from the same work assignment.
    #[must_use]
    pub const fn with_observations(mut self, observations: [ResolvedPaletteColor; 9]) -> Self {
        self.observations = Some(observations);
        self
    }

    #[must_use]
    pub const fn observations(&self) -> Option<&[ResolvedPaletteColor; 9]> {
        self.observations.as_ref()
    }

    /// Change only the selected role; never synthesize an unobserved color.
    #[must_use]
    pub fn select_background(mut self, color: Color) -> Option<Self> {
        self.background = [self.background, self.black, self.white]
            .into_iter()
            .chain(self.observations.into_iter().flatten())
            .find(|observation| observation.abstract_color() == color)?;
        Some(self)
    }

    #[must_use]
    pub const fn background(self) -> ResolvedPaletteColor {
        self.background
    }

    #[must_use]
    pub const fn black(self) -> ResolvedPaletteColor {
        self.black
    }

    #[must_use]
    pub const fn white(self) -> ResolvedPaletteColor {
        self.white
    }
}
string_enum!(SurfaceTexture {
    None => "none",
    Solid => "solid",
    Stipple => "stipple",
    Hatch => "hatch",
    Crosshatch => "crosshatch",
    Aquatint => "aquatint",
    Grain => "grain",
    Wash => "wash",
    Sweep => "sweep",
    Brushmarks => "brushmarks",
    Bleed => "bleed",
    PaperGrain => "paper_grain",
});
string_enum!(SurfaceDirection {
    None,
    Horizontal,
    Vertical,
    DiagonalRising,
    DiagonalFalling,
});
string_enum!(SurfaceSpacingGradient {
    None,
    CoarseToDense,
    DenseToCoarse,
});
string_enum!(GroundMaterial {
    Plain => "plain",
    Paper => "paper",
    Washi => "washi",
    InkWash => "ink_wash",
    CharcoalGround => "charcoal_ground",
    Canvas => "canvas",
    DrawingPaper => "drawing_paper",
    Mezzotint => "mezzotint",
});
string_enum!(GroundTone {
    White,
    OffWhite,
    Warm,
    Cool,
    Gray,
    Black,
});
string_enum!(GroundGrain {
    None => "none",
    Fine => "fine",
    Medium => "medium",
    Coarse => "coarse",
});
string_enum!(Amplitude {
    Fine,
    Medium,
    Broad,
});
string_enum!(Frequency { Slow, Medium, High });
string_enum!(Quality {
    None,
    White,
    Perlin,
    Pink,
    Wave,
});
string_enum!(InkSpread { Bleed });
string_enum!(Dimension {
    PositionX,
    PositionY,
    Angle,
    Length,
    Rotation,
    Radius,
});
string_enum!(Layout {
    Horizontal,
    Vertical,
    Radial,
    Scatter,
    Grid,
});
string_enum!(ArrangementPath {
    None,
    Diagonal,
    Wave,
    TopToBottom,
    LeftToRight,
    RightHalf,
});
string_enum!(Density {
    None => "none",
    Low => "low",
    Medium => "medium",
    High => "high",
});
string_enum!(Fade {
    None => "none",
    Outward => "outward",
    Directional => "directional",
});
string_enum!(FadeWithin {
    LeftToRight => "left_to_right",
    RightToLeft => "right_to_left",
    TopToBottom => "top_to_bottom",
    BottomToTop => "bottom_to_top",
    Outward => "outward",
});
string_enum!(RhythmSpacing {
    None,
    Syncopated,
    Accelerando,
    Loose,
});
string_enum!(RelationType {
    Along,
    NotTouching,
    Cutting,
    Between,
    Touching,
    Connected,
    RestingOn,
    Inside,
    Overlapping,
    Crossing,
});

impl RelationType {
    /// The joint relations of Score 0.20.0, placed from the bounds of the
    /// performed previous shape by translation only.
    #[must_use]
    pub const fn is_joint(self) -> bool {
        matches!(
            self,
            Self::RestingOn | Self::Inside | Self::Overlapping | Self::Crossing
        )
    }
}
string_enum!(RelationGap {
    Narrow,
    Medium,
    Wide,
});
string_enum!(ConnectedPositionAuthority {
    NamedMovable,
    NumericFixed,
});
string_enum!(InstructionMode { Additive, Carve });
string_enum!(CarveDepth {
    Light,
    Half,
    Bright,
});
string_enum!(PresenceKind {
    None,
    FigureLike,
    CreatureLike,
    GroupLike,
});
string_enum!(PresenceIntensity { Low, Medium, High });
string_enum!(PresenceSymmetry {
    None,
    Bilateral,
    Radial,
});
string_enum!(GazePressure {
    None,
    Low,
    Medium,
    High,
});
string_enum!(ContourDensity { Low, Medium, High });
const fn default_line_style() -> LineStyle {
    LineStyle::Solid
}
const fn default_weight() -> Weight {
    Weight::Pen
}
const fn default_color() -> Color {
    Color::Black
}
const fn default_background() -> Color {
    Color::White
}
const fn default_mode() -> InstructionMode {
    InstructionMode::Additive
}
const fn default_amplitude() -> Amplitude {
    Amplitude::Medium
}
const fn default_frequency() -> Frequency {
    Frequency::Medium
}
const fn default_quality() -> Quality {
    Quality::None
}
const fn default_surface_texture() -> SurfaceTexture {
    SurfaceTexture::None
}
const fn default_surface_direction() -> SurfaceDirection {
    SurfaceDirection::None
}
const fn default_spacing_gradient() -> SurfaceSpacingGradient {
    SurfaceSpacingGradient::None
}
const fn default_ground_material() -> GroundMaterial {
    GroundMaterial::Plain
}
const fn default_ground_tone() -> GroundTone {
    GroundTone::White
}
const fn default_ground_grain() -> GroundGrain {
    GroundGrain::None
}
const fn default_layout() -> Layout {
    Layout::Horizontal
}
const fn default_arrangement_path() -> ArrangementPath {
    ArrangementPath::None
}
const fn default_density() -> Density {
    Density::None
}
const fn default_fade() -> Fade {
    Fade::None
}
const fn default_rhythm_spacing() -> RhythmSpacing {
    RhythmSpacing::None
}
const fn default_relation_gap() -> RelationGap {
    RelationGap::Medium
}

/// Whether any relation of these instructions needs Score 0.20.0: a joint
/// relation, or a connection whose instruction target is a closed shape.
#[must_use]
pub fn instructions_use_joint_relations(instructions: &[Instruction]) -> bool {
    instructions.iter().any(|instruction| {
        instruction.relation.as_ref().is_some_and(|relation| {
            relation.kind.is_joint()
                || (relation.kind == RelationType::Connected
                    && relation
                        .target_instruction_index
                        .and_then(|index| instructions.get(index))
                        .is_some_and(Instruction::is_closed_connection_target))
        })
    })
}

/// Whether any instruction draws a free line, which needs Score 0.21.0.
#[must_use]
pub fn instructions_use_free_line(instructions: &[Instruction]) -> bool {
    instructions
        .iter()
        .any(|instruction| instruction.primitive == Primitive::FreeLine)
}

/// Whether any instruction is drawn with a tool of Saijiki v3, which needs
/// Score 0.24.0.
#[must_use]
pub fn instructions_use_tools_of_edition_0_24(instructions: &[Instruction]) -> bool {
    instructions
        .iter()
        .any(|instruction| instruction.weight.requires_edition_0_24())
}

/// Whether any instruction lays brushmarks (刷毛目), which needs Score 0.22.0.
#[must_use]
pub fn instructions_use_brushmarks(instructions: &[Instruction]) -> bool {
    instructions.iter().any(|instruction| {
        instruction
            .surface
            .as_ref()
            .is_some_and(|surface| surface.texture == SurfaceTexture::Brushmarks)
    })
}

/// Whether any instruction names a process (削り跡・塗り残し・重ね描き), which
/// needs Score 0.25.0.
#[must_use]
pub fn instructions_use_process(instructions: &[Instruction]) -> bool {
    instructions
        .iter()
        .any(|instruction| instruction.process.is_some())
}

/// A Score edition, named by `Score::version`.
///
/// Editions accumulate: each keeps every field of the editions before it, so
/// a check names the edition that introduced a field. Hosts send the version
/// as a string; one that names no edition enables no field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ScoreEdition {
    V0_1,
    V0_2,
    V0_3,
    V0_4,
    V0_5,
    V0_6,
    V0_7,
    V0_8,
    V0_9,
    V0_10,
    V0_11,
    V0_12,
    V0_13,
    V0_14,
    V0_15,
    V0_16,
    V0_17,
    V0_18,
    V0_19,
    V0_20,
    V0_21,
    V0_22,
    V0_23,
    V0_24,
    V0_25,
    V0_26,
    V0_27,
    V0_28,
    V0_29,
    V0_30,
    V0_31,
    V0_32,
}

impl ScoreEdition {
    /// The newest Score edition this core can read and write.
    pub const LATEST: Self = Self::V0_32;

    pub const ALL: [Self; 32] = [
        Self::V0_1,
        Self::V0_2,
        Self::V0_3,
        Self::V0_4,
        Self::V0_5,
        Self::V0_6,
        Self::V0_7,
        Self::V0_8,
        Self::V0_9,
        Self::V0_10,
        Self::V0_11,
        Self::V0_12,
        Self::V0_13,
        Self::V0_14,
        Self::V0_15,
        Self::V0_16,
        Self::V0_17,
        Self::V0_18,
        Self::V0_19,
        Self::V0_20,
        Self::V0_21,
        Self::V0_22,
        Self::V0_23,
        Self::V0_24,
        Self::V0_25,
        Self::V0_26,
        Self::V0_27,
        Self::V0_28,
        Self::V0_29,
        Self::V0_30,
        Self::V0_31,
        Self::V0_32,
    ];

    /// The edition a version string names.
    #[must_use]
    pub fn parse(version: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|edition| edition.as_str() == version)
    }

    /// How a version string stands to the editions this core reads.
    #[must_use]
    pub fn classify(version: &str) -> ScoreVersionClass {
        if let Some(edition) = Self::parse(version) {
            return ScoreVersionClass::Known(edition);
        }
        match (
            parse_version_triple(version),
            parse_version_triple(Self::LATEST.as_str()),
        ) {
            (Some(own), Some(latest)) if own > latest => ScoreVersionClass::Newer,
            _ => ScoreVersionClass::Unsupported,
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::V0_1 => "0.1.0",
            Self::V0_2 => "0.2.0",
            Self::V0_3 => "0.3.0",
            Self::V0_4 => "0.4.0",
            Self::V0_5 => "0.5.0",
            Self::V0_6 => "0.6.0",
            Self::V0_7 => "0.7.0",
            Self::V0_8 => "0.8.0",
            Self::V0_9 => "0.9.0",
            Self::V0_10 => "0.10.0",
            Self::V0_11 => "0.11.0",
            Self::V0_12 => "0.12.0",
            Self::V0_13 => "0.13.0",
            Self::V0_14 => "0.14.0",
            Self::V0_15 => "0.15.0",
            Self::V0_16 => "0.16.0",
            Self::V0_17 => "0.17.0",
            Self::V0_18 => "0.18.0",
            Self::V0_19 => "0.19.0",
            Self::V0_20 => "0.20.0",
            Self::V0_21 => "0.21.0",
            Self::V0_22 => "0.22.0",
            Self::V0_23 => "0.23.0",
            Self::V0_24 => "0.24.0",
            Self::V0_26 => "0.26.0",
            Self::V0_27 => "0.27.0",
            Self::V0_28 => "0.28.0",
            Self::V0_29 => "0.29.0",
            Self::V0_30 => "0.30.0",
            Self::V0_31 => "0.31.0",
            Self::V0_32 => "0.32.0",
            Self::V0_25 => "0.25.0",
        }
    }
}

/// How a Score's `version` string stands to the editions this core reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScoreVersionClass {
    /// Names an edition this core reads.
    Known(ScoreEdition),
    /// `MAJOR.MINOR.PATCH` past [`ScoreEdition::LATEST`]: a Score a newer
    /// inku wrote. It is read as that latest edition.
    Newer,
    /// Any other string (`0.9.5`, `x`, empty): no edition has it.
    Unsupported,
}

fn parse_version_triple(version: &str) -> Option<(u64, u64, u64)> {
    let mut parts = version.split('.');
    let mut next = || {
        let part = parts.next()?;
        if part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        part.parse::<u64>().ok()
    };
    let triple = (next()?, next()?, next()?);
    parts.next().is_none().then_some(triple)
}

fn default_score_version() -> String {
    ScoreEdition::V0_9.as_str().to_owned()
}

fn default_canvas() -> Canvas {
    Canvas::Id("square".to_owned())
}

fn default_surface_density() -> f64 {
    0.35
}
fn default_surface_scale() -> f64 {
    0.35
}
fn default_surface_opacity() -> f64 {
    0.28
}
fn default_tone_steps() -> u8 {
    3
}
fn default_ground_density() -> f64 {
    0.20
}
fn default_ground_opacity() -> f64 {
    0.12
}
fn default_count() -> u32 {
    1
}
fn default_group_size() -> u32 {
    1
}
fn default_jitter() -> f64 {
    0.12
}
fn default_margin() -> f64 {
    0.1
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SurfaceSpec {
    #[serde(default = "default_surface_texture")]
    pub texture: SurfaceTexture,
    #[serde(default = "default_surface_density")]
    pub density: f64,
    #[serde(default = "default_surface_scale")]
    pub scale: f64,
    #[serde(default = "default_surface_opacity")]
    pub opacity: f64,
    #[serde(default)]
    pub bleed: f64,
    #[serde(default = "default_surface_direction")]
    pub direction: SurfaceDirection,
    #[serde(default = "default_spacing_gradient")]
    pub spacing_gradient: SurfaceSpacingGradient,
    #[serde(default = "default_tone_steps")]
    pub tone_steps: u8,
    #[serde(default)]
    pub seed: Option<Seed>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CanvasGroundSpec {
    #[serde(default = "default_ground_material")]
    pub material: GroundMaterial,
    #[serde(default = "default_ground_tone")]
    pub tone: GroundTone,
    #[serde(default = "default_ground_grain")]
    pub grain: GroundGrain,
    #[serde(default = "default_ground_density")]
    pub density: f64,
    #[serde(default = "default_ground_opacity")]
    pub opacity: f64,
    #[serde(default)]
    pub seed: Option<Seed>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CanvasSpec {
    #[serde(default = "default_canvas_aspect")]
    pub aspect: String,
    #[serde(default)]
    pub ground: Option<CanvasGroundSpec>,
    /// The width:height ratio the DDL says it was written for
    /// (「画面比W:H。」 / `Aspect ratio W:H.`, DDL 26). `aspect` stays the
    /// paper the work is drawn on; the two differ when a work moves to
    /// another paper. Absent fields are not written, so an older Score keeps
    /// its bytes and digests.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub declared_ratio: Option<CanvasRatio>,
    /// How the composition sits on a paper of another ratio (render engine 93).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fit: Option<CanvasFit>,
}

/// A positive integer width:height ratio, reduced by its greatest common divisor.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CanvasRatio {
    pub width_units: u32,
    pub height_units: u32,
}

/// Largest accepted ratio term; the registry's largest is 809.
pub const CANVAS_RATIO_MAX_UNITS: u32 = 10_000;

impl CanvasRatio {
    /// The ratio in lowest terms, or `None` when a term is zero or above
    /// [`CANVAS_RATIO_MAX_UNITS`].
    #[must_use]
    pub fn reduced(width_units: u32, height_units: u32) -> Option<Self> {
        let accepted = 1..=CANVAS_RATIO_MAX_UNITS;
        if !accepted.contains(&width_units) || !accepted.contains(&height_units) {
            return None;
        }
        let (mut a, mut b) = (width_units, height_units);
        while b != 0 {
            (a, b) = (b, a % b);
        }
        Some(Self {
            width_units: width_units / a,
            height_units: height_units / a,
        })
    }
}

/// Fitting of a declared frame into the paper.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CanvasFit {
    /// The largest frame of the declared ratio, centred on the paper. Ground
    /// and background cover the whole paper and marks are not cut at the frame.
    Contain,
}

fn default_canvas_aspect() -> String {
    "square".to_owned()
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Canvas {
    Id(String),
    Spec(CanvasSpec),
}

impl<'de> Deserialize<'de> for Canvas {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        struct CanvasVisitor;

        impl<'de> Visitor<'de> for CanvasVisitor {
            type Value = Canvas;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a canvas aspect string or canvas specification")
            }

            fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                Ok(Canvas::Id(value.to_owned()))
            }

            fn visit_string<E>(self, value: String) -> Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                Ok(Canvas::Id(value))
            }

            fn visit_map<A>(self, map: A) -> Result<Self::Value, A::Error>
            where
                A: MapAccess<'de>,
            {
                // Serde's derived untagged enum buffers the map before choosing
                // a variant. That buffer cannot carry the i128 seed domain, so
                // a valid ground seed made the whole Canvas look invalid.
                CanvasSpec::deserialize(MapAccessDeserializer::new(map)).map(Canvas::Spec)
            }
        }

        deserializer.deserialize_any(CanvasVisitor)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Variation {
    #[serde(default = "default_amplitude")]
    pub amplitude: Amplitude,
    #[serde(default = "default_frequency")]
    pub frequency: Frequency,
    #[serde(default = "default_quality")]
    pub quality: Quality,
    #[serde(default)]
    pub dimensions: Vec<Dimension>,
}

/// Compact identity of the source object that owns one saved template.
///
/// Macro source text and expansion paths stay in the compiler. The two stable
/// ordinals are sufficient to distinguish emitted object templates in a Score.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ScoreSourceOwner {
    SourceInstruction {
        instruction_index: usize,
    },
    /// A complete ordinary DDL group whose members retain their source identities.
    OrdinaryGroup {
        source_instruction_indices: Vec<usize>,
    },
    MacroEmit {
        source_instruction_index: usize,
        invocation_ordinal: u64,
        generated_ordinal: u64,
    },
}

/// Why the compiler selected the saved logical instance count.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CountOrigin {
    Explicit,
    OmittedDefault,
    /// One stored template instance; the owning group retains the author count.
    TemplateSingle,
    OmittedRegionExtent {
        reference_extent: f64,
    },
    OmittedBalancedGroup {
        reference_extents: Vec<f64>,
        explicit_counts: Vec<Option<u32>>,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InstanceOrdinalScheme {
    SourceMemberThenInstanceV1,
}

/// A finite sequence reuses the ordered symbolic member templates at each
/// global occurrence. The count belongs to the outer action, never to every
/// template member.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CycleMembersV1 {
    pub occurrence_count: u64,
}

/// Resolved placement math retained without materializing performance positions.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ResolvedPlacementRecipe {
    Polyline {
        points: Vec<Point>,
    },
    Place,
    HorizontalLine {
        cell_width: f64,
    },
    VerticalLine {
        cell_height: f64,
    },
    DiagonalLine {
        step: Point,
    },
    Grid {
        columns: u64,
        rows: u64,
        filled_count: u64,
        cell_width: f64,
        cell_height: f64,
        centroid: Point,
        translate_to_numeric_anchor: bool,
    },
    ScatterUniformWithCentroidTranslation,
    /// Performance cuts the domain into cells at least the size of the largest
    /// performed copy, gives each copy its own cell in an order the seed draws,
    /// and shifts it inside the cell without leaving it. Copies overlap only
    /// after every cell holds one. Only a cells placement group uses it.
    Cells,
}

/// Placement authority retained independently from sampled performance points.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ResolvedPlacementAnchor {
    Numeric {
        point: Point,
    },
    GeneratedNumeric {
        point: Point,
    },
    Named {
        region: [f64; 4],
    },
    /// The enclosing placement or fill group owns the actual target.
    EnclosingGroup,
}

/// Score 0.10 symbolic contract for one standalone arrangement.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ResolvedArrangement {
    pub owner: ScoreSourceOwner,
    pub first_instance_ordinal: u64,
    pub count_origin: CountOrigin,
    /// Physical domain in canvas-short-edge units.
    pub domain: Point,
    pub anchor: ResolvedPlacementAnchor,
    pub recipe: ResolvedPlacementRecipe,
    pub ordinal_scheme: InstanceOrdinalScheme,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Arrangement {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follow_path: Option<bool>,
    /// The sentence stated the length of these lines in numbers, so the hand
    /// does not sway it. Read for lines and free lines only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fixed_length: Option<bool>,
    #[serde(default = "default_count")]
    pub count: u32,
    #[serde(default = "default_group_size")]
    pub group_size: u32,
    #[serde(default = "default_layout")]
    pub layout: Layout,
    #[serde(default)]
    pub rows: Option<u32>,
    #[serde(default)]
    pub cols: Option<u32>,
    #[serde(default = "default_jitter")]
    pub jitter: f64,
    #[serde(default = "default_arrangement_path")]
    pub path: ArrangementPath,
    #[serde(default)]
    pub color_cycle: Vec<Color>,
    #[serde(default = "default_margin")]
    pub margin: f64,
    #[serde(default)]
    pub center: Option<Point>,
    #[serde(default)]
    pub radius: Option<f64>,
    #[serde(default = "default_density")]
    pub density: Density,
    #[serde(default)]
    pub cluster_count: Option<u32>,
    #[serde(default = "default_fade")]
    pub fade: Fade,
    #[serde(default)]
    pub preserve_space: bool,
    #[serde(default = "default_rhythm_spacing")]
    pub rhythm_spacing: RhythmSpacing,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved: Option<ResolvedArrangement>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AtRegion {
    pub region: [f64; 4],
}

/// A non-drawing explicit point that Relations may target.
///
/// Exactly one placement authority is required: `position` retains a numeric
/// point while `at` retains a named region for deterministic performance-time
/// resolution.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnchorPoint {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<Point>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<AtRegion>,
}

/// A retained exact position or a performance-time selection on a connected path.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum TargetPathPosition {
    Exact(f64),
    Selection(TargetPathSelection),
}

string_enum!(TargetPathSelection { Interior });

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Relation {
    #[serde(rename = "type")]
    pub kind: RelationType,
    #[serde(default = "default_relation_gap")]
    pub gap: RelationGap,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_instruction_index: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_anchor_index: Option<usize>,
    /// Exact or selected position on a connected target's performed centerline.
    ///
    /// Exact positions retain the legacy Line-only normalized interpolation.
    /// Selections are resolved during performance for their supported targets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_path_position: Option<TargetPathPosition>,
    /// An explicit endpoint on a connected target Line or Arc.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_endpoint: Option<Endpoint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position_authority: Option<ConnectedPositionAuthority>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub touching_constraints: Option<TouchingConstraints>,
}

string_enum!(Endpoint { Start, End });

/// Authoritative explicit facts; omitted normal geometry remains adjustable.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TouchingConstraints {
    pub dimensions_fixed: bool,
    pub direction_fixed: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Instruction {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<Vec<Point>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke_width: Option<[f64; 2]>,
    /// The width of the ring a Circle, an Ellipse or an Arc is painted as, in
    /// short-edge units (I-875). A reader without this field draws the thin
    /// outline, which is why it is not `stroke_width`: that reader refuses a
    /// `stroke_width` on anything but a line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outline_width: Option<f64>,
    pub primitive: Primitive,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default, rename = "from")]
    pub from_: Option<Point>,
    #[serde(default)]
    pub to: Option<Point>,
    #[serde(default)]
    pub center: Option<Point>,
    #[serde(default)]
    pub radius: Option<f64>,
    #[serde(default)]
    pub sides: Option<u8>,
    #[serde(default)]
    pub position: Option<Point>,
    #[serde(default)]
    pub size: Option<Point>,
    #[serde(default)]
    pub angle_start: Option<f64>,
    #[serde(default)]
    pub angle_end: Option<f64>,
    #[serde(default)]
    pub rotation: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arc_form: Option<ArcForm>,
    #[serde(default)]
    pub filled: bool,
    #[serde(default = "default_line_style")]
    pub style: LineStyle,
    #[serde(default = "default_weight")]
    pub weight: Weight,
    #[serde(default = "default_mode", rename = "mode")]
    pub mode_: InstructionMode,
    #[serde(default)]
    pub carve_depth: Option<CarveDepth>,
    #[serde(default = "default_color")]
    pub color: Color,
    #[serde(default)]
    pub color_hint: Option<String>,
    #[serde(default)]
    pub variation: Option<Variation>,
    /// Irregular outward ink spread around the performed mark boundary.
    ///
    /// This is independent from contour variation and surface texture.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ink_spread: Option<InkSpread>,
    #[serde(default)]
    pub arrangement: Option<Arrangement>,
    #[serde(default)]
    pub at: Option<AtRegion>,
    #[serde(default)]
    pub relation: Option<Relation>,
    #[serde(default, skip_serializing_if = "SurfaceIntensity::is_normal")]
    pub surface_intensity: SurfaceIntensity,
    #[serde(default)]
    pub thinness: Option<Thinness>,
    #[serde(default)]
    pub surface: Option<SurfaceSpec>,
    /// A density ramp in the mark's own axes, independent of row fading.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fade_within: Option<FadeWithin>,
    /// How the mark's making shows (the aspect tool, Score 0.25.0). Absent for
    /// every Score written before it. It stays the last field: the declaration
    /// order rides along into the DDL engine's reading.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub process: Option<Process>,
}

impl Instruction {
    /// Crossing lobes may cancel in signed area. Look for a turn instead.
    #[must_use]
    pub fn encloses_face(path: &[Point]) -> bool {
        if path.len() < 4 || path.first() != path.last() {
            return false;
        }
        let p = path[0];
        let Some(q) = path.iter().find(|q| **q != p) else {
            return false;
        };
        path.iter().any(|r| {
            let a = (q.x - p.x) * (r.y - p.y);
            let b = (q.y - p.y) * (r.x - p.x);
            (a - b).abs() > 1e-14 * (a.abs() + b.abs())
        })
    }

    #[must_use]
    pub fn is_outline_face(&self) -> bool {
        matches!(self.primitive, Primitive::Line | Primitive::FreeLine)
            && self.stroke_width.is_none()
            && (self.filled || self.surface.is_some())
            && self.path.as_deref().is_some_and(Self::encloses_face)
    }

    #[must_use]
    pub fn has_closed_path(&self) -> bool {
        self.path
            .as_ref()
            .is_some_and(|p| p.len() >= 3 && p.first() == p.last())
    }

    /// The width of the ring this mark is painted as: a Circle, an Ellipse or
    /// an Arc other than a crescent, without a fill or a texture.
    #[must_use]
    pub fn ring_width(&self) -> Option<f64> {
        self.outline_width.filter(|_| {
            matches!(
                self.primitive,
                Primitive::Circle | Primitive::Ellipse | Primitive::Arc
            ) && self.arc_form != Some(ArcForm::Crescent)
                && !self.filled
                && self.surface.is_none()
        })
    }

    /// Whether this mark carries a ring's stated width (`outline_width`) or
    /// the mark that its lines keep their stated length (`fixed_length`),
    /// which need Score 0.31.0.
    #[must_use]
    pub fn uses_stated_measures(&self) -> bool {
        self.outline_width.is_some()
            || self
                .arrangement
                .as_ref()
                .is_some_and(|a| a.fixed_length.is_some())
    }

    pub fn uses_path_geometry(&self) -> bool {
        self.path.is_some()
            || self.stroke_width.is_some()
            || self
                .arrangement
                .as_ref()
                .is_some_and(|a| a.follow_path.is_some())
    }

    /// Whether a connection may attach to this instruction's outline: a
    /// closed square, circle, ellipse, triangle or polygon (Score 0.20.0).
    /// A cloudform's outline exists only in performance and a crescent keeps
    /// its own endpoint rule, so neither is a target.
    #[must_use]
    pub fn is_closed_connection_target(&self) -> bool {
        matches!(
            self.primitive,
            Primitive::Circle
                | Primitive::Ellipse
                | Primitive::Square
                | Primitive::Triangle
                | Primitive::Polygon
        ) && self.arc_form.is_none()
    }

    /// Whether the mark fills a closed shape flat. Before Score 0.17.0 a
    /// stated intensity could reach no other mark.
    #[must_use]
    pub fn is_closed_solid_fill(&self) -> bool {
        let closed = self.is_outline_face()
            || matches!(
                self.primitive,
                Primitive::Circle
                    | Primitive::Ellipse
                    | Primitive::Square
                    | Primitive::Triangle
                    | Primitive::Polygon
                    | Primitive::Cloudform
                    | Primitive::Point
            )
            || self.arc_form == Some(ArcForm::Crescent);
        let solid = self.surface.as_ref().is_none_or(|surface| {
            matches!(
                surface.texture,
                SurfaceTexture::None | SurfaceTexture::Solid
            )
        });
        let filled = self.filled
            || self
                .surface
                .as_ref()
                .is_some_and(|surface| surface.texture == SurfaceTexture::Solid);
        closed && solid && filled
    }

    /// Whether the mark needs Score 0.17.0: a stated intensity on a mark other
    /// than a closed flat fill, or the sweep texture.
    #[must_use]
    pub fn requires_edition_0_17(&self) -> bool {
        (self.surface_intensity != SurfaceIntensity::Normal && !self.is_closed_solid_fill())
            || self
                .surface
                .as_ref()
                .is_some_and(|surface| surface.texture == SurfaceTexture::Sweep)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Presence {
    #[serde(default = "default_presence_kind")]
    pub kind: PresenceKind,
    #[serde(default = "default_presence_intensity")]
    pub intensity: PresenceIntensity,
    #[serde(default)]
    pub center: Option<Point>,
    #[serde(default = "default_presence_symmetry")]
    pub symmetry: PresenceSymmetry,
    #[serde(default = "default_gaze_pressure")]
    pub gaze_pressure: GazePressure,
    #[serde(default = "default_contour_density")]
    pub contour_density: ContourDensity,
}

const fn default_presence_kind() -> PresenceKind {
    PresenceKind::None
}
const fn default_presence_intensity() -> PresenceIntensity {
    PresenceIntensity::Medium
}
const fn default_presence_symmetry() -> PresenceSymmetry {
    PresenceSymmetry::None
}
const fn default_gaze_pressure() -> GazePressure {
    GazePressure::None
}
const fn default_contour_density() -> ContourDensity {
    ContourDensity::Low
}

/// One postorder Macro transform over a contiguous Score instruction range.
///
/// The renderer rotates the range about its pre-transform bounding-box center.
/// `fixed_position_indices` names the absolute Score members that cannot move
/// when a connected member would otherwise translate this group.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TransformGroup {
    pub start: usize,
    pub end: usize,
    pub rotation_degrees: f64,
    #[serde(
        default = "default_transform_scale",
        skip_serializing_if = "is_identity_scale"
    )]
    pub scale_x: f64,
    #[serde(
        default = "default_transform_scale",
        skip_serializing_if = "is_identity_scale"
    )]
    pub scale_y: f64,
    #[serde(default, skip_serializing_if = "is_zero_translation")]
    pub translate_x: f64,
    #[serde(default, skip_serializing_if = "is_zero_translation")]
    pub translate_y: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fixed_position_indices: Vec<usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub anchor_indices: Vec<usize>,
}

/// Whether `outer` lexically contains `inner` for postorder transform validation.
///
/// Empty instruction ranges are only meaningful for Anchor-only groups. Two such
/// groups are siblings unless the outer group explicitly lists every inner
/// anchor; their empty instruction boundary does not locate them in a parent.
pub fn transform_group_contains(outer: &TransformGroup, inner: &TransformGroup) -> bool {
    let range_contains =
        inner.start == inner.end || (outer.start <= inner.start && inner.end <= outer.end);
    let anchors_contained = inner
        .anchor_indices
        .iter()
        .all(|index| outer.anchor_indices.contains(index));
    range_contains && anchors_contained
}

fn transform_groups_have_drawable_overlap(left: &TransformGroup, right: &TransformGroup) -> bool {
    left.start < left.end
        && right.start < right.end
        && left.start < right.end
        && right.start < left.end
}

/// The conflict, if any, between `group` and one earlier group.
///
/// An earlier group that shares drawn instructions or an anchor with `group`
/// must lie inside it and bring its fixed positions along. `group_anchors` and
/// `group_fixed` hold `group`'s own validated, unique indices.
fn transform_group_pair_conflict(
    group: &TransformGroup,
    group_anchors: &HashSet<usize>,
    group_fixed: &HashSet<usize>,
    prior: &TransformGroup,
) -> Option<&'static str> {
    let anchor_overlap = prior
        .anchor_indices
        .iter()
        .any(|index| group_anchors.contains(index));
    if !transform_groups_have_drawable_overlap(group, prior) && !anchor_overlap {
        return None;
    }
    let range_contains = |outer: &TransformGroup, inner: &TransformGroup| {
        inner.start == inner.end || (outer.start <= inner.start && inner.end <= outer.end)
    };
    // `transform_group_contains` with set lookups; containment covers anchors.
    let current_contains_prior = range_contains(group, prior)
        && prior
            .anchor_indices
            .iter()
            .all(|index| group_anchors.contains(index));
    if !current_contains_prior {
        let prior_anchors = prior.anchor_indices.iter().collect::<HashSet<_>>();
        let prior_contains_current = range_contains(prior, group)
            && group
                .anchor_indices
                .iter()
                .all(|index| prior_anchors.contains(index));
        return Some(if prior_contains_current {
            "transform groups must be stored inner-before-outer"
        } else {
            "transform group ranges cannot cross"
        });
    }
    (!prior
        .fixed_position_indices
        .iter()
        .all(|index| group_fixed.contains(index)))
    .then_some("outer transform groups must include descendant fixed_position_indices")
}

/// Transform groups validated so far, as a forest ordered by containment.
///
/// Groups are stored inner before outer, so an earlier group that overlaps a
/// later one must lie inside it. An earlier group's instructions and anchors
/// lie inside its root's, so a new group overlaps an earlier group only if it
/// overlaps that group's root; and containment and fixed-position inclusion
/// are transitive. Checking the overlapping roots therefore decides every
/// earlier group. Comparing each group with every earlier one made validation
/// quadratic: 16,000 groups took 0.65 s, and a saved Score may hold far more.
struct TransformGroupForest {
    /// Roots that own instructions, keyed by start. Their ranges are disjoint.
    ranged_roots: BTreeMap<usize, usize>,
    /// The root that currently holds each anchor.
    anchor_roots: Vec<Option<usize>>,
    children: Vec<Vec<usize>>,
}

impl TransformGroupForest {
    fn new(anchor_count: usize, group_count: usize) -> Self {
        Self {
            ranged_roots: BTreeMap::new(),
            anchor_roots: vec![None; anchor_count],
            children: vec![Vec::new(); group_count],
        }
    }

    /// Place `groups[index]` above every root it overlaps, or report the
    /// conflict the group-by-group rule meets first.
    fn admit(
        &mut self,
        groups: &[TransformGroup],
        index: usize,
        anchors: &HashSet<usize>,
        fixed: &HashSet<usize>,
    ) -> Result<(), &'static str> {
        let group = &groups[index];
        let mut overlapping = BTreeSet::new();
        if group.start < group.end {
            for (_, &root) in self.ranged_roots.range(..group.end).rev() {
                if groups[root].end <= group.start {
                    break;
                }
                overlapping.insert(root);
            }
        }
        for &anchor in &group.anchor_indices {
            if let Some(root) = self.anchor_roots[anchor] {
                overlapping.insert(root);
            }
        }
        if overlapping.iter().any(|&root| {
            transform_group_pair_conflict(group, anchors, fixed, &groups[root]).is_some()
        }) {
            return Err(self.first_conflict(groups, index, &overlapping, anchors, fixed));
        }
        for root in overlapping {
            let prior = &groups[root];
            if prior.start < prior.end {
                self.ranged_roots.remove(&prior.start);
            }
            self.children[index].push(root);
        }
        for &anchor in &group.anchor_indices {
            self.anchor_roots[anchor] = Some(index);
        }
        if group.start < group.end {
            self.ranged_roots.insert(group.start, index);
        }
        Ok(())
    }

    /// The conflict with the smallest earlier index, which comparing groups
    /// in storage order reports. Every conflicting group lies below one of
    /// the overlapping roots.
    fn first_conflict(
        &self,
        groups: &[TransformGroup],
        index: usize,
        roots: &BTreeSet<usize>,
        anchors: &HashSet<usize>,
        fixed: &HashSet<usize>,
    ) -> &'static str {
        let group = &groups[index];
        let mut pending = roots.iter().copied().collect::<Vec<_>>();
        let mut first: Option<(usize, &'static str)> = None;
        while let Some(prior) = pending.pop() {
            pending.extend(&self.children[prior]);
            if first.is_some_and(|(found, _)| found < prior) {
                continue;
            }
            if let Some(message) =
                transform_group_pair_conflict(group, anchors, fixed, &groups[prior])
            {
                first = Some((prior, message));
            }
        }
        first.map_or("transform group ranges cannot cross", |(_, message)| {
            message
        })
    }
}

const fn default_transform_scale() -> f64 {
    1.0
}

fn is_identity_scale(value: &f64) -> bool {
    *value == 1.0
}

fn is_zero_translation(value: &f64) -> bool {
    *value == 0.0
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GroupLayout {
    Overlap,
    HorizontalSourceOrder,
    Scatter,
    Tile,
    /// One copy per cell sized to the copy, shifted inside its cell (Score 0.19).
    Cells,
}

/// One source head's complete body, placed without changing its internal geometry.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlacementMember {
    pub start: usize,
    pub end: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub anchor_indices: Vec<usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub transform_group_indices: Vec<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbolic: Option<SymbolicMember>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SymbolicMemberKind {
    Primitive,
    OrdinaryGroup,
    Macro,
}

/// Logical instances of one complete primitive or Macro body template.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SymbolicMember {
    pub owner: ScoreSourceOwner,
    pub kind: SymbolicMemberKind,
    pub member_ordinal: u64,
    pub first_instance_ordinal: u64,
    pub instance_count: u64,
    pub count_origin: CountOrigin,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PlacementGroupOwner {
    CoordinatedGroup { group_index: usize },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ResolvedPlacementGroup {
    pub owner: PlacementGroupOwner,
    pub logical_count: u64,
    /// Physical domain in canvas-short-edge units.
    pub domain: Point,
    pub anchor: ResolvedPlacementAnchor,
    pub recipe: ResolvedPlacementRecipe,
    pub ordinal_scheme: InstanceOrdinalScheme,
}

/// Repeats one complete Macro body without replacing arrangements inside it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RepetitionGroup {
    pub member: PlacementMember,
    pub ordinal_scheme: InstanceOrdinalScheme,
}

/// One coordinated arrangement and named placement, distinct from affine transforms.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlacementGroup {
    pub start: usize,
    pub end: usize,
    pub layout: GroupLayout,
    pub at: AtRegion,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub members: Vec<PlacementMember>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cycle_members: Option<CycleMembersV1>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved: Option<ResolvedPlacementGroup>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FillGroupOwner {
    CoordinatedGroup { group_index: usize },
    Instruction { source_instruction_index: usize },
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ScoreSourceSite {
    pub region_index: usize,
    pub clause_index: usize,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FillTargetOwner {
    OmittedCanvas,
    ExplicitCanvas {
        source: ScoreSourceSite,
    },
    Named {
        category: String,
        id: String,
    },
    InlineShape {
        source_instruction_index: usize,
        source: ScoreSourceSite,
    },
    /// A range the author wrote in numbers (Score 0.18.0). The bounds are the
    /// target's rectangle; this records where the numbers were written.
    NumericRange {
        source: ScoreSourceSite,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ResolvedShapeDimensions {
    Bbox { width: f64, height: f64 },
    RegularTriangle { side: f64 },
    Polygon { radius: f64, sides: u8 },
    Line { length: f64 },
    Circle { radius: f64 },
    Arc { chord: f64, sagitta: f64 },
    Point { radius: f64 },
    CenteredSize { width: f64, height: f64 },
    Square { side: f64 },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FillTargetAnchor {
    Numeric { point: Point },
    GeneratedNumeric { point: Point },
    Named { region: [f64; 4] },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FillTargetGeometry {
    Rectangle {
        bounds: [f64; 4],
    },
    Shape {
        primitive: Primitive,
        dimensions: ResolvedShapeDimensions,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        arc_form: Option<ArcForm>,
        anchor: FillTargetAnchor,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rotation_degrees: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        contour_variation: Option<Variation>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FillTarget {
    pub owner: FillTargetOwner,
    pub geometry: FillTargetGeometry,
    /// Stable geometry reference area in canvas-short-edge units squared.
    pub reference_area: f64,
}

impl FillTarget {
    /// Whether the target needs Score 0.18.0: a range written in numbers.
    #[must_use]
    pub fn requires_edition_0_18(&self) -> bool {
        matches!(self.owner, FillTargetOwner::NumericRange { .. })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FillRecipe {
    UniformInRegion,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FillBoundary {
    ClipToTarget,
}

/// Score 0.10 compact fill: templates and counts, never sampled positions.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FillGroup {
    pub start: usize,
    pub end: usize,
    pub owner: FillGroupOwner,
    pub logical_count: u64,
    pub recipe: FillRecipe,
    pub target: FillTarget,
    pub boundary: FillBoundary,
    pub ordinal_scheme: InstanceOrdinalScheme,
    pub members: Vec<PlacementMember>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cycle_members: Option<CycleMembersV1>,
}

/// Existing saved execution boundaries accepted by the fixed binary mirror relation.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MirrorBodyRef {
    Instruction {
        instruction_index: usize,
    },
    RepetitionGroup {
        repetition_group_index: usize,
    },
    PlacementMember {
        placement_group_index: usize,
        member_index: usize,
    },
    PlacementGroup {
        placement_group_index: usize,
    },
}

/// Facts the caller explicitly fixed on the follower. Geometry values remain on
/// existing Instructions; this payload contains only their authority.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MirrorFollowerFactsV1 {
    pub dimensions_fixed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction_degrees: Option<f64>,
}

/// A fixed binary relation: preserve the target and mirror the follower body.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MirrorRelationV1 {
    pub target: MirrorBodyRef,
    pub follower: MirrorBodyRef,
    pub follower_facts: MirrorFollowerFactsV1,
}

/// Resource authorities captured with a Score for deterministic replay.
/// Demand is deliberately absent and must be recomputed from the Score.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ScoreResourcePolicy {
    pub accounting_id: String,
    pub hard_policy: crate::resource::HardResourcePolicy,
    pub operational_budget: crate::resource::OperationalResourceBudget,
}

/// The local drawing carried by one invisible square instruction. Body
/// geometry is expressed in the square's local coordinate system.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObjectTemplate {
    pub instruction_index: usize,
    pub aspect: [u8; 2],
    pub body: Box<Score>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Score {
    #[serde(default = "default_score_version")]
    pub version: String,
    #[serde(default = "default_canvas")]
    pub canvas: Canvas,
    #[serde(default = "default_background")]
    pub background: Color,
    #[serde(default)]
    pub presence: Option<Presence>,
    pub instructions: Vec<Instruction>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub object_templates: Vec<ObjectTemplate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub anchors: Vec<AnchorPoint>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub transform_groups: Vec<TransformGroup>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub placement_groups: Vec<PlacementGroup>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub repetition_groups: Vec<RepetitionGroup>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fill_groups: Vec<FillGroup>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mirror_relations: Vec<MirrorRelationV1>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource_policy: Option<ScoreResourcePolicy>,
}

impl Score {
    /// The edition the Score is read as: the one `version` names, the latest
    /// for a version newer than any this core knows, or `None` for a version
    /// no edition has.
    #[must_use]
    pub fn edition(&self) -> Option<ScoreEdition> {
        match ScoreEdition::classify(&self.version) {
            ScoreVersionClass::Known(edition) => Some(edition),
            ScoreVersionClass::Newer => Some(ScoreEdition::LATEST),
            ScoreVersionClass::Unsupported => None,
        }
    }

    /// The edition a Score that stores a resource policy is drawn by when its
    /// `version` cannot be read as it stands: it names no edition, or one older
    /// than the fields the Score uses. It is the earliest edition (from 0.10.0,
    /// the first of the compact contract, on) whose rules accept the Score as it
    /// is, so that the Score is performed by the recorded policy and not by a
    /// legacy path that cannot read its stored groups. `None` when the version
    /// reads, is newer than this core (already read as the latest), the Score
    /// stores no policy, or no edition accepts it.
    #[must_use]
    pub fn edition_to_draw_by(&self) -> Option<ScoreEdition> {
        self.resource_policy.as_ref()?;
        let from = match ScoreEdition::classify(&self.version) {
            ScoreVersionClass::Newer => return None,
            ScoreVersionClass::Unsupported => ScoreEdition::V0_10,
            ScoreVersionClass::Known(edition) => edition.max(ScoreEdition::V0_10),
        };
        let mut probe = self.clone();
        ScoreEdition::ALL
            .into_iter()
            .filter(|edition| *edition >= from)
            .find(|edition| {
                edition.as_str().clone_into(&mut probe.version);
                probe.validate_schema_edition().is_ok()
            })
    }

    /// Whether `version` names `edition` or a later one.
    #[must_use]
    pub fn edition_at_least(&self, edition: ScoreEdition) -> bool {
        self.edition().is_some_and(|own| own >= edition)
    }

    /// Whether the Score is finalized under the compact resource contract:
    /// every 0.10.0 Score, and a later one that stores a resource policy.
    #[must_use]
    pub fn uses_compact_resource_contract(&self) -> bool {
        self.edition() == Some(ScoreEdition::V0_10)
            || (self.edition_at_least(ScoreEdition::V0_11) && self.resource_policy.is_some())
    }

    fn validate_mirror_relations(&self) -> Result<(), &'static str> {
        if self.mirror_relations.is_empty() {
            return Ok(());
        }
        if !self.edition_at_least(ScoreEdition::V0_15) {
            return Err("mirror relations require Score version 0.15.0");
        }
        for relation in &self.mirror_relations {
            if relation
                .follower_facts
                .direction_degrees
                .is_some_and(|degrees| !degrees.is_finite())
            {
                return Err("mirror direction must be finite");
            }
        }
        Ok(())
    }

    fn validate_count_origin(origin: &CountOrigin) -> Result<(), &'static str> {
        match origin {
            CountOrigin::Explicit | CountOrigin::OmittedDefault | CountOrigin::TemplateSingle => {
                Ok(())
            }
            CountOrigin::OmittedRegionExtent { reference_extent }
                if reference_extent.is_finite() && *reference_extent > 0.0 =>
            {
                Ok(())
            }
            CountOrigin::OmittedBalancedGroup {
                reference_extents,
                explicit_counts,
            } if !reference_extents.is_empty()
                && reference_extents.len() == explicit_counts.len()
                && reference_extents
                    .iter()
                    .all(|extent| extent.is_finite() && *extent > 0.0)
                && explicit_counts
                    .iter()
                    .all(|count| count.is_none_or(|count| count > 0)) =>
            {
                Ok(())
            }
            _ => Err("count origin requires finite positive and aligned inputs"),
        }
    }

    fn validate_resolved_recipe(
        recipe: &ResolvedPlacementRecipe,
        logical_count: u64,
    ) -> Result<(), &'static str> {
        let positive = |value: f64| value.is_finite() && value > 0.0;
        match recipe {
            ResolvedPlacementRecipe::Place
            | ResolvedPlacementRecipe::ScatterUniformWithCentroidTranslation
            | ResolvedPlacementRecipe::Cells => Ok(()),
            ResolvedPlacementRecipe::Polyline { points }
                if (3..=16).contains(&points.len())
                    && points
                        .iter()
                        .all(|p| (0.0..=1.0).contains(&p.x) && (0.0..=1.0).contains(&p.y))
                    && points.windows(2).all(|w| w[0] != w[1]) =>
            {
                Ok(())
            }
            ResolvedPlacementRecipe::HorizontalLine { cell_width } if positive(*cell_width) => {
                Ok(())
            }
            ResolvedPlacementRecipe::VerticalLine { cell_height } if positive(*cell_height) => {
                Ok(())
            }
            ResolvedPlacementRecipe::DiagonalLine { step }
                if step.x.is_finite() && step.y.is_finite() && (step.x != 0.0 || step.y != 0.0) =>
            {
                Ok(())
            }
            ResolvedPlacementRecipe::Grid {
                columns,
                rows,
                filled_count,
                cell_width,
                cell_height,
                centroid,
                ..
            } if *columns > 0
                && *rows > 0
                && *filled_count == logical_count
                && columns
                    .checked_mul(*rows)
                    .is_some_and(|capacity| capacity >= *filled_count)
                && positive(*cell_width)
                && positive(*cell_height)
                && centroid.x.is_finite()
                && centroid.y.is_finite() =>
            {
                Ok(())
            }
            _ => Err("resolved placement recipe is inconsistent or non-finite"),
        }
    }

    fn validate_symbolic_member(
        member: &PlacementMember,
        expected_member_ordinal: u64,
        expected_first_instance_ordinal: u64,
    ) -> Result<u64, &'static str> {
        let Some(symbolic) = &member.symbolic else {
            return Err("Score 0.10 symbolic member metadata is required");
        };
        if symbolic.member_ordinal != expected_member_ordinal
            || symbolic.first_instance_ordinal != expected_first_instance_ordinal
            || symbolic.instance_count == 0
            || matches!(symbolic.count_origin, CountOrigin::TemplateSingle)
        {
            return Err(
                "symbolic member ordinals and count must form a nonempty source-order prefix",
            );
        }
        Self::validate_count_origin(&symbolic.count_origin)?;
        expected_first_instance_ordinal
            .checked_add(symbolic.instance_count)
            .ok_or("symbolic member instance ordinal overflows")
    }

    fn validate_placement_anchor(anchor: &ResolvedPlacementAnchor) -> Result<(), &'static str> {
        match anchor {
            ResolvedPlacementAnchor::Numeric { point }
            | ResolvedPlacementAnchor::GeneratedNumeric { point }
                if point.x.is_finite() && point.y.is_finite() =>
            {
                Ok(())
            }
            ResolvedPlacementAnchor::Named { region }
                if region.iter().all(|value| value.is_finite())
                    && region[0] <= region[2]
                    && region[1] <= region[3] =>
            {
                Ok(())
            }
            ResolvedPlacementAnchor::EnclosingGroup => Ok(()),
            _ => Err("resolved placement anchor must be finite and ordered"),
        }
    }

    fn validate_fill_target(target: &FillTarget) -> Result<(), &'static str> {
        if !target.reference_area.is_finite() || target.reference_area <= 0.0 {
            return Err("fill target reference_area must be finite and positive");
        }
        let ordered_region = |region: [f64; 4]| {
            region.into_iter().all(f64::is_finite)
                && region[0] <= region[2]
                && region[1] <= region[3]
        };
        match &target.geometry {
            FillTargetGeometry::Rectangle { bounds }
                if ordered_region(*bounds) && bounds[0] < bounds[2] && bounds[1] < bounds[3] =>
            {
                Ok(())
            }
            FillTargetGeometry::Shape {
                primitive,
                dimensions,
                arc_form,
                anchor,
                rotation_degrees,
                ..
            } => {
                let closed = matches!(
                    primitive,
                    Primitive::Circle
                        | Primitive::Ellipse
                        | Primitive::Square
                        | Primitive::Triangle
                        | Primitive::Polygon
                        | Primitive::Cloudform
                ) || (*primitive == Primitive::Arc
                    && *arc_form == Some(ArcForm::Crescent));
                if !closed || rotation_degrees.is_some_and(|value| !value.is_finite()) {
                    return Err("fill target shape requires closed finite geometry");
                }
                let positive = |value: f64| value.is_finite() && value > 0.0;
                let dimensions_valid = match dimensions {
                    ResolvedShapeDimensions::Bbox { width, height }
                    | ResolvedShapeDimensions::CenteredSize { width, height } => {
                        positive(*width) && positive(*height)
                    }
                    ResolvedShapeDimensions::RegularTriangle { side }
                    | ResolvedShapeDimensions::Square { side } => positive(*side),
                    ResolvedShapeDimensions::Polygon { radius, sides } => {
                        positive(*radius) && (5..=8).contains(sides)
                    }
                    ResolvedShapeDimensions::Circle { radius }
                    | ResolvedShapeDimensions::Point { radius } => positive(*radius),
                    ResolvedShapeDimensions::Line { length } => positive(*length),
                    ResolvedShapeDimensions::Arc { chord, sagitta } => {
                        positive(*chord) && positive(*sagitta)
                    }
                };
                let anchor_valid = match anchor {
                    FillTargetAnchor::Numeric { point }
                    | FillTargetAnchor::GeneratedNumeric { point } => {
                        point.x.is_finite() && point.y.is_finite()
                    }
                    FillTargetAnchor::Named { region } => ordered_region(*region),
                };
                if !dimensions_valid || !anchor_valid {
                    return Err("fill target dimensions and anchor must be finite and positive");
                }
                Ok(())
            }
            _ => Err("fill target rectangle must have finite positive area"),
        }
    }

    fn source_owner_index(owner: &ScoreSourceOwner) -> usize {
        match owner {
            ScoreSourceOwner::SourceInstruction { instruction_index } => *instruction_index,
            ScoreSourceOwner::OrdinaryGroup {
                source_instruction_indices,
            } => *source_instruction_indices
                .first()
                .expect("validated ordinary group owner has a source"),
            ScoreSourceOwner::MacroEmit {
                source_instruction_index,
                ..
            } => *source_instruction_index,
        }
    }

    fn source_owner_contains(owner: &ScoreSourceOwner, source: usize) -> bool {
        match owner {
            ScoreSourceOwner::SourceInstruction { instruction_index } => {
                *instruction_index == source
            }
            ScoreSourceOwner::OrdinaryGroup {
                source_instruction_indices,
            } => source_instruction_indices.contains(&source),
            ScoreSourceOwner::MacroEmit {
                source_instruction_index,
                ..
            } => *source_instruction_index == source,
        }
    }

    fn validate_cycle_members(
        cycle: &CycleMembersV1,
        members: &[PlacementMember],
        logical_count: u64,
    ) -> Result<(), &'static str> {
        if cycle.occurrence_count == 0
            || cycle.occurrence_count != logical_count
            || members.is_empty()
        {
            return Err("cycle members require a nonzero matching occurrence count");
        }
        for member in members {
            let Some(symbolic) = &member.symbolic else {
                return Err("cycle members require symbolic templates");
            };
            if symbolic.instance_count != 1 {
                return Err("cycle member templates must store one instance");
            }
            match (&symbolic.kind, &symbolic.owner) {
                (SymbolicMemberKind::Primitive, ScoreSourceOwner::SourceInstruction { .. })
                | (SymbolicMemberKind::Macro, ScoreSourceOwner::SourceInstruction { .. }) => {}
                (
                    SymbolicMemberKind::OrdinaryGroup,
                    ScoreSourceOwner::OrdinaryGroup {
                        source_instruction_indices,
                    },
                ) if !source_instruction_indices.is_empty()
                    && source_instruction_indices
                        .windows(2)
                        .all(|pair| pair[0] < pair[1]) => {}
                _ => return Err("cycle member kind and owner are inconsistent"),
            }
        }
        Ok(())
    }

    fn synthetic_fill_source(&self, group: &FillGroup) -> Option<usize> {
        let FillGroupOwner::Instruction {
            source_instruction_index,
        } = group.owner
        else {
            return None;
        };
        let [member] = group.members.as_slice() else {
            return None;
        };
        let symbolic = member.symbolic.as_ref()?;
        let instruction_owner = &self
            .instructions
            .get(member.start)?
            .arrangement
            .as_ref()?
            .resolved
            .as_ref()?
            .owner;
        (symbolic.kind == SymbolicMemberKind::Primitive
            && member.start == group.start
            && member.end == group.end
            && group.end - group.start == 1
            && member.anchor_indices.is_empty()
            && member.transform_group_indices.is_empty()
            && Self::source_owner_index(&symbolic.owner) == source_instruction_index
            && instruction_owner == &symbolic.owner)
            .then_some(source_instruction_index)
    }

    fn fill_parent_contains_source(
        parent: &FillGroup,
        child: &FillGroup,
        child_source: usize,
    ) -> bool {
        let owner_allows_nesting = match parent.owner {
            FillGroupOwner::Instruction {
                source_instruction_index,
            } => {
                source_instruction_index == child_source
                    && matches!(
                        parent.members.as_slice(),
                        [PlacementMember {
                            symbolic: Some(SymbolicMember {
                                kind: SymbolicMemberKind::Macro,
                                ..
                            }),
                            ..
                        }]
                    )
            }
            FillGroupOwner::CoordinatedGroup { .. } => true,
        };
        owner_allows_nesting
            && parent.members.iter().any(|member| {
                member.start <= child.start
                    && child.end <= member.end
                    && member.symbolic.as_ref().is_some_and(|symbolic| {
                        Self::source_owner_contains(&symbolic.owner, child_source)
                    })
            })
    }

    fn validate_compact_score_0_10(&self) -> Result<(), &'static str> {
        let is_compact_edition = self.edition_at_least(ScoreEdition::V0_10);
        let has_0_10_fields = !self.fill_groups.is_empty()
            || !self.repetition_groups.is_empty()
            || self.resource_policy.is_some()
            || self.placement_groups.iter().any(|group| {
                group.resolved.is_some()
                    || group.cycle_members.is_some()
                    || group.members.iter().any(|member| member.symbolic.is_some())
            })
            || self.instructions.iter().any(|instruction| {
                instruction
                    .arrangement
                    .as_ref()
                    .is_some_and(|arrangement| arrangement.resolved.is_some())
            });
        if has_0_10_fields && !is_compact_edition {
            return Err("compact symbolic fields require Score version 0.10.0");
        }
        let is_compact = self.edition() == Some(ScoreEdition::V0_10) || has_0_10_fields;
        if !is_compact {
            return Ok(());
        }

        let Some(policy) = &self.resource_policy else {
            return Err("Score 0.10 requires a resource_policy snapshot");
        };
        if policy.accounting_id != crate::resource::RESOURCE_ACCOUNTING_ID
            || policy.hard_policy.identity.is_empty()
        {
            return Err("Score 0.10 resource policy identity is invalid");
        }

        for instruction in &self.instructions {
            let Some(arrangement) = instruction.arrangement.as_ref() else {
                return Err("Score 0.10 instruction templates require an arrangement");
            };
            let Some(resolved) = arrangement.resolved.as_ref() else {
                return Err("Score 0.10 arrangements require resolved metadata");
            };
            if matches!(resolved.owner, ScoreSourceOwner::OrdinaryGroup { .. }) {
                return Err("ordinary group ownership is reserved for cycle members");
            }
            if arrangement.count == 0 || arrangement.group_size == 0 {
                return Err("Score 0.10 arrangements require nonzero count and group_size");
            }
            if resolved.first_instance_ordinal != 0 {
                return Err("standalone arrangement instance ordinals must start at zero");
            }
            if !resolved.domain.x.is_finite()
                || !resolved.domain.y.is_finite()
                || resolved.domain.x <= 0.0
                || resolved.domain.y <= 0.0
            {
                return Err("resolved arrangement domain must be finite and positive");
            }
            Self::validate_count_origin(&resolved.count_origin)?;
            Self::validate_placement_anchor(&resolved.anchor)?;
            if matches!(resolved.count_origin, CountOrigin::TemplateSingle)
                != (arrangement.count == 1
                    && matches!(resolved.anchor, ResolvedPlacementAnchor::EnclosingGroup))
            {
                return Err("template_single requires one enclosing-group-owned template");
            }
            if let ResolvedPlacementRecipe::Polyline { points } = &resolved.recipe
                && (!self.edition_at_least(ScoreEdition::V0_26)
                    || arrangement.jitter != 0.0
                    || arrangement.path != ArrangementPath::None
                    || arrangement.rhythm_spacing != RhythmSpacing::None
                    || matches!(resolved.anchor, ResolvedPlacementAnchor::EnclosingGroup)
                    || (arrangement.fade == Fade::Directional && points.first() == points.last()))
            {
                return Err("invalid polyline arrangement or edition");
            }
            Self::validate_resolved_recipe(&resolved.recipe, u64::from(arrangement.count))?;
            if matches!(resolved.recipe, ResolvedPlacementRecipe::Cells) {
                return Err("cells recipes belong to cells placement_groups");
            }
        }

        let mut repetition_end = 0;
        for group in &self.repetition_groups {
            let member = &group.member;
            if member.start < repetition_end
                || member.start > member.end
                || (member.start == member.end && member.anchor_indices.is_empty())
                || member.end > self.instructions.len()
            {
                return Err("repetition groups must be nonempty, disjoint and in source order");
            }
            let Some(symbolic) = &member.symbolic else {
                return Err("repetition group requires symbolic member metadata");
            };
            if symbolic.kind != SymbolicMemberKind::Macro {
                return Err("repetition group must own one complete Macro body");
            }
            if matches!(symbolic.owner, ScoreSourceOwner::OrdinaryGroup { .. }) {
                return Err("ordinary group ownership is reserved for cycle members");
            }
            Self::validate_symbolic_member(member, 0, 0)?;
            repetition_end = member.end;
        }

        let mut previous_fill_start = 0;
        let mut fill_ancestors = Vec::<usize>::new();
        for (group_index, group) in self.fill_groups.iter().enumerate() {
            if (group_index > 0 && group.start < previous_fill_start)
                || group.start >= group.end
                || group.end > self.instructions.len()
                || group.members.is_empty()
            {
                return Err("fill groups must be nonempty and in source order");
            }
            while fill_ancestors
                .last()
                .is_some_and(|&parent_index| group.start >= self.fill_groups[parent_index].end)
            {
                fill_ancestors.pop();
            }
            if group.members.iter().any(|member| {
                member.symbolic.as_ref().is_some_and(|symbolic| {
                    matches!(symbolic.owner, ScoreSourceOwner::OrdinaryGroup { .. })
                        && (group.cycle_members.is_none()
                            || symbolic.kind != SymbolicMemberKind::OrdinaryGroup)
                })
            }) {
                return Err("ordinary group ownership is reserved for cycle members");
            }
            if let Some(&parent_index) = fill_ancestors.last() {
                let parent = &self.fill_groups[parent_index];
                let Some(child_source) = self.synthetic_fill_source(group) else {
                    return Err(
                        "nested fill must be a singleton primitive descriptor inside its owner",
                    );
                };
                if group.end > parent.end
                    || !Self::fill_parent_contains_source(parent, group, child_source)
                {
                    return Err("fill group ranges cannot cross or cross source ownership");
                }
            }
            let mut member_end = group.start;
            let mut first_instance = 0;
            for (ordinal, member) in group.members.iter().enumerate() {
                if member.start != member_end
                    || member.start > member.end
                    || member.end > group.end
                    || (member.start == member.end && member.anchor_indices.is_empty())
                {
                    return Err("fill members must partition the group in source order");
                }
                first_instance = Self::validate_symbolic_member(
                    member,
                    u64::try_from(ordinal).map_err(|_| "fill member ordinal overflows")?,
                    first_instance,
                )?;
                member_end = member.end;
            }
            if member_end != group.end {
                return Err("fill members must cover the group and its logical count");
            }
            if let Some(cycle) = &group.cycle_members {
                if !self.edition_at_least(ScoreEdition::V0_14) {
                    return Err("cycle members require Score version 0.14.0");
                }
                Self::validate_cycle_members(cycle, &group.members, group.logical_count)?;
            } else if first_instance != group.logical_count {
                return Err("fill members must cover the group and its logical count");
            }
            if group.target.requires_edition_0_18() && !self.edition_at_least(ScoreEdition::V0_18) {
                return Err("fill target numeric_range requires Score version 0.18.0");
            }
            Self::validate_fill_target(&group.target)?;
            previous_fill_start = group.start;
            fill_ancestors.push(group_index);
        }
        Ok(())
    }

    /// Checks the schema ranges of the values that set renderer work.
    ///
    /// Deserialization accepts any number. Paper-grain and grain-texture
    /// counts grow with their density (a ground density of 1,000 drew 30 MB of
    /// SVG), a legacy grid draws rows x cols cells, and a zero group size makes
    /// legacy expansion slice past its group. Other out-of-range values, such
    /// as polygon sides, are clamped by the renderer and stay accepted.
    pub fn validate_work_ranges(&self) -> Result<(), &'static str> {
        let unit = |value: f64| (0.0..=1.0).contains(&value);
        for template in &self.object_templates {
            template.body.validate_work_ranges()?;
        }
        if let Canvas::Spec(CanvasSpec {
            ground: Some(ground),
            ..
        }) = &self.canvas
            && !unit(ground.density)
        {
            return Err("canvas ground density must be within 0 to 1");
        }
        if let Canvas::Spec(CanvasSpec {
            declared_ratio: Some(ratio),
            ..
        }) = &self.canvas
            && CanvasRatio::reduced(ratio.width_units, ratio.height_units).is_none()
        {
            return Err("canvas declared ratio terms must be within 1 to 10000");
        }
        if let Canvas::Spec(CanvasSpec {
            declared_ratio: None,
            fit: Some(_),
            ..
        }) = &self.canvas
        {
            return Err("canvas fit requires a declared ratio");
        }
        for instruction in &self.instructions {
            if let Some(surface) = &instruction.surface
                && !unit(surface.density)
            {
                return Err("surface density must be within 0 to 1");
            }
            if let Some(arrangement) = &instruction.arrangement {
                let grid_extent =
                    |value: Option<u32>| value.is_none_or(|value| (1..=64).contains(&value));
                if !grid_extent(arrangement.rows) || !grid_extent(arrangement.cols) {
                    return Err("arrangement rows and cols must be within 1 to 64");
                }
                if arrangement.group_size == 0 {
                    return Err("arrangement group_size must be positive");
                }
            }
        }
        Ok(())
    }

    pub fn validate_placement_groups(&self) -> Result<(), &'static str> {
        let is_compact = self.uses_compact_resource_contract();
        let mut previous_end = 0;
        let mut prior_anchors = HashMap::new();
        let mut prior_transforms = HashMap::new();
        for (group_index, group) in self.placement_groups.iter().enumerate() {
            if group.cycle_members.is_some() && !self.edition_at_least(ScoreEdition::V0_14) {
                return Err("cycle members require Score version 0.14.0");
            }
            if group.members.iter().any(|member| {
                member.symbolic.as_ref().is_some_and(|symbolic| {
                    matches!(symbolic.owner, ScoreSourceOwner::OrdinaryGroup { .. })
                        && (group.cycle_members.is_none()
                            || symbolic.kind != SymbolicMemberKind::OrdinaryGroup)
                })
            }) {
                return Err("ordinary group ownership is reserved for cycle members");
            }
            match group.layout {
                GroupLayout::Overlap | GroupLayout::HorizontalSourceOrder
                    if !self.edition_at_least(ScoreEdition::V0_7) =>
                {
                    return Err("placement_groups requires Score version 0.7.0");
                }
                GroupLayout::Scatter | GroupLayout::Tile
                    if !self.edition_at_least(ScoreEdition::V0_8) =>
                {
                    return Err("scatter and tile placement_groups require Score version 0.8.0");
                }
                GroupLayout::Cells if !self.edition_at_least(ScoreEdition::V0_19) => {
                    return Err("cells placement_groups require Score version 0.19.0");
                }
                _ => {}
            }
            // Cells exist only as resolved recipes; the layout and the recipe go together.
            if (group.layout == GroupLayout::Cells)
                != group.resolved.as_ref().is_some_and(|resolved| {
                    matches!(resolved.recipe, ResolvedPlacementRecipe::Cells)
                })
            {
                return Err("cells placement_groups require the resolved cells recipe");
            }
            if group.start < previous_end
                || group.start > group.end
                || (group.start == group.end && group.members.is_empty())
                || group.end > self.instructions.len()
            {
                return Err(
                    "placement group ranges must be nonempty, disjoint and in source order",
                );
            }
            previous_end = group.end;
            if !group.members.is_empty() && !self.edition_at_least(ScoreEdition::V0_9) {
                return Err("placement members require Score version 0.9.0");
            }
            if is_compact {
                let Some(resolved) = &group.resolved else {
                    return Err("Score 0.10 placement groups require resolved metadata");
                };
                if group.members.is_empty()
                    || !resolved.domain.x.is_finite()
                    || !resolved.domain.y.is_finite()
                    || resolved.domain.x <= 0.0
                    || resolved.domain.y <= 0.0
                {
                    return Err("resolved placement group requires members and a positive domain");
                }
                if matches!(resolved.recipe, ResolvedPlacementRecipe::Polyline { .. }) {
                    return Err("polyline requires standalone arrangement");
                }
                Self::validate_resolved_recipe(&resolved.recipe, resolved.logical_count)?;
                Self::validate_placement_anchor(&resolved.anchor)?;
            }
            let mut member_end = group.start;
            let mut anchors = HashSet::new();
            let mut owned_transforms = HashSet::new();
            let mut first_instance = 0;
            for (ordinal, member) in group.members.iter().enumerate() {
                if member.start != member_end
                    || member.start > member.end
                    || member.end > group.end
                    || (member.start == member.end && member.anchor_indices.is_empty())
                {
                    return Err("placement members must partition the group in source order");
                }
                if is_compact {
                    first_instance = Self::validate_symbolic_member(
                        member,
                        u64::try_from(ordinal).map_err(|_| "placement member ordinal overflows")?,
                        first_instance,
                    )?;
                }
                member_end = member.end;
                for &anchor in &member.anchor_indices {
                    if anchor >= self.anchors.len() || !anchors.insert(anchor) {
                        return Err("placement member anchors must be valid and unique");
                    }
                }
                for &index in &member.transform_group_indices {
                    let Some(affine) = self.transform_groups.get(index) else {
                        return Err("placement member transform index exceeds transform groups");
                    };
                    if !owned_transforms.insert(index)
                        || affine.start < member.start
                        || affine.end > member.end
                        || !affine
                            .anchor_indices
                            .iter()
                            .all(|anchor| member.anchor_indices.contains(anchor))
                    {
                        return Err(
                            "placement member transforms must be unique and contained by their owner",
                        );
                    }
                }
            }
            if !group.members.is_empty() && member_end != group.end {
                return Err("placement members must cover the group");
            }
            if let Some(resolved) = &group.resolved {
                if let Some(cycle) = &group.cycle_members {
                    Self::validate_cycle_members(cycle, &group.members, resolved.logical_count)?;
                } else if first_instance != resolved.logical_count {
                    return Err("placement member counts must equal the resolved logical count");
                }
            }
            let anchor_prior = anchors.iter().filter_map(|i| prior_anchors.get(i)).min();
            let transform_prior = owned_transforms
                .iter()
                .filter_map(|i| prior_transforms.get(i))
                .min();
            match (anchor_prior, transform_prior) {
                (Some(a), Some(t)) if a <= t => {
                    return Err("placement groups cannot share anchors");
                }
                (Some(_), Some(_)) | (None, Some(_)) => {
                    return Err("placement groups cannot share owned transforms");
                }
                (Some(_), None) => return Err("placement groups cannot share anchors"),
                (None, None) => {}
            }
            let [x0, y0, x1, y1] = group.at.region;
            if ![x0, y0, x1, y1].into_iter().all(f64::is_finite) || x0 > x1 || y0 > y1 {
                return Err("placement group at region must be finite and ordered");
            }
            if self.instructions[group.start..group.end]
                .iter()
                .any(|instruction| {
                    instruction
                        .arrangement
                        .as_ref()
                        .is_some_and(|arrangement| arrangement.resolved.is_none())
                })
            {
                return Err("placement group members cannot carry arrangements");
            }
            for (affine_index, affine) in self.transform_groups.iter().enumerate() {
                let drawable_overlap = group.start < affine.end && affine.start < group.end;
                let anchor_overlap = affine
                    .anchor_indices
                    .iter()
                    .any(|anchor| anchors.contains(anchor));
                let outer = affine.start <= group.start
                    && group.end <= affine.end
                    && anchors
                        .iter()
                        .all(|anchor| affine.anchor_indices.contains(anchor));
                let inner = owned_transforms.contains(&affine_index);
                if (drawable_overlap || anchor_overlap) && !outer && !inner {
                    return Err(
                        "an overlapping affine group must contain the placement group or fit one member",
                    );
                }
            }
            for anchor in anchors {
                prior_anchors.entry(anchor).or_insert(group_index);
            }
            for index in owned_transforms {
                prior_transforms.entry(index).or_insert(group_index);
            }
        }
        Ok(())
    }

    /// Whether an instruction draws a free line (Score 0.21.0).
    #[must_use]
    pub fn uses_free_line(&self) -> bool {
        instructions_use_free_line(&self.instructions)
    }

    /// Whether an instruction names a process (Score 0.25.0).
    #[must_use]
    pub fn uses_process(&self) -> bool {
        instructions_use_process(&self.instructions)
    }

    /// Reject descriptors introduced after the declared Score edition or with
    /// geometry that belongs to an open arc.
    pub fn validate_schema_edition(&self) -> Result<(), &'static str> {
        for mark in self.instructions.iter().chain(
            self.object_templates
                .iter()
                .flat_map(|t| &t.body.instructions),
        ) {
            if mark.fade_within.is_some() {
                if !self.edition_at_least(ScoreEdition::V0_29) {
                    return Err("fade_within requires Score version 0.29.0");
                }
                if mark.primitive == Primitive::Point
                    || mark
                        .arrangement
                        .as_ref()
                        .is_some_and(|a| a.count != 1 || a.group_size != 1 || a.fade != Fade::None)
                {
                    return Err("fade_within requires a single non-point mark");
                }
            }
            if mark.uses_stated_measures() && !self.edition_at_least(ScoreEdition::V0_31) {
                return Err("outline_width and fixed_length require Score version 0.31.0");
            }
            if let Some(width) = mark.outline_width
                && (!matches!(
                    mark.primitive,
                    Primitive::Circle | Primitive::Ellipse | Primitive::Arc
                ) || mark.arc_form == Some(ArcForm::Crescent)
                    || !(width > 0. && width <= 1.))
            {
                return Err("invalid outline width");
            }
            if !mark.uses_path_geometry() {
                continue;
            }
            if !self.edition_at_least(ScoreEdition::V0_28) {
                return Err("path geometry requires Score version 0.28.0");
            }
            if (mark.path.is_some() || mark.stroke_width.is_some())
                && !matches!(mark.primitive, Primitive::Line | Primitive::FreeLine)
            {
                return Err("only lines take a path or stroke width");
            }
            if let Some(points) = &mark.path
                && (!(3..=48).contains(&points.len())
                    || points.windows(2).any(|w| w[0] == w[1])
                    || points.iter().any(|p| !p.x.is_finite() || !p.y.is_finite())
                    || mark.from_.is_none()
                    || mark.to.is_none())
            {
                return Err("invalid stroke path");
            }
            if let Some(widths) = mark.stroke_width
                && !widths.iter().all(|&w| w > 0. && w <= 1.)
            {
                return Err("invalid stroke width");
            }
            if mark
                .arrangement
                .as_ref()
                .is_some_and(|a| a.follow_path == Some(true))
                && (mark.rotation.is_some()
                    || mark.path.is_some()
                    || mark.arrangement.as_ref().unwrap().count < 2)
            {
                return Err("invalid path rotation");
            }
        }
        self.validate_compact_score_0_10()?;
        if (self
            .instructions
            .iter()
            .any(|instruction| instruction.weight == Weight::TechnicalPen)
            || self.object_templates.iter().any(|template| {
                template
                    .body
                    .instructions
                    .iter()
                    .any(|instruction| instruction.weight == Weight::TechnicalPen)
            }))
            && !self.edition_at_least(ScoreEdition::V0_27)
        {
            return Err("technical pen requires Score version 0.27.0");
        }
        if !self.object_templates.is_empty() && !self.edition_at_least(ScoreEdition::V0_23) {
            return Err("object templates require Score version 0.23.0");
        }
        if instructions_use_tools_of_edition_0_24(&self.instructions)
            && !self.edition_at_least(ScoreEdition::V0_24)
        {
            return Err("a Saijiki v3 tool requires Score version 0.24.0");
        }
        if self.uses_process() && !self.edition_at_least(ScoreEdition::V0_25) {
            return Err("process requires Score version 0.25.0");
        }
        let mut owners = std::collections::BTreeSet::new();
        for template in &self.object_templates {
            if !owners.insert(template.instruction_index) {
                return Err("object template owners must be unique");
            }
            if template
                .aspect
                .iter()
                .any(|dimension| !(1..=16).contains(dimension))
            {
                return Err("object template aspect is out of range");
            }
            if !self
                .instructions
                .get(template.instruction_index)
                .is_some_and(|instruction| instruction.primitive == Primitive::Square)
            {
                return Err("object template requires a square owner");
            }
            if !template.body.object_templates.is_empty() {
                return Err("nested object templates are not supported");
            }
            if !template.body.placement_groups.is_empty()
                || !template.body.mirror_relations.is_empty()
            {
                return Err("object template body cannot contain placement groups");
            }
            if template.body.repetition_groups.iter().any(|group| {
                group
                    .member
                    .symbolic
                    .as_ref()
                    .is_none_or(|symbolic| symbolic.instance_count != 1)
            }) {
                return Err("object template body repetition must have one instance");
            }
            template.body.validate_schema_edition()?;
            // A process is read by the main route of the renderer only.
            if template.body.uses_process() {
                return Err("object template body cannot contain process");
            }
        }
        if self.uses_free_line() && !self.edition_at_least(ScoreEdition::V0_21) {
            return Err("free_line requires Score version 0.21.0");
        }
        self.validate_mirror_relations()?;
        if !self.anchors.is_empty() && !self.edition_at_least(ScoreEdition::V0_6) {
            return Err("anchors requires Score version 0.6.0");
        }
        for anchor in &self.anchors {
            if anchor.position.is_some() == anchor.at.is_some() {
                return Err("anchors require exactly one position or at");
            }
            if let Some(position) = anchor.position
                && (!position.x.is_finite()
                    || !position.y.is_finite()
                    || !(0.0..=1.0).contains(&position.x)
                    || !(0.0..=1.0).contains(&position.y))
            {
                return Err("anchor position must be finite and within the unit canvas");
            }
            if let Some(at) = &anchor.at {
                let [x0, y0, x1, y1] = at.region;
                if ![x0, y0, x1, y1].into_iter().all(f64::is_finite) || x0 > x1 || y0 > y1 {
                    return Err("anchor at region must be finite and ordered");
                }
            }
        }
        self.validate_transform_groups()?;
        // A saved Score before 0.20.0 may hold a connection to a closed shape:
        // it stays valid and keeps its older performance (the relation is
        // omitted). Only the new relation types need the edition.
        if self.instructions.iter().any(|instruction| {
            instruction
                .relation
                .as_ref()
                .is_some_and(|relation| relation.kind.is_joint())
        }) && !self.edition_at_least(ScoreEdition::V0_20)
        {
            return Err("joint relations require Score version 0.20.0");
        }
        for instruction in &self.instructions {
            if let Some(relation) = &instruction.relation {
                if relation.target_instruction_index.is_some()
                    && relation.target_anchor_index.is_some()
                {
                    return Err("relation target instruction and anchor are exclusive");
                }
                if let Some(position) = &relation.target_path_position {
                    if relation.kind != RelationType::Connected
                        || relation.target_instruction_index.is_none()
                        || relation.target_anchor_index.is_some()
                    {
                        return Err(
                            "relation target_path_position requires a connected instruction target",
                        );
                    }
                    match position {
                        TargetPathPosition::Exact(position) => {
                            if !self.edition_at_least(ScoreEdition::V0_11) {
                                return Err(
                                    "relation target_path_position requires Score version 0.11.0",
                                );
                            }
                            if !position.is_finite() || !(0.0..=1.0).contains(position) {
                                return Err(
                                    "relation target_path_position must be finite and within 0 to 1",
                                );
                            }
                        }
                        TargetPathPosition::Selection(TargetPathSelection::Interior) => {
                            if !self.edition_at_least(ScoreEdition::V0_13) {
                                return Err(
                                    "relation interior target_path_position requires Score version 0.13.0",
                                );
                            }
                            if !relation
                                .target_instruction_index
                                .and_then(|index| self.instructions.get(index))
                                .is_some_and(|target| {
                                    matches!(target.primitive, Primitive::Line | Primitive::Arc)
                                })
                            {
                                return Err(
                                    "relation interior target_path_position requires a Line or Arc target",
                                );
                            }
                        }
                    }
                }
                if relation.target_path_position.is_some() && relation.target_endpoint.is_some() {
                    return Err("relation target path position and endpoint are exclusive");
                }
                if relation.target_endpoint.is_some() {
                    if !self.edition_at_least(ScoreEdition::V0_12) {
                        return Err("relation target_endpoint requires Score version 0.12.0");
                    }
                    if relation.kind != RelationType::Connected
                        || relation.target_instruction_index.is_none()
                        || relation.target_anchor_index.is_some()
                    {
                        return Err(
                            "relation target_endpoint requires a connected instruction target",
                        );
                    }
                }
                if let Some(anchor_index) = relation.target_anchor_index {
                    if !self.edition_at_least(ScoreEdition::V0_6) {
                        return Err("relation target_anchor_index requires Score version 0.6.0");
                    }
                    if anchor_index >= self.anchors.len() {
                        return Err("relation target_anchor_index exceeds anchors");
                    }
                }
            }
            if instruction.surface_intensity != SurfaceIntensity::Normal {
                if !self.edition_at_least(ScoreEdition::V0_3) {
                    return Err("surface_intensity requires Score version 0.3.0");
                }
                if !instruction.is_closed_solid_fill()
                    && !self.edition_at_least(ScoreEdition::V0_17)
                {
                    return Err(
                        "surface_intensity on a stroke or a textured surface requires Score version 0.17.0",
                    );
                }
            }
            if instruction
                .surface
                .as_ref()
                .is_some_and(|surface| surface.texture == SurfaceTexture::Sweep)
                && !self.edition_at_least(ScoreEdition::V0_17)
            {
                return Err("surface texture sweep requires Score version 0.17.0");
            }
            if instruction
                .surface
                .as_ref()
                .is_some_and(|surface| surface.texture == SurfaceTexture::Brushmarks)
                && !self.edition_at_least(ScoreEdition::V0_22)
            {
                return Err("surface texture brushmarks requires Score version 0.22.0");
            }
            if instruction.ink_spread.is_some() && !self.edition_at_least(ScoreEdition::V0_12) {
                return Err("ink_spread requires Score version 0.12.0");
            }
            if matches!(
                instruction.thinness,
                Some(Thinness::Thick | Thinness::ExtraThick)
            ) && !self.edition_at_least(ScoreEdition::V0_16)
            {
                return Err("thick thinness requires Score version 0.16.0");
            }
            if instruction.arc_form != Some(ArcForm::Crescent) {
                continue;
            }
            if !self.edition_at_least(ScoreEdition::V0_2) {
                return Err("arc_form requires Score version 0.2.0");
            }
            if instruction.primitive != Primitive::Arc {
                return Err("arc_form=crescent requires primitive=arc");
            }
            if !instruction.filled {
                return Err("arc_form=crescent requires filled=true");
            }
            if instruction.center.is_none() && instruction.at.is_none() {
                return Err("arc_form=crescent requires center or at");
            }
            if !matches!(instruction.size, Some(size) if size.x > 0.0 && size.y > 0.0) {
                return Err("arc_form=crescent requires a positive size");
            }
            if instruction.radius.is_some()
                || instruction.position.is_some()
                || instruction.angle_start.is_some()
                || instruction.angle_end.is_some()
            {
                return Err("arc_form=crescent cannot carry open-arc geometry");
            }
            if matches!(instruction.surface, Some(ref surface) if surface.texture != SurfaceTexture::None)
            {
                return Err("arc_form=crescent uses filled instead of a surface texture");
            }
        }
        Ok(())
    }

    /// Validates the structural contract shared by Score-producing hosts and
    /// the renderer before it performs any transform.
    pub fn validate_transform_groups(&self) -> Result<(), &'static str> {
        self.validate_placement_groups()?;
        if self.transform_groups.is_empty() {
            return Ok(());
        }
        if !self.edition_at_least(ScoreEdition::V0_4) {
            return Err("transform_groups requires Score version 0.4.0");
        }

        // Instructions before each index that carry an unresolved arrangement,
        // so every group's range is checked in constant time.
        let mut unresolved_before = Vec::with_capacity(self.instructions.len() + 1);
        unresolved_before.push(0_usize);
        for instruction in &self.instructions {
            let unresolved = instruction
                .arrangement
                .as_ref()
                .is_some_and(|arrangement| arrangement.resolved.is_none());
            unresolved_before
                .push(unresolved_before[unresolved_before.len() - 1] + usize::from(unresolved));
        }
        let mut forest = TransformGroupForest::new(self.anchors.len(), self.transform_groups.len());
        for (group_index, group) in self.transform_groups.iter().enumerate() {
            if group.start > group.end
                || (group.start == group.end && group.anchor_indices.is_empty())
            {
                return Err("transform group range must be nonempty unless it owns anchors");
            }
            if group.end > self.instructions.len() {
                return Err("transform group range exceeds the instruction list");
            }
            if !group.rotation_degrees.is_finite() {
                return Err("transform group rotation_degrees must be finite");
            }
            if !group.scale_x.is_finite() || !group.scale_y.is_finite() {
                return Err("transform group scale must be finite");
            }
            if !group.translate_x.is_finite() || !group.translate_y.is_finite() {
                return Err("transform group translation must be finite");
            }
            if !self.edition_at_least(ScoreEdition::V0_5)
                && (group.scale_x != 1.0
                    || group.scale_y != 1.0
                    || group.translate_x != 0.0
                    || group.translate_y != 0.0)
            {
                return Err("scale or translation requires Score version 0.5.0");
            }
            if unresolved_before[group.end] > unresolved_before[group.start] {
                return Err("transform group members cannot carry arrangements");
            }

            let mut fixed_indices = HashSet::new();
            for &fixed_index in &group.fixed_position_indices {
                if fixed_index < group.start || fixed_index >= group.end {
                    return Err("transform group fixed_position_indices must be within its range");
                }
                if !fixed_indices.insert(fixed_index) {
                    return Err("transform group fixed_position_indices must be unique");
                }
            }

            let mut anchor_indices = HashSet::new();
            for &anchor_index in &group.anchor_indices {
                if anchor_index >= self.anchors.len() {
                    return Err("transform group anchor_indices exceeds anchors");
                }
                if !anchor_indices.insert(anchor_index) {
                    return Err("transform group anchor_indices must be unique");
                }
            }
            if !group.anchor_indices.is_empty() && !self.edition_at_least(ScoreEdition::V0_6) {
                return Err("transform group anchor_indices requires Score version 0.6.0");
            }

            forest.admit(
                &self.transform_groups,
                group_index,
                &anchor_indices,
                &fixed_indices,
            )?;
        }
        Ok(())
    }
}

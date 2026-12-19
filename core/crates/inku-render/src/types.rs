//! Renderer-owned transport and output types.
//!
//! Score value types are owned by `inku-score` and re-exported here to
//! preserve the existing `inku_render::types` source API.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub use inku_score::types::*;
pub use inku_score::{
    ScoreErrorPolicy, ScoreExecutionDiagnostic, ScoreExecutionDisposition, ScoreExecutionReason,
    ScoreExecutionSummary,
};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CanvasSize {
    pub width: f64,
    pub height: f64,
    /// Paper beyond this canvas on each side, in its units. A fitted frame
    /// (render engine 93) draws its marks in the frame's own canvas, and its
    /// filter, mask and stroke-reach regions extend over the margins to the
    /// paper's edges. Zero otherwise, and then not written.
    #[serde(default, skip_serializing_if = "Bleed::is_none")]
    pub bleed: Bleed,
}

/// Margins of paper around a canvas, the same on opposite sides.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Bleed {
    pub x: f64,
    pub y: f64,
}

impl Bleed {
    #[must_use]
    pub fn is_none(&self) -> bool {
        self.x == 0.0 && self.y == 0.0
    }
}

impl CanvasSize {
    #[must_use]
    pub const fn new(width: f64, height: f64) -> Self {
        Self {
            width,
            height,
            bleed: Bleed { x: 0.0, y: 0.0 },
        }
    }

    #[must_use]
    pub fn unit(self) -> f64 {
        self.width.min(self.height)
    }

    /// The paper's extent in this canvas's units: `[x0, y0, x1, y1]`. Without
    /// bleed it is `[-0, -0, width, height]`, so a region computed from it
    /// has the bits a region computed from the canvas had.
    #[must_use]
    pub fn paper(self) -> [f64; 4] {
        [
            -self.bleed.x,
            -self.bleed.y,
            self.width + self.bleed.x,
            self.height + self.bleed.y,
        ]
    }
}

macro_rules! string_enum {
    ($name:ident { $($variant:ident),+ $(,)? }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($variant),+ }
    };
}
string_enum!(SvgProfile {
    Display,
    Editable,
    Compat,
    // Editable's groups and IDs with display's appearance, so that a host can
    // draw each instruction group on its own, in time.
    Live,
});

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RenderOptions {
    pub resolved_color_map: BTreeMap<String, String>,
    pub catalog_id: Option<String>,
    pub canvas: CanvasSize,
    pub canvas_aspect_id: String,
    pub svg_profile: SvgProfile,
    pub render_seed: Option<Seed>,
    pub composition_seed: Option<Seed>,
    pub wild: bool,
    #[serde(default)]
    pub error_policy: ScoreErrorPolicy,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RenderRequest {
    pub score: Score,
    pub options: RenderOptions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SurfaceTextureMetadata {
    pub instruction_index: usize,
    pub texture: SurfaceTexture,
    pub density: f64,
    pub opacity: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RenderResourceFailure {
    BudgetExceeded {
        exceeded: inku_score::ResourceBudgetExceeded,
    },
    ArithmeticOverflow {
        dimension: inku_score::ResourceDimension,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RenderResourceOmission {
    pub owner: inku_score::SavedScoreResourceOwner,
    pub cause_owner: inku_score::SavedScoreResourceOwner,
    pub failure: RenderResourceFailure,
    pub disposition: inku_score::SavedScoreResourceDisposition,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RenderResourceExecution {
    pub accounting_id: String,
    pub demand: inku_score::ResourceDemand,
    pub omissions: Vec<RenderResourceOmission>,
    pub relation_omissions: Vec<inku_score::SavedScoreRelationDiagnostic>,
}

/// Something the renderer replaced so that it could keep drawing.
///
/// Hosts show it with the work and log it; the drawing itself went ahead.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RenderWarning {
    /// A host color value that was not `#rrggbb`. A named color was drawn in
    /// its default; a catalog entry (`palette:…`) or other key was left out.
    /// Only the name is kept, never the value.
    InvalidColor { name: String },
    /// The Score's version is newer than this core reads (a newer inku wrote
    /// it). It was drawn by the latest edition this core knows, so it may not
    /// look as it did. `name` is the version. `ignored_fields` are the fields
    /// of the Score this core did not read (an instruction's as
    /// `instructions.<name>`). `omitted_instructions` are the instructions it
    /// drew nothing for, because they name a value this core does not know,
    /// and `reason` is what it could not read in the first of them.
    NewerScoreVersion {
        name: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        ignored_fields: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        omitted_instructions: Vec<usize>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
    },
    /// The Score's version is one no edition has (`0.9.5`, `x`, empty) and is
    /// not newer than the latest. It was drawn from the parts that could be
    /// read. `name` is the version; `ignored_fields` are as in
    /// [`RenderWarning::NewerScoreVersion`].
    UnsupportedScoreVersion {
        name: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        ignored_fields: Vec<String>,
    },
    /// The Score uses a field newer than its own version (a saved Score with no
    /// version, read as 0.1.0, is the usual one). It was drawn as it is.
    /// `name` is the version and `reason` the core's words for the field.
    ScoreVersionMismatch { name: String, reason: String },
    /// A scraped mark (削り跡) kept less than 5% of its box as paint and
    /// residue, so it reads as gone rather than scraped. The mark was drawn.
    ProcessScrapeResidueSmall { instruction_index: usize },
    /// The reserves (塗り残し) cover no drawn mark, so they leave no trace.
    ProcessReserveUnused { instruction_index: usize },
    /// The reserves cover more than half of the box of a drawn mark.
    ProcessReserveCovers { instruction_index: usize },
    /// One arc of a closed pair named a process; the pair was drawn without it.
    ProcessDroppedOnArcPair { instruction_index: usize },
    /// The shape of the reserves was too complex to melt, so the reserves that
    /// share it were not drawn (`instruction_index` is the first of them).
    ProcessReserveTooComplex { instruction_index: usize },
    /// A Compat export could not cut a scraped mark within its limits, so the
    /// mark was drawn whole.
    ProcessScrapeKept {
        instruction_index: usize,
        reason: CutKeptReason,
    },
    /// A Compat export could not cut the reserves out of a mark of this
    /// instruction within its limits, even in its plain shape, so the mark was
    /// drawn without the hole. Once for each instruction.
    ProcessReserveKept {
        instruction_index: usize,
        reason: CutKeptReason,
    },
}

/// The kinds of [`RenderWarning`] a host shows as a note beside the drawing, and
/// not only among the diagnostics: the work was drawn by a newer or an unknown
/// version of the Score. `fixtures/render-notice-kinds.json` holds the same list
/// for the Web, Android and Swift tests.
pub const RENDER_NOTICE_KINDS: [&str; 2] = ["newer_score_version", "unsupported_score_version"];

impl RenderWarning {
    /// Whether a host shows this warning as a note beside the drawing.
    #[must_use]
    pub fn is_notice(&self) -> bool {
        matches!(
            self,
            Self::NewerScoreVersion { .. } | Self::UnsupportedScoreVersion { .. }
        )
    }
}

/// Which limit kept a mark whole in a Compat export: uncut by its scraping
/// ([`RenderWarning::ProcessScrapeKept`]) or by the reserves over it
/// ([`RenderWarning::ProcessReserveKept`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CutKeptReason {
    /// The work of cutting (edge pairs, scans, curves and dashes).
    Work,
    /// The points of the paint or of its cut.
    Vertices,
    /// The nodes or depth of the mark's tree.
    Nodes,
    /// The cut would have added more than the bytes a mark may gain.
    Bytes,
    /// The mark has paint the cut does not handle.
    Unsupported,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RenderMetadata {
    pub render_engine_id: String,
    pub render_engine_version: String,
    pub render_texture_version: String,
    pub render_texture_profile: SvgProfile,
    pub texture_degraded: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub render_canvas_ground: Option<CanvasGroundSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub render_surface_textures: Vec<SurfaceTextureMetadata>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub execution: Option<ScoreExecutionSummary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource_execution: Option<RenderResourceExecution>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub render_warnings: Vec<RenderWarning>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RenderOutput {
    pub svg: String,
    pub metadata: RenderMetadata,
}

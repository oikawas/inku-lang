//! Platform-independent render core for inku.
//!
//! Portability Boundary 2 starts with a deliberately small crate surface. Render
//! semantics move here in later stages; the crate must never depend on a host SDK.

#![forbid(unsafe_code)]

mod accepted_fills;
pub mod affine;
mod affine_geometry;
mod anchor_schedule;
pub mod arc;
pub mod arrangement;
pub(crate) mod arrangement_performance;
mod band;
mod broken_line;
mod brush_dir;
pub mod checked_performance;
pub mod cloudform;
pub mod compat_clip;
pub mod determinism;
mod edges;
pub mod effects;
mod element_bounds;
mod fade_within;
pub mod fill_geometry;
pub mod fills;
mod flat_brush;
pub(crate) mod free_line;
pub mod geometry;
#[cfg(feature = "geometry-export")]
pub mod geometry_export;
pub mod ground;
mod ground_patterns;
pub mod group;
mod ink_spread;
mod joint_relation;
pub mod layers;
mod mark_geometry;
mod mark_paths;
pub mod marks;
pub mod materials;
mod media;
mod member_sway;
mod mix;
mod object_template;
pub mod palette;
pub mod performance;
pub mod placement;
pub mod planning;
mod process;
pub mod reference;
pub mod render;
mod render_fill_scopes;
pub mod stroke;
pub mod support;
mod surface_geometry;
pub mod surfaces;
pub mod svg;
mod typed_performance;
pub mod types;
mod wash;

/// Version of the Rust host boundary, independent from the Render Engine version.
pub const CORE_API_VERSION: &str = "0.1.0";

/// Canonical engine identity owned by the portable core and exposed by every host binding.
pub const RENDER_ENGINE_ID: &str = "default";
pub const RENDER_ENGINE_VERSION: &str = "126";

/// Report the host-boundary version for binding and packaging smoke tests.
#[must_use]
pub const fn core_api_version() -> &'static str {
    CORE_API_VERSION
}

/// Report the engine identity without duplicating it in host adapters.
#[must_use]
pub const fn render_engine_identity() -> (&'static str, &'static str) {
    (RENDER_ENGINE_ID, RENDER_ENGINE_VERSION)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boundary_version_is_explicit() {
        assert_eq!(core_api_version(), "0.1.0");
    }

    #[test]
    fn engine_identity_is_owned_by_the_core() {
        assert_eq!(render_engine_identity(), ("default", "126"));
    }
}

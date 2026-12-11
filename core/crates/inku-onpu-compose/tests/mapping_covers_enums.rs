//! T-MAP-1: the mapping table has a row for every value of each Score enum it
//! maps, and no other rows.
//!
//! Enums made with `=> "name"` in `inku-score` have `ALL`. For the others the
//! values are listed here, and `listed!` also writes an exhaustive `match`, so
//! a value added to the Score stops this test from compiling until the table
//! and the list name it.

use std::collections::{BTreeMap, BTreeSet};

use inku_onpu_compose::mapping_asset;
use inku_score::{
    Amplitude, ArrangementPath, CarveDepth, Color, Density, Fade, Frequency, GroundMaterial,
    Layout, LineStyle, PresenceIntensity, PresenceKind, Primitive, Process, Quality, RelationType,
    RhythmSpacing, SurfaceDirection, SurfaceIntensity, SurfaceSpacingGradient, SurfaceTexture,
    Thinness, Weight,
};
use serde::Serialize;

macro_rules! listed {
    ($ty:ident { $($variant:ident),+ $(,)? }) => {{
        #[allow(dead_code)]
        fn exhaustive(value: $ty) {
            match value {
                $($ty::$variant)|+ => {}
            }
        }
        vec![$($ty::$variant),+]
    }};
}

/// The names a Score stores for `values`.
fn names<T: Serialize>(values: &[T]) -> BTreeSet<String> {
    values
        .iter()
        .map(|value| {
            serde_json::to_value(value)
                .unwrap()
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect()
}

fn keys<V>(table: &BTreeMap<String, V>) -> BTreeSet<String> {
    table.keys().cloned().collect()
}

#[test]
fn weight_rows_cover_every_tool() {
    let mapping = mapping_asset();
    let all = names(Weight::ALL);
    assert_eq!(all.len(), 17);
    assert_eq!(keys(&mapping.weight_voice), all);
    assert_eq!(keys(&mapping.weight_alias), all);
    // The six older tools record their successors; a successor is not old.
    let older = names(&[
        Weight::Rotring,
        Weight::Crayon,
        Weight::BrushThin,
        Weight::BrushThick,
        Weight::Burin,
        Weight::Drypoint,
    ]);
    for (tool, successor) in &mapping.weight_alias {
        assert!(all.contains(successor), "{tool}");
        assert!(!older.contains(successor), "{tool} → {successor}");
        if !older.contains(tool) {
            assert_eq!(tool, successor);
        }
    }
}

#[test]
fn color_rows_split_every_colour_into_pitched_and_achromatic() {
    let mapping = mapping_asset();
    let pitched = keys(&mapping.light_wavelength_nm);
    let achromatic: BTreeSet<String> = mapping.achromatic.iter().cloned().collect();
    assert!(pitched.is_disjoint(&achromatic));
    assert_eq!(
        pitched.union(&achromatic).cloned().collect::<BTreeSet<_>>(),
        names(Color::ALL)
    );
    for (color, wavelengths) in &mapping.light_wavelength_nm {
        assert!(!wavelengths.is_empty(), "{color}");
        assert!(
            wavelengths.iter().all(|nm| (380..=750).contains(nm)),
            "{color}"
        );
    }
    let mut drones = achromatic;
    drones.insert("chromatic".into());
    assert_eq!(keys(&mapping.background_drone), drones);
}

#[test]
fn thinness_rows_cover_every_thinness_and_none() {
    let mut all = names(&listed!(Thinness {
        Fine,
        ExtraFine,
        Thick,
        ExtraThick
    }));
    all.insert("none".into());
    assert_eq!(keys(&mapping_asset().thinness_octave), all);
}

#[test]
fn style_rows_cover_every_line_style() {
    let all = names(&listed!(LineStyle {
        Solid,
        Dashed,
        Dotted,
        DashDot
    }));
    let table = &mapping_asset().style_gate_milli;
    assert_eq!(keys(table), all);
    for gates in table.values() {
        assert!(!gates.is_empty() && gates.iter().all(|gate| (1..=1000).contains(gate)));
    }
}

#[test]
fn primitive_rows_cover_every_primitive() {
    assert_eq!(keys(&mapping_asset().primitive_rule), names(Primitive::ALL));
}

#[test]
fn texture_rows_cover_every_surface_texture() {
    assert_eq!(
        keys(&mapping_asset().texture_rule),
        names(SurfaceTexture::ALL)
    );
}

#[test]
fn surface_direction_rows_cover_every_direction() {
    let all = names(&listed!(SurfaceDirection {
        None,
        Horizontal,
        Vertical,
        DiagonalRising,
        DiagonalFalling,
    }));
    assert_eq!(keys(&mapping_asset().surface_direction_rule), all);
}

#[test]
fn spacing_gradient_rows_cover_every_gradient() {
    let all = names(&listed!(SurfaceSpacingGradient {
        None,
        CoarseToDense,
        DenseToCoarse,
    }));
    assert_eq!(keys(&mapping_asset().spacing_gradient_rule), all);
}

/// `SurfaceIntensity` is not made by `string_enum!`; its three values are written here.
#[test]
fn intensity_rows_cover_every_surface_intensity() {
    let all = names(&listed!(SurfaceIntensity {
        Normal,
        Dense,
        Faint
    }));
    assert_eq!(keys(&mapping_asset().intensity_milli), all);
}

#[test]
fn ground_rows_cover_every_ground_material() {
    let table = &mapping_asset().ground_alias;
    let all = names(GroundMaterial::ALL);
    assert_eq!(keys(table), all);
    for (material, sounds_as) in table {
        assert!(
            all.contains(sounds_as) && sounds_as != "plain",
            "{material}"
        );
    }
    assert_eq!(table["plain"], "paper");
}

#[test]
fn layout_rows_cover_every_layout() {
    let all = names(&listed!(Layout {
        Horizontal,
        Vertical,
        Radial,
        Scatter,
        Grid,
    }));
    assert_eq!(keys(&mapping_asset().layout_rule), all);
}

#[test]
fn path_rows_cover_every_arrangement_path() {
    let all = names(&listed!(ArrangementPath {
        None,
        Diagonal,
        Wave,
        TopToBottom,
        LeftToRight,
        RightHalf,
    }));
    assert_eq!(keys(&mapping_asset().path_rule), all);
}

#[test]
fn rhythm_spacing_rows_cover_every_spacing() {
    let all = names(&listed!(RhythmSpacing {
        None,
        Syncopated,
        Accelerando,
        Loose,
    }));
    assert_eq!(keys(&mapping_asset().rhythm_spacing_rule), all);
}

#[test]
fn fade_rows_cover_every_fade() {
    assert_eq!(keys(&mapping_asset().fade_rule), names(Fade::ALL));
}

#[test]
fn density_rows_cover_every_density() {
    assert_eq!(
        keys(&mapping_asset().density_subdivision),
        names(Density::ALL)
    );
}

#[test]
fn process_rows_cover_every_process() {
    assert_eq!(keys(&mapping_asset().process_rule), names(Process::ALL));
}

#[test]
fn carve_rows_cover_every_carve_depth() {
    let all = names(&listed!(CarveDepth {
        Light,
        Half,
        Bright
    }));
    let table = &mapping_asset().carve_depth_cdb;
    assert_eq!(keys(table), all);
    assert!(table.values().all(|cdb| *cdb < 0));
}

#[test]
fn variation_depth_rows_cover_every_amplitude() {
    let all = names(&listed!(Amplitude {
        Fine,
        Medium,
        Broad
    }));
    assert_eq!(keys(&mapping_asset().variation.depth_cents), all);
}

#[test]
fn variation_period_rows_cover_every_frequency() {
    let all = names(&listed!(Frequency { Slow, Medium, High }));
    let table = &mapping_asset().variation.cycles_per_loop;
    assert_eq!(keys(table), all);
    assert!(table.values().all(|k| *k >= 1));
}

#[test]
fn variation_shape_rows_cover_every_quality() {
    let all = names(&listed!(Quality {
        None,
        White,
        Perlin,
        Pink,
        Wave,
    }));
    let table = &mapping_asset().variation.quality_shape;
    assert_eq!(keys(table), all);
    for shape in table.values().flatten() {
        assert!(["Sine", "Smooth", "Pink", "Jitter"].contains(&shape.as_str()));
    }
}

#[test]
fn presence_voice_rows_cover_every_presence_kind() {
    let all = names(&listed!(PresenceKind {
        None,
        FigureLike,
        CreatureLike,
        GroupLike,
    }));
    assert_eq!(keys(&mapping_asset().presence_voice), all);
}

#[test]
fn presence_peak_rows_cover_every_presence_intensity() {
    let all = names(&listed!(PresenceIntensity { Low, Medium, High }));
    let table = &mapping_asset().presence_peak_milli;
    assert_eq!(keys(table), all);
    assert!(table.values().all(|peak| (1..=1000).contains(peak)));
}

#[test]
fn relation_rows_cover_every_relation_type() {
    let all = names(&listed!(RelationType {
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
    }));
    assert_eq!(keys(&mapping_asset().relation_rule), all);
}

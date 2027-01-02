//! I-869, I-867, turned faces and I-871: brushing and fades that keep to the shape.
use inku_render::render::render;
use inku_render::types::{CanvasSize, RenderOptions, RenderRequest, SvgProfile};
use inku_score::math::DetFloat;
use serde_json::{Value, json};

fn draw(mark: Value) -> String {
    let score = serde_json::from_value(json!({"version":"0.28.0","instructions":[mark]})).unwrap();
    render(RenderRequest {
        score,
        options: RenderOptions {
            resolved_color_map: [("blue".to_owned(), "#0000cc".to_owned())].into(),
            catalog_id: None,
            canvas: CanvasSize::new(1000.0, 1000.0),
            canvas_aspect_id: "square".into(),
            svg_profile: SvgProfile::Display,
            render_seed: Some(431),
            composition_seed: Some(431),
            wild: false,
            error_policy: Default::default(),
        },
    })
    .unwrap()
    .svg
}

fn band(path: &[[f64; 2]], width: f64, weight: &str) -> String {
    draw(
        json!({"primitive":"line","from":path[0],"to":path[path.len()-1],"path":path,
        "stroke_width":[width,width],"weight":weight,"color":"blue"}),
    )
}

fn ring() -> Vec<[f64; 2]> {
    let mut path: Vec<[f64; 2]> = (0..32)
        .map(|k| {
            let (sin, cos) = (f64::from(k) / 32.0 * std::f64::consts::TAU).dsin_cos();
            [0.5 + 0.3 * cos, 0.5 + 0.3 * sin]
        })
        .collect();
    path.push(path[0]);
    path
}

/// The runs of the streaks of a curved band, in the light and the dark mask.
fn streaks(svg: &str) -> Vec<Vec<[f64; 2]>> {
    // Only the masks: the shared brush tile is drawn with strokes too.
    svg.split("<mask ")
        .skip(1)
        .map(|mask| mask.split("</mask>").next().unwrap())
        .flat_map(|mask| mask.split("<g fill=\"none\" stroke=\"white\"").skip(1))
        .flat_map(|group| group.split("</g>").next().unwrap().split(" d=\"").skip(1))
        .flat_map(|tag| tag.split('"').next().unwrap().split('M').skip(1))
        .map(|run| {
            let n: Vec<f64> = run
                .split(['L', ' '])
                .filter_map(|s| s.parse().ok())
                .collect();
            n.chunks(2).map(|p| [p[0], p[1]]).collect()
        })
        .collect()
}

#[test]
fn streaks_of_a_curved_band_run_along_it() {
    for weight in ["gouache", "brush_thick"] {
        let svg = band(&ring(), 0.1, weight);
        let mut seen = [0; 4];
        let mut across = 0.0;
        for run in streaks(&svg) {
            // A streak bows a little, so its two ends give its direction.
            if let [a, .., b] = run[..] {
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let (rx, ry) = ((a[0] + b[0]) / 2. - 500., (a[1] + b[1]) / 2. - 500.);
                if dx.dhypot(dy) < 20. {
                    continue;
                }
                // Across the road would be along the radius.
                let radial = (dx * rx + dy * ry).abs() / (dx.dhypot(dy) * rx.dhypot(ry));
                assert!(radial < 0.35, "{weight}: {radial}");
                across += radial;
                let quarter = usize::from(rx.abs() < ry.abs()) * 2
                    + usize::from(if rx.abs() < ry.abs() { ry } else { rx } > 0.);
                seen[quarter] += 1;
            }
        }
        assert!(seen.iter().all(|n| *n > 3), "{weight}: {seen:?}");
        let mean = across / f64::from(seen.iter().sum::<i32>());
        assert!(mean < 0.2, "{weight}: {mean}");
    }
    // An oil pass goes round the ring; a straight one could not be both wide and tall.
    let oil = band(&ring(), 0.1, "oil_paint");
    assert!(
        oil.split("<path ")
            .map(|s| s.split('>').next().unwrap())
            .filter(|tag| tag.contains("oil-paint-body-v1"))
            .any(|tag| {
                let d = tag.split_once("d=\"").unwrap().1.split('"').next().unwrap();
                let n: Vec<f64> = d
                    .split_whitespace()
                    .filter_map(|s| s.parse().ok())
                    .collect();
                [0, 1].iter().all(|&axis| {
                    let v = n.chunks(2).filter_map(|p| p.get(axis));
                    v.clone().fold(f64::MIN, |a, &b| a.max(b)) - v.fold(f64::MAX, |a, &b| a.min(b))
                        > 300.
                })
            })
    );
    // A straight band keeps the tiled streaks.
    let straight = band(&[[0.15, 0.5], [0.5, 0.52], [0.85, 0.5]], 0.1, "gouache");
    assert!(streaks(&straight).is_empty());
    assert!(straight.contains("-dark-bands)\""));
}

#[test]
fn rows_of_a_closed_road_do_not_start_at_one_place() {
    // The road starts at three o'clock. Rows that all started there would end
    // there too, and none would pass it.
    let past = streaks(&band(&ring(), 0.1, "gouache"))
        .iter()
        .filter(|run| {
            run.windows(2)
                .any(|p| p[0][0] > 500. && (p[0][1] - 500.) * (p[1][1] - 500.) < 0.)
        })
        .count();
    assert!(past >= 3, "{past}");
}

/// The speckle's strength in a wash: the slope and offset of its alpha.
fn granule(svg: &str) -> String {
    let filter = svg.split("result=\"granule\"").nth(1).unwrap();
    let values = filter.split_once("values=\"").unwrap().1;
    values.split('"').next().unwrap().to_owned()
}

#[test]
fn a_narrow_band_of_water_gives_up_the_speckle() {
    let wash = |width| band(&[[0.15, 0.5], [0.85, 0.5]], width, "watercolor");
    assert_eq!(
        granule(&wash(0.05)),
        "0 0 0 0 0  0 0 0 0 0  0 0 0 0 0  -0.85 0 0 0 1.32"
    );
    let slope: f64 = granule(&wash(0.02))
        .split_whitespace()
        .nth(15)
        .unwrap()
        .parse()
        .unwrap();
    assert!(slope > -0.2, "{slope}");
}

/// The brushing's angle on the page, turned with its mark.
fn brushing(primitive: &str, side: f64, turn: f64) -> f64 {
    let svg = draw(
        json!({"primitive":primitive,"position":[(1.-side)/2.,(1.-side)/2.],
        "size":[side,side],"rotation":turn,"filled":true,"weight":"gouache","color":"blue"}),
    );
    let rotate = svg.split("patternTransform=\"").nth(1).unwrap();
    let rotate = rotate.split_once("rotate(").unwrap().1;
    let angle: f64 = rotate.split(')').next().unwrap().parse().unwrap();
    (angle + turn + 90.).rem_euclid(180.) - 90.
}

#[test]
fn turned_faces_are_brushed_along_a_seen_side() {
    // The hand strays up to six degrees either way.
    let near = |angle: f64, expected: f64| assert!((angle - expected).abs() <= 6.01, "{angle}");
    near(brushing("square", 0.65, 0.), 0.);
    near(brushing("square", 0.65, 11.), 11.);
    near(brushing("square", 0.65, 25.), 25.);
    // Two sides as near the horizontal, or no side seen: level, as before.
    near(brushing("triangle", 0.9, 90.), 0.);
    near(brushing("square", 0.65, 45.), 0.);
    near(brushing("square", 1.4, 20.), 0.);
}

fn fade_mask(svg: &str) -> &str {
    let mask = svg.split("<mask id=\"fade-").nth(1).unwrap();
    mask.split("</mask>").next().unwrap()
}

/// The grey of a nested map at a point: the last contour that covers it wins.
fn grey(mask: &str, [x, y]: [f64; 2]) -> u8 {
    let mut value = 0;
    for tag in mask.split("<path ").skip(1) {
        let attribute = |name: &str| tag.split_once(name).unwrap().1.split('"').next().unwrap();
        let n: Vec<f64> = attribute("d=\"")
            .split([' ', 'M', 'L', 'Z', ','])
            .filter_map(|s| s.parse().ok())
            .collect();
        let points: Vec<&[f64]> = n.chunks(2).collect();
        let mut inside = false;
        for (k, a) in points.iter().enumerate() {
            let b = points[(k + 1) % points.len()];
            if (a[1] > y) != (b[1] > y) && x < a[0] + (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) {
                inside = !inside;
            }
        }
        if inside {
            value = u8::from_str_radix(&attribute("fill=\"#")[..2], 16).unwrap();
        }
    }
    value
}

#[test]
fn a_fade_to_the_outside_reaches_nothing_along_every_side() {
    let faded = |primitive| {
        draw(
            json!({"primitive":primitive,"position":[0.2,0.2],"center":[0.5,0.5],"radius":0.3,
            "size":[0.6,0.6],"filled":true,"weight":"pen","color":"blue","fade_within":"outward"}),
        )
    };
    let svg = faded("triangle");
    let mask = fade_mask(&svg);
    let centre = [500., 600.];
    assert!(grey(mask, centre) > 250);
    for side in [[650., 500.], [500., 800.], [350., 500.]] {
        let near = [0, 1].map(|k| centre[k] + (side[k] - centre[k]) * 0.95);
        assert!(grey(mask, near) < 16, "{side:?}: {}", grey(mask, near));
    }
    // Oil pastel lays its own marks by the fade and takes no contour.
    let pastel = draw(
        json!({"primitive":"triangle","position":[0.2,0.2],"size":[0.6,0.6],"filled":true,
        "weight":"oil_pastel","color":"blue","fade_within":"outward"}),
    );
    assert!(pastel.contains("<radialGradient") && !pastel.contains("-soft\""));
    // A round face keeps its own gradient.
    let round = faded("circle");
    assert!(fade_mask(&round).contains("<radialGradient") && !fade_mask(&round).contains("<path"));
}

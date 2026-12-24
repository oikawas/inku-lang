//! Compare resolved palettes without drawing the candidate works.
use super::{Refusal, refuse};
use inku_render::palette::work_palette_context;
use inku_score::{Color, ResolvedPaletteContext, oklab_from_srgb};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
struct Palette {
    catalog_id: String,
    color_map: BTreeMap<String, String>,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
enum Group {
    CatalogChange,
    ColorArrangementChange,
}

#[derive(Deserialize)]
struct Candidate {
    id: String,
    group: Group,
    #[serde(flatten)]
    palette: Palette,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Request {
    score: Value,
    svg: String,
    color_map: BTreeMap<String, String>,
    catalog_id: String,
    render_seed: Option<String>,
    options: Vec<Candidate>,
    taken: Vec<Value>,
    count: usize,
}

type Lab = [f64; 3];

fn lab(rgb: [u8; 3]) -> Lab {
    oklab_from_srgb(rgb.map(|v| f64::from(v) / 255.0))
}

struct Look {
    ground: Lab,
    marks: Vec<Lab>,
}

impl Look {
    fn distance(&self, other: &Self) -> f64 {
        fn apart(a: &Lab, b: &Lab) -> f64 {
            (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
        }
        let ground = apart(&self.ground, &other.ground);
        if self.marks.is_empty() || self.marks.len() != other.marks.len() {
            return ground;
        }
        let sum = self
            .marks
            .iter()
            .zip(&other.marks)
            .map(|(a, b)| apart(a, b))
            .sum::<f64>();
        (ground + sum / self.marks.len() as f64) / 2.0
    }
}

// Swift consumes a delimiter after exactly six hex digits. A new '#' resets the scan.
fn svg_colors(svg: &str) -> BTreeSet<[u8; 3]> {
    svg.split('#')
        .skip(1)
        .filter_map(|part| {
            let bytes = part.as_bytes();
            if bytes.len() < 7
                || bytes[6].is_ascii_hexdigit()
                || !bytes[..6].iter().all(u8::is_ascii_hexdigit)
            {
                return None;
            }
            let [_, r, g, b] = u32::from_str_radix(&part[..6], 16).ok()?.to_be_bytes();
            Some([r, g, b])
        })
        .collect()
}

// Palette observations have the same fixed order for every catalog.
fn mark_indices(
    parent: &ResolvedPaletteContext,
    svg: &str,
    score: &Value,
    background: Color,
) -> Vec<usize> {
    let Some(colors) = parent.observations() else {
        return vec![];
    };
    let drawn = svg_colors(svg);
    let score = score.to_string();
    let mut marks = Vec::new();
    for rgb in drawn {
        let matching = colors
            .iter()
            .enumerate()
            .filter(|(_, c)| c.concrete_rgb() == rgb);
        let first = matching.clone().next();
        let mut named = matching
            .filter(|(_, c)| score.contains(&format!("\"{}\"", c.abstract_color().as_str())))
            .peekable();
        if named.peek().is_some() {
            marks.extend(named.map(|(i, _)| i));
        } else if let Some((i, _)) = first {
            marks.push(i);
        }
    }
    marks.retain(|&i| colors[i].abstract_color() != background);
    marks.sort_by_key(|&i| colors[i].abstract_color().as_str());
    marks
}

fn choose(options: &[(Group, Look)], taken: &[Look], count: usize) -> Vec<usize> {
    let mut missing: BTreeSet<_> = options.iter().map(|(group, _)| *group).collect();
    let mut nearest: Vec<_> = options
        .iter()
        .map(|(_, look)| {
            taken
                .iter()
                .map(|other| look.distance(other))
                .fold(f64::INFINITY, f64::min)
        })
        .collect();
    let mut chosen = Vec::new();
    while chosen.len() < count.min(options.len()) {
        let mut best = None;
        let mut distance = f64::NEG_INFINITY;
        for (i, (group, _)) in options.iter().enumerate() {
            if missing.len() >= count - chosen.len() && !missing.contains(group) {
                continue;
            }
            if nearest[i] > distance {
                best = Some(i);
                distance = nearest[i];
            }
        }
        let Some(next) = best else { break };
        chosen.push(next);
        missing.remove(&options[next].0);
        nearest[next] = f64::NEG_INFINITY;
        for (i, (_, look)) in options.iter().enumerate() {
            nearest[i] = nearest[i].min(look.distance(&options[next].1));
        }
    }
    chosen
}

pub(super) fn answer(input: Request) -> Result<Value, Refusal> {
    let invalid = || refuse("invalid_palette_input", "cannot resolve palette");
    let seed = input
        .render_seed
        .map(|s| s.parse::<i128>())
        .transpose()
        .map_err(|_| invalid())?;
    let background = serde_json::from_value(
        input.score["background"]
            .as_str()
            .map_or(json!("white"), Value::from),
    )
    .map_err(|_| invalid())?;
    let parent = work_palette_context(&input.color_map, seed, Some(&input.catalog_id), background)
        .map_err(|_| invalid())?;
    let marks = mark_indices(&parent, &input.svg, &input.score, background);
    let resolve = |palette: &Palette| -> Result<Look, Refusal> {
        let context = work_palette_context(
            &palette.color_map,
            seed,
            Some(&palette.catalog_id),
            background,
        )
        .map_err(|_| invalid())?;
        let colors = context.observations().ok_or_else(invalid)?;
        Ok(Look {
            ground: lab(context.background().concrete_rgb()),
            marks: marks
                .iter()
                .map(|&i| lab(colors[i].concrete_rgb()))
                .collect(),
        })
    };
    let taken: Vec<_> = input
        .taken
        .into_iter()
        .filter_map(|item| resolve(&serde_json::from_value(item).ok()?).ok())
        .collect();
    let options = input
        .options
        .iter()
        .map(|item| Ok((item.group, resolve(&item.palette)?)))
        .collect::<Result<Vec<_>, Refusal>>()?;
    let ids: Vec<_> = choose(&options, &taken, input.count)
        .into_iter()
        .map(|i| &input.options[i].id)
        .collect();
    Ok(json!({"ids":ids}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phone_series_look_distances() {
        fn look(pair: &Value) -> Look {
            Look {
                ground: [pair[0].as_f64().unwrap(), 0., 0.],
                marks: vec![[pair[1].as_f64().unwrap(), 0., 0.]],
            }
        }
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../../../fixtures/phone-series-choices.json"
        ))
        .unwrap();
        for case in fixture["look_choice"].as_array().unwrap() {
            let options: Vec<_> = case["options"]
                .as_array()
                .unwrap()
                .iter()
                .enumerate()
                .map(|(i, pair)| {
                    let group = if case["groups"][i] == 0 {
                        Group::CatalogChange
                    } else {
                        Group::ColorArrangementChange
                    };
                    (group, look(pair))
                })
                .collect();
            let taken: Vec<_> = case["taken"].as_array().unwrap().iter().map(look).collect();
            let count = case["count"].as_u64().unwrap() as usize;
            assert_eq!(json!(choose(&options, &taken, count)), case["expected"]);
        }
    }
}

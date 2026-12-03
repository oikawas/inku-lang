//! The shareable card's SVG layout, matching the Server's card compositor.
use regex::Regex;
use serde_json::{Map, Value, json};
use std::sync::LazyLock;

const WIDTH: i64 = 1080;
const MARGIN: i64 = 12;
const HEADNOTE_SIZE: f64 = 64.0 / 3.0;
const LINE_HEIGHT: f64 = 36.0;
const FOOTER_SIZE: f64 = 44.0 / 3.0;
const GAP: f64 = 24.0;
const FOOTER_ROW: f64 = 28.0;

static ROOT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^\s*(?:<\?xml[^>]*\?>\s*)?<svg\b([^>]*)>").unwrap());
static VIEWBOX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)\bviewBox\s*=\s*"([^"]*)""#).unwrap());
static SVG_WIDTH: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)\bwidth\s*=\s*"([\d.]+)"#).unwrap());
static SVG_HEIGHT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)\bheight\s*=\s*"([\d.]+)"#).unwrap());

fn work_viewbox(svg: &str) -> Result<(String, f64), String> {
    let attrs = ROOT
        .captures(svg)
        .and_then(|m| m.get(1))
        .map_or("", |m| m.as_str());
    if let Some(box_value) = VIEWBOX.captures(attrs).and_then(|m| m.get(1)) {
        let value = box_value.as_str();
        let parts: Vec<_> = value
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|s| !s.is_empty())
            .collect();
        if parts.len() == 4 {
            let parsed: Result<Vec<f64>, _> = parts.iter().map(|p| p.parse()).collect();
            if let Ok(numbers) = parsed {
                let (w, h) = (numbers[2], numbers[3]);
                if w > 0.0 && h > 0.0 {
                    return Ok((value.into(), w / h));
                }
            }
        }
    }
    let width = SVG_WIDTH.captures(attrs).and_then(|m| m.get(1));
    let height = SVG_HEIGHT.captures(attrs).and_then(|m| m.get(1));
    if let (Some(width), Some(height)) = (width, height) {
        let w: f64 = width.as_str().parse().map_err(|_| "invalid work width")?;
        let h: f64 = height.as_str().parse().map_err(|_| "invalid work height")?;
        if w > 0.0 && h > 0.0 {
            return Ok((format!("0 0 {} {}", width.as_str(), height.as_str()), w / h));
        }
    }
    Ok(("0 0 1000 1000".into(), 1.0))
}

fn work_body(svg: &str) -> &str {
    let Some(root) = ROOT.find(svg) else {
        return svg;
    };
    let body = &svg[root.end()..];
    body.rfind("</svg>").map_or(body, |end| &body[..end])
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn compose(svg: &str, headnote: &str, seal: bool) -> Result<(String, i64, i64), String> {
    let content_width = (WIDTH - MARGIN * 2) as f64;
    let (lines, _) =
        inku_pipeline::card_headnote::headnote_lines(headnote, content_width / HEADNOTE_SIZE, 6);
    let (viewbox, aspect) = work_viewbox(svg)?;
    let fitted_height = content_width / aspect.max(1.0 / 3.0);
    let headnote_top = MARGIN as f64 + fitted_height + GAP;
    let footer_bottom =
        headnote_top + lines.len() as f64 * LINE_HEIGHT + if seal { FOOTER_ROW } else { 0.0 };
    let footer_baseline = (footer_bottom - 8.0).round_ties_even() as i64;
    let height = if seal || !lines.is_empty() {
        (footer_bottom + MARGIN as f64).round_ties_even()
    } else {
        (MARGIN as f64 + fitted_height + MARGIN as f64).round_ties_even()
    } as i64;
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" width=\"{WIDTH}\" height=\"{height}\" viewBox=\"0 0 {WIDTH} {height}\"><rect id=\"inku_card_ground\" x=\"0\" y=\"0\" width=\"{WIDTH}\" height=\"{height}\" fill=\"#fbfaf7\"/><svg id=\"inku_card_work\" x=\"{:.2}\" y=\"{:.2}\" width=\"{content_width:.2}\" height=\"{fitted_height:.2}\" viewBox=\"{viewbox}\" preserveAspectRatio=\"xMidYMid meet\">{}</svg>",
        MARGIN as f64,
        MARGIN as f64,
        work_body(svg)
    );
    if !lines.is_empty() {
        out.push_str("<g id=\"inku_card_headnote\">");
        for (index, line) in lines.iter().enumerate() {
            let baseline = headnote_top + LINE_HEIGHT * (index + 1) as f64 - 8.0;
            out.push_str(&format!("<text x=\"{MARGIN}\" y=\"{baseline:.2}\" font-family=\"Noto Serif JP\" font-size=\"{HEADNOTE_SIZE:.2}\" fill=\"#1b1a17\">{}</text>", escape(line)));
        }
        out.push_str("</g>");
    }
    if seal {
        out.push_str(&format!("<text id=\"inku_card_seal\" x=\"{}\" y=\"{footer_baseline}\" font-family=\"Noto Serif JP\" font-size=\"{FOOTER_SIZE:.2}\" fill=\"#6b6558\" text-anchor=\"end\" letter-spacing=\"2.67\">inku</text>", WIDTH - MARGIN));
    }
    out.push_str("</svg>");
    Ok((out, WIDTH, height))
}

pub(crate) fn answer(request: &Map<String, Value>) -> Result<Value, String> {
    let svg = request
        .get("work_svg")
        .and_then(Value::as_str)
        .ok_or("work_svg")?;
    let headnote = request
        .get("headnote")
        .and_then(Value::as_str)
        .ok_or("headnote")?;
    let seal = request.get("seal").and_then(Value::as_bool).ok_or("seal")?;
    let (svg, width, height) = compose(svg, headnote, seal)?;
    Ok(json!({"outcome":"ok","svg":svg,"width":width,"height":height}))
}

//! The shareable card's SVG layout (Modern Exhibition Plate with the 5x5 inku
//! mosaic logo seal), shared by Server, Web, CLI, Android, and Apple.
use regex::Regex;
use serde_json::{Map, Value, json};
use std::sync::LazyLock;

const WIDTH: i64 = 1080;
const MARGIN_X: i64 = 32;
const MARGIN_TOP: i64 = 32;
const WORK_TO_PLATE: f64 = 28.0;
const PLATE_PAD_TOP: f64 = 28.0;
const PLATE_PAD_BOTTOM: f64 = 28.0;
const TITLE_SIZE: f64 = 23.0;
const TITLE_LETTER_SPACING: f64 = 0.4;
const TITLE_LINE_HEIGHT: f64 = 32.0;
const TITLE_MAX_LINES: usize = 2;
const TITLE_TO_BODY_GAP: f64 = 8.0;
const HEADNOTE_SIZE: f64 = 19.5;
const HEADNOTE_LETTER_SPACING: f64 = 0.2;
const HEADNOTE_LINE_HEIGHT: f64 = 32.0;
const TEXT_TO_FOOTER_GAP: f64 = 22.0;
const META_SIZE: f64 = 12.5;
const META_LETTER_SPACING: f64 = 0.7;
const FOOTER_ROW: f64 = 24.0;
const SEAL_SIZE: f64 = 13.5;
const LOGO_SIZE: f64 = 18.0;
const META_TO_SEAL_GAP: f64 = 16.0;
const MIN_ASPECT: f64 = 1.0 / 3.0;
const MAX_ASPECT: f64 = 4.0;

/// Official 5x5 inku mosaic logo tiles: `(row, col, hex_fill)`.
const INKU_LOGO_TILES: [(usize, usize, &str); 15] = [
    (0, 2, "#888888"),
    (1, 1, "#888888"),
    (1, 2, "#555555"),
    (1, 3, "#888888"),
    (2, 0, "#111111"),
    (2, 1, "#111111"),
    (2, 2, "#888888"),
    (2, 3, "#2c3e91"),
    (2, 4, "#2c3e91"),
    (3, 1, "#111111"),
    (3, 2, "#a2342a"),
    (3, 3, "#2f6b3a"),
    (3, 4, "#2c3e91"),
    (4, 2, "#111111"),
    (4, 3, "#2c3e91"),
];

static ROOT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)<svg\b([^>]*)>").unwrap());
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
                if numbers.iter().all(|n| n.is_finite()) && w > 0.0 && h > 0.0 {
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
        if w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0 {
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

fn is_valid_xml_char(ch: char) -> bool {
    matches!(
        ch as u32,
        0x09 | 0x0A | 0x0D | 0x20..=0xD7FF | 0xE000..=0xFFFD | 0x10000..=0x10FFFF
    )
}

fn sanitize_xml_text(text: &str) -> String {
    text.chars().filter(|&ch| is_valid_xml_char(ch)).collect()
}

fn escape(text: &str) -> String {
    sanitize_xml_text(text)
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn push_inku_logo(out: &mut String, x: f64, y: f64, size: f64) {
    let cell = size / (5.0 + 4.0 * 0.22);
    let step = cell * 1.22;
    for (row, col, fill) in INKU_LOGO_TILES {
        let rx = x + col as f64 * step;
        let ry = y + row as f64 * step;
        out.push_str(&format!(
            "<rect x=\"{rx:.2}\" y=\"{ry:.2}\" width=\"{cell:.2}\" height=\"{cell:.2}\" fill=\"{fill}\"/>"
        ));
    }
}

fn optional_str<'a>(request: &'a Map<String, Value>, key: &'static str) -> Result<&'a str, String> {
    match request.get(key) {
        None | Some(Value::Null) => Ok(""),
        Some(Value::String(value)) => Ok(value.as_str()),
        _ => Err(key.into()),
    }
}

fn compose(
    svg: &str,
    headnote: &str,
    seal: bool,
    title: &str,
    date: &str,
    model: &str,
) -> Result<(String, i64, i64), String> {
    let content_width = (WIDTH - MARGIN_X * 2) as f64;
    let title_clean = sanitize_xml_text(title);
    let title_clean = title_clean.trim();
    let title_lines = if title_clean.is_empty() {
        Vec::new()
    } else {
        inku_pipeline::card_headnote::headnote_lines(
            title_clean,
            content_width / (TITLE_SIZE + TITLE_LETTER_SPACING),
            TITLE_MAX_LINES,
        )
        .0
    };
    let headnote_clean = sanitize_xml_text(headnote);
    let body_max_lines = if title_lines.is_empty() { 6 } else { 5 };
    let (body_lines, _) = inku_pipeline::card_headnote::headnote_lines(
        &headnote_clean,
        content_width / (HEADNOTE_SIZE + HEADNOTE_LETTER_SPACING),
        body_max_lines,
    );

    let date_clean = sanitize_xml_text(date);
    let model_clean = sanitize_xml_text(model);
    let meta_parts: Vec<&str> = [date_clean.trim(), model_clean.trim()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect();
    let meta_raw = meta_parts.join("  ·  ");
    let sx = (WIDTH - MARGIN_X) as f64;
    let logo_x = sx - 52.0 - LOGO_SIZE;
    let meta_avail_width = if seal {
        (logo_x - META_TO_SEAL_GAP - MARGIN_X as f64).max(META_SIZE)
    } else {
        content_width
    };
    let meta_text = if meta_raw.is_empty() {
        String::new()
    } else {
        inku_pipeline::card_headnote::headnote_lines(
            &meta_raw,
            meta_avail_width / (META_SIZE + META_LETTER_SPACING),
            1,
        )
        .0
        .into_iter()
        .next()
        .unwrap_or_default()
    };

    let (viewbox, aspect) = work_viewbox(svg)?;
    let fitted_height = content_width / aspect.clamp(MIN_ASPECT, MAX_ASPECT);

    let has_text = !title_lines.is_empty() || !body_lines.is_empty();
    let has_footer = seal || !meta_text.is_empty();
    let plate_top = MARGIN_TOP as f64 + fitted_height + WORK_TO_PLATE;

    let mut elements = String::new();
    let height = if has_text || has_footer {
        let mut y = plate_top + PLATE_PAD_TOP;
        if !title_lines.is_empty() {
            elements.push_str("<g id=\"inku_card_title\">");
            for (index, line) in title_lines.iter().enumerate() {
                let baseline = y + TITLE_LINE_HEIGHT * (index + 1) as f64 - 7.0;
                elements.push_str(&format!(
                    "<text x=\"{MARGIN_X}\" y=\"{baseline:.2}\" font-family=\"Noto Serif JP\" font-weight=\"600\" font-size=\"{TITLE_SIZE:.2}\" letter-spacing=\"0.4\" fill=\"#181715\">{}</text>",
                    escape(line)
                ));
            }
            elements.push_str("</g>");
            y += title_lines.len() as f64 * TITLE_LINE_HEIGHT;
            if !body_lines.is_empty() {
                y += TITLE_TO_BODY_GAP;
            }
        }
        if !body_lines.is_empty() {
            elements.push_str("<g id=\"inku_card_headnote\">");
            for (index, line) in body_lines.iter().enumerate() {
                let baseline = y + HEADNOTE_LINE_HEIGHT * (index + 1) as f64 - 7.0;
                elements.push_str(&format!(
                    "<text x=\"{MARGIN_X}\" y=\"{baseline:.2}\" font-family=\"Noto Serif JP\" font-weight=\"400\" font-size=\"{HEADNOTE_SIZE:.2}\" letter-spacing=\"0.2\" fill=\"#34312b\">{}</text>",
                    escape(line)
                ));
            }
            elements.push_str("</g>");
            y += body_lines.len() as f64 * HEADNOTE_LINE_HEIGHT;
        }
        if has_footer {
            if has_text {
                y += TEXT_TO_FOOTER_GAP;
            }
            let footer_baseline = y + 16.0;
            if !meta_text.is_empty() {
                elements.push_str(&format!(
                    "<text id=\"inku_card_meta\" x=\"{MARGIN_X}\" y=\"{footer_baseline:.2}\" font-family=\"Noto Serif JP\" font-weight=\"400\" font-size=\"{META_SIZE:.2}\" letter-spacing=\"0.7\" fill=\"#7c7568\">{}</text>",
                    escape(&meta_text)
                ));
            }
            if seal {
                let logo_y = footer_baseline - 13.5;
                elements.push_str("<g id=\"inku_card_seal\">");
                push_inku_logo(&mut elements, logo_x, logo_y, LOGO_SIZE);
                elements.push_str(&format!(
                    "<text x=\"{sx:.2}\" y=\"{footer_baseline:.2}\" font-family=\"Noto Serif JP\" font-weight=\"500\" font-size=\"{SEAL_SIZE:.2}\" letter-spacing=\"3.2\" fill=\"#3f3b34\" text-anchor=\"end\">inku</text></g>"
                ));
            }
            y += FOOTER_ROW;
        }
        (y + PLATE_PAD_BOTTOM).round_ties_even() as i64
    } else {
        (MARGIN_TOP as f64 + fitted_height + MARGIN_TOP as f64).round_ties_even() as i64
    };

    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" width=\"{WIDTH}\" height=\"{height}\" viewBox=\"0 0 {WIDTH} {height}\"><rect id=\"inku_card_ground\" x=\"0\" y=\"0\" width=\"{WIDTH}\" height=\"{height}\" fill=\"#fcfbf8\"/>"
    );
    if has_text || has_footer {
        let plate_height = height as f64 - plate_top;
        out.push_str(&format!(
            "<rect id=\"inku_card_plate\" x=\"0\" y=\"{plate_top:.2}\" width=\"{WIDTH}\" height=\"{plate_height:.2}\" fill=\"#f4f0e8\"/><line x1=\"0\" y1=\"{plate_top:.2}\" x2=\"{WIDTH}\" y2=\"{plate_top:.2}\" stroke=\"#e6e0d5\" stroke-width=\"1\"/>"
        ));
    }
    out.push_str(&format!(
        "<svg id=\"inku_card_work\" x=\"{:.2}\" y=\"{:.2}\" width=\"{content_width:.2}\" height=\"{fitted_height:.2}\" viewBox=\"{viewbox}\" preserveAspectRatio=\"xMidYMid meet\">{}</svg>",
        MARGIN_X as f64,
        MARGIN_TOP as f64,
        work_body(svg)
    ));
    out.push_str(&elements);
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
    let title = optional_str(request, "title")?;
    let date = optional_str(request, "date")?;
    let model = optional_str(request, "model")?;
    let (svg, width, height) = compose(svg, headnote, seal, title, date, model)?;
    Ok(json!({"outcome":"ok","svg":svg,"width":width,"height":height}))
}

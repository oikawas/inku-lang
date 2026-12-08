//! Electronic watermark (invisible metadata + optional visible mark) shared across all hosts.
//!
//! Watermarks are applied strictly as a post-processing step at export/share time so that the
//! core render engine output (`inku-render`), canonical Score digest, and `render_hash` (`rh3`)
//! remain byte-for-byte unchanged.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use base64::{Engine, engine::general_purpose::STANDARD};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

const PNG_SIGNATURE: [u8; 8] = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
pub const WATERMARK_VERSION: u32 = 1;
pub const WATERMARK_GENERATOR: &str = "inku";
pub const PNG_ITXT_KEYWORD: &str = "inku:watermark";
pub const SVG_METADATA_ID: &str = "inku_watermark";
pub const SVG_VISIBLE_GROUP_ID: &str = "inku_watermark_visible";
pub const MAX_AUTHOR_CHARS: usize = 120;

static SVG_ROOT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)<svg\b([^>]*)>").unwrap());
static SVG_VIEWBOX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)(?:^|\s)viewBox\s*=\s*"([^"]*)""#).unwrap());
static SVG_WIDTH: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)(?:^|\s)width\s*=\s*"([\d.]+)"#).unwrap());
static SVG_HEIGHT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)(?:^|\s)height\s*=\s*"([\d.]+)"#).unwrap());
static SVG_WATERMARK_METADATA: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?s)<metadata\s+id="inku_watermark"\s*>(.*?)</metadata>"#).unwrap()
});
static SVG_WATERMARK_VISIBLE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?s)<g\s+id="inku_watermark_visible"[^>]*>.*?</g>"#).unwrap());

/// User-configurable watermark settings.
///
/// Any field that could identify a specific application instance, host, or database record
/// defaults to `false` (or empty) and must be explicitly enabled by the user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WatermarkSettings {
    pub enabled: bool,
    pub include_render_hash: bool,
    pub include_work_id: bool,
    pub include_created_at: bool,
    pub include_export_kind: bool,
    pub author: String,
    pub visible: bool,
}

impl Default for WatermarkSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            include_render_hash: true,
            include_work_id: false,
            include_created_at: false,
            include_export_kind: false,
            author: String::new(),
            visible: false,
        }
    }
}

/// Optional artwork/export context supplied by the host at export time.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct WatermarkContext {
    pub render_hash: Option<String>,
    pub work_id: Option<String>,
    pub created_at: Option<String>,
    pub created_at_ms: Option<i64>,
    pub export_kind: Option<String>,
}

/// Result of reading a watermark from an SVG or PNG artifact.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatermarkReadResult {
    pub found: bool,
    pub format: Option<String>,
    pub valid: bool,
    pub payload: Option<Value>,
    pub visible: bool,
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xffff_ffff_u32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                0xedb8_8320 ^ (crc >> 1)
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn png_chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(12 + data.len());
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    out.extend_from_slice(&crc32(&out[4..]).to_be_bytes());
    out
}

fn format_utc_iso8601(epoch_ms: i64) -> String {
    let seconds = epoch_ms.div_euclid(1000);
    let days = seconds.div_euclid(86_400);
    let of_day = seconds.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    let hour = of_day / 3600;
    let minute = of_day % 3600 / 60;
    let second = of_day % 60;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

fn is_valid_xml_char(ch: char) -> bool {
    matches!(
        ch,
        '\u{0009}' | '\u{000A}' | '\u{000D}' | '\u{0020}'..='\u{D7FF}' | '\u{E000}'..='\u{FFFD}' | '\u{10000}'..='\u{10FFFF}'
    )
}

fn sanitize_author(value: &str) -> Option<String> {
    let cleaned: String = value
        .chars()
        .filter(|&c| is_valid_xml_char(c))
        .collect::<String>()
        .trim()
        .chars()
        .take(MAX_AUTHOR_CHARS)
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

fn non_empty_trimmed(value: Option<&str>) -> Option<String> {
    let raw = value?;
    let cleaned: String = raw.chars().filter(|&c| is_valid_xml_char(c)).collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

fn compute_payload_digest(fields: &BTreeMap<String, Value>) -> String {
    let canonical = serde_json::to_string(fields).unwrap_or_default();
    let digest = Sha256::digest(canonical.as_bytes());
    let mut hex = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{byte:02x}");
    }
    hex
}

/// Build the canonical watermark JSON payload and its serialized form.
#[must_use]
pub fn build_payload(settings: &WatermarkSettings, context: &WatermarkContext) -> (Value, String) {
    let mut fields: BTreeMap<String, Value> = BTreeMap::new();
    fields.insert("v".into(), json!(WATERMARK_VERSION));
    fields.insert("generator".into(), json!(WATERMARK_GENERATOR));

    if settings.include_render_hash
        && let Some(hash) = non_empty_trimmed(context.render_hash.as_deref())
    {
        fields.insert("render_hash".into(), json!(hash));
    }
    if settings.include_work_id
        && let Some(work_id) = non_empty_trimmed(context.work_id.as_deref())
    {
        fields.insert("work_id".into(), json!(work_id));
    }
    if settings.include_created_at {
        let created = non_empty_trimmed(context.created_at.as_deref())
            .or_else(|| context.created_at_ms.map(format_utc_iso8601));
        if let Some(ts) = created {
            fields.insert("created_at".into(), json!(ts));
        }
    }
    if settings.include_export_kind
        && let Some(kind) = non_empty_trimmed(context.export_kind.as_deref())
    {
        fields.insert("export_kind".into(), json!(kind));
    }
    if let Some(author) = sanitize_author(&settings.author) {
        fields.insert("author".into(), json!(author));
    }

    let digest = compute_payload_digest(&fields);
    fields.insert("digest".into(), json!(digest));

    let serialized = serde_json::to_string(&fields).unwrap_or_default();
    let value = Value::Object(fields.into_iter().collect());
    (value, serialized)
}

/// Verify the integrity digest of a parsed watermark JSON payload.
#[must_use]
pub fn verify_payload(value: &Value) -> bool {
    let Some(obj) = value.as_object() else {
        return false;
    };
    let Some(stored_digest) = obj.get("digest").and_then(Value::as_str) else {
        return false;
    };
    if obj.get("v").and_then(Value::as_u64) != Some(u64::from(WATERMARK_VERSION)) {
        return false;
    }
    if obj.get("generator").and_then(Value::as_str) != Some(WATERMARK_GENERATOR) {
        return false;
    }
    let mut fields: BTreeMap<String, Value> = BTreeMap::new();
    for (key, val) in obj {
        if key != "digest" {
            fields.insert(key.clone(), val.clone());
        }
    }
    compute_payload_digest(&fields) == stored_digest
}

fn escape_xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn unescape_xml(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

fn svg_viewbox_rect(svg: &str) -> (f64, f64, f64, f64) {
    let attrs = SVG_ROOT
        .captures(svg)
        .and_then(|m| m.get(1))
        .map_or("", |m| m.as_str());
    if let Some(box_value) = SVG_VIEWBOX.captures(attrs).and_then(|m| m.get(1)) {
        let parts: Vec<f64> = box_value
            .as_str()
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|s| !s.is_empty())
            .filter_map(|p| p.parse::<f64>().ok())
            .collect();
        if parts.len() == 4
            && parts.iter().all(|v| v.is_finite())
            && parts[2] > 0.0
            && parts[3] > 0.0
        {
            return (parts[0], parts[1], parts[2], parts[3]);
        }
    }
    let width = SVG_WIDTH
        .captures(attrs)
        .and_then(|m| m.get(1))
        .and_then(|m| m.as_str().parse::<f64>().ok());
    let height = SVG_HEIGHT
        .captures(attrs)
        .and_then(|m| m.get(1))
        .and_then(|m| m.as_str().parse::<f64>().ok());
    if let (Some(w), Some(h)) = (width, height)
        && w.is_finite()
        && h.is_finite()
        && w > 0.0
        && h > 0.0
    {
        return (0.0, 0.0, w, h);
    }
    (0.0, 0.0, 1000.0, 1000.0)
}

fn visible_mark_markup(svg: &str, settings: &WatermarkSettings) -> String {
    let (min_x, min_y, width, height) = svg_viewbox_rect(svg);
    let min_dim = width.min(height);
    let font_size = (min_dim * 0.022).clamp(10.0, 48.0);
    let pad = (min_dim * 0.018).clamp(8.0, 36.0);
    let x = min_x + width - pad;
    let y = min_y + height - pad;
    let stroke_width = (font_size * 0.14).clamp(1.0, 4.0);
    let label =
        sanitize_author(&settings.author).unwrap_or_else(|| WATERMARK_GENERATOR.to_string());
    format!(
        "<g id=\"{SVG_VISIBLE_GROUP_ID}\" opacity=\"0.55\" pointer-events=\"none\"><text x=\"{x:.2}\" y=\"{y:.2}\" font-family=\"Noto Serif JP, serif\" font-size=\"{font_size:.2}\" text-anchor=\"end\" fill=\"#2f2b25\" stroke=\"#fbfaf7\" stroke-width=\"{stroke_width:.2}\" stroke-opacity=\"0.75\" paint-order=\"stroke\" letter-spacing=\"1.2\">{}</text></g>",
        escape_xml(&label)
    )
}

/// Apply watermark metadata (and optional visible mark) to an SVG document.
///
/// Idempotent: any prior `inku_watermark` metadata or `inku_watermark_visible` group is replaced.
/// Returns `(output_svg, applied, payload)`.
#[must_use]
pub fn apply_svg(
    svg: &str,
    settings: &WatermarkSettings,
    context: &WatermarkContext,
    allow_visible: bool,
) -> (String, bool, Option<Value>) {
    if !settings.enabled {
        return (svg.to_string(), false, None);
    }
    let cleaned = SVG_WATERMARK_METADATA.replace_all(svg, "");
    let cleaned = SVG_WATERMARK_VISIBLE.replace_all(&cleaned, "");
    let Some(close_pos) = cleaned.rfind("</svg>") else {
        return (svg.to_string(), false, None);
    };

    let (payload, serialized) = build_payload(settings, context);
    let mut insert = format!(
        "<metadata id=\"{SVG_METADATA_ID}\">{}</metadata>",
        escape_xml(&serialized)
    );
    if settings.visible && allow_visible {
        insert.push_str(&visible_mark_markup(&cleaned, settings));
    }

    let mut out = String::with_capacity(cleaned.len() + insert.len());
    out.push_str(&cleaned[..close_pos]);
    out.push_str(&insert);
    out.push_str(&cleaned[close_pos..]);
    (out, true, Some(payload))
}

fn build_itxt_chunk(keyword: &str, text: &str) -> Vec<u8> {
    let mut data = Vec::with_capacity(keyword.len() + 5 + text.len());
    data.extend_from_slice(keyword.as_bytes());
    data.push(0); // NUL after keyword
    data.push(0); // compression flag: uncompressed
    data.push(0); // compression method: 0
    data.push(0); // empty language tag + NUL
    data.push(0); // empty translated keyword + NUL
    data.extend_from_slice(text.as_bytes());
    png_chunk(b"iTXt", &data)
}

fn build_software_text_chunk() -> Vec<u8> {
    let data = format!("Software\0{WATERMARK_GENERATOR}");
    png_chunk(b"tEXt", data.as_bytes())
}

/// Build raw PNG watermark chunks (`iTXt` `inku:watermark` + `tEXt` `Software`) ready to be
/// spliced immediately after `IHDR` by hosts that assemble PNGs locally without round-tripping
/// full pixel buffers.
#[must_use]
pub fn build_png_chunks(
    settings: &WatermarkSettings,
    context: &WatermarkContext,
    include_software: bool,
) -> (Vec<u8>, bool, Option<Value>) {
    if !settings.enabled {
        return (Vec::new(), false, None);
    }
    let (payload, serialized) = build_payload(settings, context);
    let itxt = build_itxt_chunk(PNG_ITXT_KEYWORD, &serialized);
    let mut out = itxt;
    if include_software {
        out.extend_from_slice(&build_software_text_chunk());
    }
    (out, true, Some(payload))
}

fn chunk_keyword(data: &[u8]) -> Option<&str> {
    let nul = data.iter().position(|&b| b == 0)?;
    std::str::from_utf8(&data[..nul]).ok()
}

/// Apply watermark PNG chunks (`iTXt` `inku:watermark` + `tEXt` `Software` if absent) after `IHDR`.
///
/// Idempotent: any prior `iTXt` chunk with keyword `inku:watermark` is replaced.
/// Returns `(output_png, applied, payload)`.
#[must_use]
pub fn apply_png(
    png: &[u8],
    settings: &WatermarkSettings,
    context: &WatermarkContext,
) -> (Vec<u8>, bool, Option<Value>) {
    if !settings.enabled {
        return (png.to_vec(), false, None);
    }
    if png.len() < 8 + 25 || png[..8] != PNG_SIGNATURE {
        return (png.to_vec(), false, None);
    }

    let mut chunks: Vec<(&[u8; 4], &[u8], &[u8])> = Vec::new();
    let mut cursor = 8usize;
    let mut has_software = false;
    while cursor + 12 <= png.len() {
        let len = u32::from_be_bytes(match png[cursor..cursor + 4].try_into() {
            Ok(b) => b,
            Err(_) => return (png.to_vec(), false, None),
        }) as usize;
        let Some(end) = cursor.checked_add(12).and_then(|v| v.checked_add(len)) else {
            return (png.to_vec(), false, None);
        };
        if end > png.len() {
            return (png.to_vec(), false, None);
        }
        let kind: &[u8; 4] = match png[cursor + 4..cursor + 8].try_into() {
            Ok(b) => b,
            Err(_) => return (png.to_vec(), false, None),
        };
        let data = &png[cursor + 8..cursor + 8 + len];
        let raw = &png[cursor..end];
        cursor = end;

        if kind == b"iTXt" && chunk_keyword(data) == Some(PNG_ITXT_KEYWORD) {
            continue;
        }
        if kind == b"tEXt" && chunk_keyword(data) == Some("Software") {
            has_software = true;
        }
        chunks.push((kind, data, raw));
        if kind == b"IEND" {
            break;
        }
    }

    if chunks.is_empty()
        || chunks[0].0 != b"IHDR"
        || chunks[0].1.len() != 13
        || chunks.last().is_none_or(|c| c.0 != b"IEND")
    {
        return (png.to_vec(), false, None);
    }

    let (payload, serialized) = build_payload(settings, context);
    let itxt = build_itxt_chunk(PNG_ITXT_KEYWORD, &serialized);
    let software = (!has_software).then(build_software_text_chunk);

    let extra_len = itxt.len() + software.as_ref().map_or(0, Vec::len);
    let mut out = Vec::with_capacity(png.len() + extra_len);
    out.extend_from_slice(&PNG_SIGNATURE);
    out.extend_from_slice(chunks[0].2); // IHDR
    out.extend_from_slice(&itxt);
    if let Some(sw) = software {
        out.extend_from_slice(&sw);
    }
    for &(_, _, raw) in &chunks[1..] {
        out.extend_from_slice(raw);
    }
    (out, true, Some(payload))
}

/// Read and verify a watermark from an SVG string.
#[must_use]
pub fn read_svg(svg: &str) -> WatermarkReadResult {
    let visible = SVG_WATERMARK_VISIBLE.is_match(svg);
    let Some(caps) = SVG_WATERMARK_METADATA.captures(svg) else {
        return WatermarkReadResult {
            found: false,
            format: Some("svg".into()),
            valid: false,
            payload: None,
            visible,
        };
    };
    let raw_text = unescape_xml(caps.get(1).map_or("", |m| m.as_str()).trim());
    match serde_json::from_str::<Value>(&raw_text) {
        Ok(value) => {
            let valid = verify_payload(&value);
            WatermarkReadResult {
                found: true,
                format: Some("svg".into()),
                valid,
                payload: Some(value),
                visible,
            }
        }
        Err(_) => WatermarkReadResult {
            found: true,
            format: Some("svg".into()),
            valid: false,
            payload: None,
            visible,
        },
    }
}

enum ParsedItxt {
    NotWatermark,
    InvalidPayload,
    Text(String),
}

fn parse_itxt_text(data: &[u8]) -> ParsedItxt {
    let Some(kw_end) = data.iter().position(|&b| b == 0) else {
        return ParsedItxt::NotWatermark;
    };
    if &data[..kw_end] != PNG_ITXT_KEYWORD.as_bytes() {
        return ParsedItxt::NotWatermark;
    }
    if kw_end + 3 >= data.len() {
        return ParsedItxt::InvalidPayload;
    }
    let compression_flag = data[kw_end + 1];
    let _compression_method = data[kw_end + 2];
    let rest = &data[kw_end + 3..];
    let Some(lang_end) = rest.iter().position(|&b| b == 0) else {
        return ParsedItxt::InvalidPayload;
    };
    let rest = &rest[lang_end + 1..];
    let Some(trans_end) = rest.iter().position(|&b| b == 0) else {
        return ParsedItxt::InvalidPayload;
    };
    let text_bytes = &rest[trans_end + 1..];

    // Reject compressed iTXt (compression_flag != 0): inku always writes uncompressed
    // UTF-8 metadata, so refusing compressed payloads eliminates decompression bombs.
    if compression_flag != 0 {
        return ParsedItxt::NotWatermark;
    }
    match String::from_utf8(text_bytes.to_vec()) {
        Ok(text) => ParsedItxt::Text(text),
        Err(_) => ParsedItxt::InvalidPayload,
    }
}

/// Read and verify a watermark from PNG bytes.
#[must_use]
pub fn read_png(png: &[u8]) -> WatermarkReadResult {
    if png.len() < 8 + 25 || png[..8] != PNG_SIGNATURE {
        return WatermarkReadResult {
            found: false,
            format: None,
            valid: false,
            payload: None,
            visible: false,
        };
    }

    let mut cursor = 8usize;
    while cursor + 12 <= png.len() {
        let Ok(len_bytes) = png[cursor..cursor + 4].try_into() else {
            break;
        };
        let len = u32::from_be_bytes(len_bytes) as usize;
        let Some(end) = cursor.checked_add(12).and_then(|v| v.checked_add(len)) else {
            break;
        };
        if end > png.len() {
            break;
        }
        let kind = &png[cursor + 4..cursor + 8];
        let data = &png[cursor + 8..cursor + 8 + len];
        cursor = end;

        if kind == b"iTXt" {
            match parse_itxt_text(data) {
                ParsedItxt::NotWatermark => {}
                ParsedItxt::InvalidPayload => {
                    return WatermarkReadResult {
                        found: true,
                        format: Some("png".into()),
                        valid: false,
                        payload: None,
                        visible: false,
                    };
                }
                ParsedItxt::Text(text) => {
                    return match serde_json::from_str::<Value>(&text) {
                        Ok(value) => {
                            let valid = verify_payload(&value);
                            WatermarkReadResult {
                                found: true,
                                format: Some("png".into()),
                                valid,
                                payload: Some(value),
                                visible: false,
                            }
                        }
                        Err(_) => WatermarkReadResult {
                            found: true,
                            format: Some("png".into()),
                            valid: false,
                            payload: None,
                            visible: false,
                        },
                    };
                }
            }
        }
        if kind == b"IEND" {
            break;
        }
    }

    WatermarkReadResult {
        found: false,
        format: Some("png".into()),
        valid: false,
        payload: None,
        visible: false,
    }
}

fn parse_settings(request: &Map<String, Value>) -> Result<WatermarkSettings, &'static str> {
    match request.get("settings") {
        None | Some(Value::Null) => Ok(WatermarkSettings::default()),
        Some(val) => serde_json::from_value(val.clone()).map_err(|_| "settings"),
    }
}

fn parse_context(request: &Map<String, Value>) -> Result<WatermarkContext, &'static str> {
    match request.get("context") {
        None | Some(Value::Null) => Ok(WatermarkContext::default()),
        Some(val) => serde_json::from_value(val.clone()).map_err(|_| "context"),
    }
}

pub(crate) fn answer(action: &str, request: &Map<String, Value>) -> Result<Value, &'static str> {
    match action {
        "watermark_defaults" => Ok(json!({
            "outcome": "ok",
            "settings": WatermarkSettings::default(),
        })),
        "watermark_svg" => {
            let svg = request.get("svg").and_then(Value::as_str).ok_or("svg")?;
            let settings = parse_settings(request)?;
            let context = parse_context(request)?;
            let allow_visible = request
                .get("allow_visible")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let (out, applied, payload) = apply_svg(svg, &settings, &context, allow_visible);
            Ok(json!({
                "outcome": "ok",
                "applied": applied,
                "svg": out,
                "payload": payload,
            }))
        }
        "watermark_png" => {
            let png = STANDARD
                .decode(
                    request
                        .get("png_base64")
                        .and_then(Value::as_str)
                        .ok_or("png_base64")?,
                )
                .map_err(|_| "png_base64")?;
            let settings = parse_settings(request)?;
            let context = parse_context(request)?;
            let (out, applied, payload) = apply_png(&png, &settings, &context);
            Ok(json!({
                "outcome": "ok",
                "applied": applied,
                "png_base64": STANDARD.encode(out),
                "payload": payload,
            }))
        }
        "watermark_png_chunks" => {
            let settings = parse_settings(request)?;
            let context = parse_context(request)?;
            let include_software = request
                .get("include_software")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let (chunks, applied, payload) =
                build_png_chunks(&settings, &context, include_software);
            Ok(json!({
                "outcome": "ok",
                "applied": applied,
                "chunks_base64": STANDARD.encode(chunks),
                "payload": payload,
            }))
        }
        "watermark_read" => {
            let result = if let Some(svg) = request.get("svg").and_then(Value::as_str) {
                read_svg(svg)
            } else if let Some(b64) = request.get("png_base64").and_then(Value::as_str) {
                let png = STANDARD.decode(b64).map_err(|_| "png_base64")?;
                read_png(&png)
            } else {
                return Err("svg or png_base64");
            };
            Ok(json!({
                "outcome": "ok",
                "found": result.found,
                "format": result.format,
                "valid": result.valid,
                "payload": result.payload,
                "visible": result.visible,
            }))
        }
        _ => Err("action"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::png_provenance::stamp_capture_date;

    fn sample_svg() -> String {
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"1000\" height=\"1000\" viewBox=\"0 0 1000 1000\"><rect width=\"1000\" height=\"1000\" fill=\"#fbfaf7\"/></svg>".to_string()
    }

    fn minimal_png() -> Vec<u8> {
        let mut buf = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut buf, 2, 2);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().expect("header");
            writer.write_image_data(&[255u8; 16]).expect("data");
        }
        buf
    }

    #[test]
    fn defaults_exclude_instance_identifying_fields() {
        let defaults = WatermarkSettings::default();
        assert!(defaults.enabled);
        assert!(defaults.include_render_hash);
        assert!(!defaults.include_work_id);
        assert!(!defaults.include_created_at);
        assert!(!defaults.include_export_kind);
        assert!(defaults.author.is_empty());
        assert!(!defaults.visible);

        let ctx = WatermarkContext {
            render_hash: Some("rh3:abcdef".into()),
            work_id: Some("11111111-2222-3333-4444-555555555555".into()),
            created_at_ms: Some(1_733_659_200_000),
            export_kind: Some("png".into()),
            created_at: None,
        };
        let (payload, _) = build_payload(&defaults, &ctx);
        let obj = payload.as_object().unwrap();
        assert_eq!(obj.get("v"), Some(&json!(1)));
        assert_eq!(obj.get("generator"), Some(&json!("inku")));
        assert_eq!(obj.get("render_hash"), Some(&json!("rh3:abcdef")));
        assert!(obj.get("work_id").is_none());
        assert!(obj.get("created_at").is_none());
        assert!(obj.get("export_kind").is_none());
        assert!(obj.get("author").is_none());
        assert!(verify_payload(&payload));
    }

    #[test]
    fn svg_roundtrip_idempotent_and_visible_option() {
        let svg = sample_svg();
        let settings = WatermarkSettings {
            enabled: true,
            include_render_hash: true,
            include_work_id: true,
            include_created_at: true,
            include_export_kind: true,
            author: "Taro & <Inku>".into(),
            visible: true,
        };
        let ctx = WatermarkContext {
            render_hash: Some("rh3:123456".into()),
            work_id: Some("work-001".into()),
            created_at_ms: Some(1_733_659_200_000),
            export_kind: Some("svg".into()),
            created_at: None,
        };

        let (stamped, applied, payload) = apply_svg(&svg, &settings, &ctx, true);
        assert!(applied);
        assert!(payload.is_some());
        assert!(stamped.contains("id=\"inku_watermark\""));
        assert!(stamped.contains("id=\"inku_watermark_visible\""));
        assert!(stamped.contains("Taro &amp; &lt;Inku&gt;"));

        let read = read_svg(&stamped);
        assert!(read.found);
        assert!(read.valid);
        assert!(read.visible);
        assert_eq!(read.format.as_deref(), Some("svg"));
        assert_eq!(read.payload, payload);

        // Idempotent when applied again
        let (stamped_again, applied_again, _) = apply_svg(&stamped, &settings, &ctx, true);
        assert!(applied_again);
        assert_eq!(stamped, stamped_again);

        // Disabled returns unchanged bytes
        let off = WatermarkSettings {
            enabled: false,
            ..settings
        };
        let (unchanged, applied_off, payload_off) = apply_svg(&svg, &off, &ctx, true);
        assert!(!applied_off);
        assert!(payload_off.is_none());
        assert_eq!(unchanged, svg);
    }

    #[test]
    fn png_roundtrip_and_coexists_with_capture_date() {
        let raw_png = minimal_png();
        let dated_png = stamp_capture_date(&raw_png, 1_733_659_200_000, 540).expect("dated");
        let settings = WatermarkSettings {
            enabled: true,
            include_render_hash: true,
            include_work_id: true,
            include_created_at: true,
            include_export_kind: true,
            author: "作者テスト".into(),
            visible: false,
        };
        let ctx = WatermarkContext {
            render_hash: Some("rh3:deadbeef".into()),
            work_id: Some("work-png-1".into()),
            created_at: Some("2026-12-08T12:00:00Z".into()),
            created_at_ms: None,
            export_kind: Some("png".into()),
        };

        let (stamped, applied, payload) = apply_png(&dated_png, &settings, &ctx);
        assert!(applied);
        assert!(payload.is_some());

        // Still decodable as a valid PNG with unchanged pixels
        let decoder = png::Decoder::new(std::io::Cursor::new(&stamped));
        let mut reader = decoder.read_info().expect("valid png");
        let mut pixels = vec![0; reader.output_buffer_size().expect("buf")];
        let info = reader.next_frame(&mut pixels).expect("frame");
        assert_eq!(info.width, 2);
        assert_eq!(info.height, 2);
        assert_eq!(&pixels[..16], &[255u8; 16]);

        let read = read_png(&stamped);
        assert!(read.found);
        assert!(read.valid);
        assert_eq!(read.format.as_deref(), Some("png"));
        assert_eq!(read.payload, payload);

        // Idempotent when applied again
        let (stamped_again, _, _) = apply_png(&stamped, &settings, &ctx);
        assert_eq!(stamped, stamped_again);

        // Tampered JSON fails digest verification
        let mut tampered = stamped.clone();
        let needle = b"work-png-1";
        let pos = tampered
            .windows(needle.len())
            .position(|w| w == needle)
            .expect("needle");
        tampered[pos + needle.len() - 1] = b'2';
        let tampered_read = read_png(&tampered);
        assert!(tampered_read.found);
        assert!(!tampered_read.valid);
    }

    #[test]
    fn render_engine_output_and_digests_are_byte_unchanged() {
        // Verify via a real inku-render call that watermarking never alters render engine output
        // or Score / render_hash digests.
        let score: inku_score::Score = serde_json::from_value(json!({
            "schema_version": "0.10.0",
            "instructions": []
        }))
        .expect("valid score");
        let render_request_json = json!({
            "score": score,
            "options": {
                "resolved_color_map": {},
                "catalog_id": "standard",
                "canvas": { "width": 1000.0, "height": 1000.0 },
                "canvas_aspect_id": "square",
                "svg_profile": "display",
                "render_seed": 42,
                "composition_seed": 7,
                "wild": false
            }
        });
        let render_request_before: inku_render::types::RenderRequest =
            serde_json::from_value(render_request_json.clone()).expect("valid render request");
        let digest_before =
            inku_score::canonical_score_digest(&score).expect("canonical score digest");
        let item_json = serde_json::to_string(&json!({
            "score": score,
            "render_seed": 42,
            "render_wild": false,
            "render_engine_id": "default",
            "render_engine_version": "107",
            "render_color_catalog_id": "standard"
        }))
        .unwrap();
        let render_hash_before =
            inku_pipeline::identity::render_hash(&item_json).expect("render hash");
        let rendered_before =
            inku_render::render::render(render_request_before).expect("render before");

        // Exercise the shared saved_work boundary end-to-end
        let req_bytes = serde_json::to_vec(&json!({
            "action": "watermark_svg",
            "svg": rendered_before.svg,
            "settings": WatermarkSettings::default(),
            "context": {
                "render_hash": render_hash_before,
                "work_id": "should-not-appear-by-default"
            }
        }))
        .unwrap();
        let resp_bytes = crate::saved_work_bytes(&req_bytes);
        let resp: Value = serde_json::from_slice(&resp_bytes).expect("saved_work resp");
        assert_eq!(resp["outcome"], "ok");
        assert_eq!(resp["applied"], true);
        let watermarked_svg = resp["svg"].as_str().expect("svg");
        assert_ne!(watermarked_svg, rendered_before.svg);

        // Read back through saved_work
        let read_req = serde_json::to_vec(&json!({
            "action": "watermark_read",
            "svg": watermarked_svg
        }))
        .unwrap();
        let read_resp: Value =
            serde_json::from_slice(&crate::saved_work_bytes(&read_req)).expect("read resp");
        assert_eq!(read_resp["outcome"], "ok");
        assert_eq!(read_resp["found"], true);
        assert_eq!(read_resp["valid"], true);
        assert!(read_resp["payload"].get("work_id").is_none());

        // Re-render and verify 100% byte identity
        let render_request_after: inku_render::types::RenderRequest =
            serde_json::from_value(render_request_json).expect("valid render request");
        let rendered_after =
            inku_render::render::render(render_request_after).expect("render after");
        let digest_after =
            inku_score::canonical_score_digest(&score).expect("canonical score digest");
        let render_hash_after =
            inku_pipeline::identity::render_hash(&item_json).expect("render hash");
        assert_eq!(
            rendered_before.svg.as_bytes(),
            rendered_after.svg.as_bytes()
        );
        assert_eq!(digest_before, digest_after);
        assert_eq!(render_hash_before, render_hash_after);
    }

    #[test]
    fn rejects_compressed_itxt_and_sanitizes_author_and_svg_rect() {
        // Compressed iTXt (compression_flag = 1) is rejected instead of decompressed.
        let mut bad_itxt_data = Vec::new();
        bad_itxt_data.extend_from_slice(PNG_ITXT_KEYWORD.as_bytes());
        bad_itxt_data.extend_from_slice(&[0, 1, 0, 0, 0]); // flag=1
        bad_itxt_data.extend_from_slice(b"not-decompressed");
        let raw_png = minimal_png();
        let ihdr_end = 8 + 12 + u32::from_be_bytes(raw_png[8..12].try_into().unwrap()) as usize;
        let mut with_compressed = Vec::new();
        with_compressed.extend_from_slice(&raw_png[..ihdr_end]);
        with_compressed.extend_from_slice(&png_chunk(b"iTXt", &bad_itxt_data));
        with_compressed.extend_from_slice(&raw_png[ihdr_end..]);
        let read = read_png(&with_compressed);
        assert!(!read.found);

        // XML-illegal control characters are stripped and author is capped at 120 chars.
        let long_dirty = format!(
            "A\u{0001}\u{0008}\u{000B}\u{001F}\u{FFFE}{}",
            "b".repeat(200)
        );
        let settings = WatermarkSettings {
            author: long_dirty,
            visible: true,
            ..WatermarkSettings::default()
        };
        let doctype_svg = "<?xml version=\"1.0\"?><!-- comment --><!DOCTYPE svg><svg stroke-width=\"5\" width=\"400\" height=\"300\"><rect/></svg>";
        let (stamped, applied, payload) =
            apply_svg(doctype_svg, &settings, &WatermarkContext::default(), true);
        assert!(applied);
        let author = payload.unwrap()["author"].as_str().unwrap().to_owned();
        assert_eq!(author.chars().count(), MAX_AUTHOR_CHARS);
        assert!(!author.chars().any(|c| !is_valid_xml_char(c)));
        // Viewbox rect must read width=400, height=300 (not stroke-width=5 or 1000x1000 fallback)
        assert_eq!(svg_viewbox_rect(doctype_svg), (0.0, 0.0, 400.0, 300.0));
        assert!(stamped.contains("id=\"inku_watermark_visible\""));

        // build_png_chunks produces valid chunks that splice cleanly after IHDR
        let (chunks, chunks_applied, chunks_payload) = build_png_chunks(
            &WatermarkSettings::default(),
            &WatermarkContext::default(),
            true,
        );
        assert!(chunks_applied);
        let mut spliced = Vec::new();
        spliced.extend_from_slice(&raw_png[..ihdr_end]);
        spliced.extend_from_slice(&chunks);
        spliced.extend_from_slice(&raw_png[ihdr_end..]);
        let spliced_read = read_png(&spliced);
        assert!(spliced_read.found);
        assert!(spliced_read.valid);
        assert_eq!(spliced_read.payload, chunks_payload);
    }
}

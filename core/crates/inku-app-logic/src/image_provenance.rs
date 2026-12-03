//! The shooting facts an image carries and the note parts they make.
//!
//! The image tab writes them into the source note, which is saved with the work and shown
//! to whoever the work is shared with. So only the shooting facts are read: the GPS
//! directory is never opened, and the location never reaches the note (the author's
//! choice, 2026-10-25). Exif is a TIFF structure: it sits in a JPEG's APP1 segment after
//! `Exif\0\0`, in a PNG's `eXIf` chunk, and is the whole file of a TIFF. Anything
//! unreadable gives no facts rather than an error.
//!
//! The Web reads the same bytes in the browser (so the note appears the moment a file is
//! chosen) and checks itself against `fixtures/image-provenance-cases.json`. Where the Web
//! and macOS differed, the Web's rule is the rule: the date text is trimmed, a number is
//! rounded to one decimal as JavaScript `toFixed(1)` does (the exact binary value, a true
//! tie to the larger), and ISO is rounded to a whole number. Host-specific labels (the file
//! name label) stay with the host.

use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Map, Value, json};

const TAG_MAKE: u16 = 0x010f;
const TAG_MODEL: u16 = 0x0110;
const TAG_DATE_TIME: u16 = 0x0132;
const TAG_EXIF_IFD: u16 = 0x8769;
const TAG_EXPOSURE_TIME: u16 = 0x829a;
const TAG_F_NUMBER: u16 = 0x829d;
const TAG_ISO: u16 = 0x8827;
const TAG_DATE_TIME_ORIGINAL: u16 = 0x9003;
const TAG_FOCAL_LENGTH: u16 = 0x920a;
const TAG_LENS_MODEL: u16 = 0xa434;

/// The shooting facts. Numbers are positive and finite when present.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Facts {
    pub taken_at: Option<String>,
    pub make: Option<String>,
    pub model: Option<String>,
    pub lens: Option<String>,
    pub f_number: Option<f64>,
    /// Seconds.
    pub exposure_time: Option<f64>,
    pub iso: Option<f64>,
    /// Millimetres.
    pub focal_length: Option<f64>,
}

impl Facts {
    fn is_empty(&self) -> bool {
        *self == Facts::default()
    }

    fn to_json(&self) -> Value {
        let mut map = Map::new();
        let texts = [
            ("taken_at", &self.taken_at),
            ("make", &self.make),
            ("model", &self.model),
            ("lens", &self.lens),
        ];
        for (key, value) in texts {
            if let Some(value) = value {
                map.insert(key.into(), json!(value));
            }
        }
        let numbers = [
            ("f_number", self.f_number),
            ("exposure_time", self.exposure_time),
            ("iso", self.iso),
            ("focal_length", self.focal_length),
        ];
        for (key, value) in numbers {
            if let Some(value) = value {
                // A whole number is written as one, as JSON written by a browser has it.
                let number = if value.fract() == 0.0 && value < 9.0e15 {
                    json!(value as i64)
                } else {
                    json!(value)
                };
                map.insert(key.into(), number);
            }
        }
        Value::Object(map)
    }

    fn from_json(value: &Value) -> Option<Facts> {
        let object = value.as_object()?;
        let text = |key: &str| object.get(key).and_then(Value::as_str).map(str::to_owned);
        let number = |key: &str| {
            object
                .get(key)
                .and_then(Value::as_f64)
                .filter(|v| v.is_finite() && *v > 0.0)
        };
        Some(Facts {
            taken_at: text("taken_at"),
            make: text("make"),
            model: text("model"),
            lens: text("lens"),
            f_number: number("f_number"),
            exposure_time: number("exposure_time"),
            iso: number("iso"),
            focal_length: number("focal_length"),
        })
    }
}

#[derive(Clone, Copy)]
struct Entry {
    kind: u16,
    count: u64,
    offset: usize,
}

struct Tiff<'a> {
    data: &'a [u8],
    little: bool,
}

impl<'a> Tiff<'a> {
    fn new(data: &'a [u8]) -> Option<Self> {
        let little = match data.get(..2)? {
            [0x49, 0x49] => true,
            [0x4d, 0x4d] => false,
            _ => return None,
        };
        let tiff = Tiff { data, little };
        (tiff.u16(2)? == 42).then_some(tiff)
    }

    fn u16(&self, at: usize) -> Option<u16> {
        let b: [u8; 2] = self.data.get(at..at.checked_add(2)?)?.try_into().ok()?;
        Some(if self.little {
            u16::from_le_bytes(b)
        } else {
            u16::from_be_bytes(b)
        })
    }

    fn u32(&self, at: usize) -> Option<u32> {
        let b: [u8; 4] = self.data.get(at..at.checked_add(4)?)?.try_into().ok()?;
        Some(if self.little {
            u32::from_le_bytes(b)
        } else {
            u32::from_be_bytes(b)
        })
    }

    fn i32(&self, at: usize) -> Option<i32> {
        self.u32(at).map(|v| v as i32)
    }

    /// The entries of one IFD, by tag. Entries that point outside the data are dropped;
    /// a later entry with the same tag replaces an earlier one.
    fn entries(&self, at: usize) -> Vec<(u16, Entry)> {
        let mut found: Vec<(u16, Entry)> = Vec::new();
        if at == 0 || at + 2 > self.data.len() {
            return found;
        }
        let Some(count) = self.u16(at) else {
            return found;
        };
        for i in 0..usize::from(count) {
            let entry_at = at + 2 + i * 12;
            if entry_at + 12 > self.data.len() {
                break;
            }
            let (Some(tag), Some(kind), Some(value_count)) = (
                self.u16(entry_at),
                self.u16(entry_at + 2),
                self.u32(entry_at + 4),
            ) else {
                break;
            };
            let unit: u64 = match kind {
                1 | 2 | 7 => 1,
                3 => 2,
                4 | 9 => 4,
                5 | 10 => 8,
                _ => 0,
            };
            let size = unit * u64::from(value_count);
            if size == 0 {
                continue;
            }
            // Values of four bytes or fewer are stored in the entry itself.
            let offset = if size <= 4 {
                entry_at + 8
            } else {
                match self.u32(entry_at + 8) {
                    Some(v) => v as usize,
                    None => continue,
                }
            };
            if offset as u64 + size > self.data.len() as u64 {
                continue;
            }
            found.retain(|(t, _)| *t != tag);
            found.push((
                tag,
                Entry {
                    kind,
                    count: u64::from(value_count),
                    offset,
                },
            ));
        }
        found
    }

    fn text(&self, entry: Option<Entry>) -> Option<String> {
        let entry = entry.filter(|e| e.kind == 2)?;
        let bytes = self
            .data
            .get(entry.offset..entry.offset + entry.count as usize)?;
        let end = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
        let value = String::from_utf8_lossy(&bytes[..end]).trim().to_owned();
        (!value.is_empty()).then_some(value)
    }

    fn number(&self, entry: Option<Entry>) -> Option<f64> {
        let entry = entry?;
        let at = entry.offset;
        match entry.kind {
            3 => self.u16(at).map(f64::from),
            4 => self.u32(at).map(f64::from),
            9 => self.i32(at).map(f64::from),
            5 => {
                let (n, d) = (f64::from(self.u32(at)?), f64::from(self.u32(at + 4)?));
                (d != 0.0).then(|| n / d)
            }
            10 => {
                let (n, d) = (f64::from(self.i32(at)?), f64::from(self.i32(at + 4)?));
                (d != 0.0).then(|| n / d)
            }
            _ => None,
        }
    }
}

fn find(entries: &[(u16, Entry)], tag: u16) -> Option<Entry> {
    entries.iter().find(|(t, _)| *t == tag).map(|(_, e)| *e)
}

fn facts_from_tiff(data: &[u8]) -> Option<Facts> {
    let tiff = Tiff::new(data)?;
    let ifd0 = tiff.entries(tiff.u32(4)? as usize);
    let exif_at = tiff.number(find(&ifd0, TAG_EXIF_IFD)).unwrap_or(0.0);
    let exif = if exif_at > 0.0 && exif_at < data.len() as f64 {
        tiff.entries(exif_at as usize)
    } else {
        Vec::new()
    };
    let positive = |v: Option<f64>| v.filter(|v| v.is_finite() && *v > 0.0);
    let facts = Facts {
        taken_at: tiff
            .text(find(&exif, TAG_DATE_TIME_ORIGINAL))
            .or_else(|| tiff.text(find(&ifd0, TAG_DATE_TIME))),
        make: tiff.text(find(&ifd0, TAG_MAKE)),
        model: tiff.text(find(&ifd0, TAG_MODEL)),
        lens: tiff.text(find(&exif, TAG_LENS_MODEL)),
        f_number: positive(tiff.number(find(&exif, TAG_F_NUMBER))),
        exposure_time: positive(tiff.number(find(&exif, TAG_EXPOSURE_TIME))),
        iso: positive(tiff.number(find(&exif, TAG_ISO))),
        focal_length: positive(tiff.number(find(&exif, TAG_FOCAL_LENGTH))),
    };
    (!facts.is_empty()).then_some(facts)
}

fn jpeg_exif(data: &[u8]) -> Option<&[u8]> {
    let mut at = 2usize;
    while at + 4 <= data.len() {
        if data[at] != 0xff {
            return None;
        }
        let marker = data[at + 1];
        // Start of scan or end of image: the metadata segments are behind us.
        if marker == 0xda || marker == 0xd9 {
            return None;
        }
        let length = usize::from(u16::from_be_bytes([data[at + 2], data[at + 3]]));
        let body = at + 4;
        if marker == 0xe1
            && length >= 8
            && body + 6 <= data.len()
            && &data[body..body + 6] == b"Exif\0\0"
        {
            let start = body + 6;
            let end = (at + 2 + length).min(data.len());
            return data.get(start..end);
        }
        at += 2 + length;
    }
    None
}

fn png_exif(data: &[u8]) -> Option<&[u8]> {
    let mut at = 8usize;
    while at + 8 <= data.len() {
        let length = u32::from_be_bytes(data[at..at + 4].try_into().ok()?) as usize;
        let kind = &data[at + 4..at + 8];
        let body = at + 8;
        if kind == b"eXIf" {
            return data.get(body..body.checked_add(length)?);
        }
        if kind == b"IEND" {
            return None;
        }
        at = body.checked_add(length)?.checked_add(4)?;
    }
    None
}

/// The shooting facts of a JPEG, PNG or TIFF, or `None` when there are none.
#[must_use]
pub fn read_facts(data: &[u8]) -> Option<Facts> {
    if data.len() < 8 {
        return None;
    }
    let tiff = if data[..2] == [0xff, 0xd8] {
        jpeg_exif(data)?
    } else if data[..4] == [0x89, 0x50, 0x4e, 0x47] {
        png_exif(data)?
    } else if data[..2] == [0x49, 0x49] || data[..2] == [0x4d, 0x4d] {
        data
    } else {
        return None;
    };
    facts_from_tiff(tiff)
}

/// JavaScript `String(Number(value.toFixed(1)))`: the exact binary value rounded to one
/// decimal, a true tie to the larger, and no trailing `.0`.
fn trim_number(value: f64) -> String {
    let mut text = format!("{value:.1}");
    // Rust rounds a true tie to even; JavaScript to the larger.
    let long = format!("{value:.60}");
    if let Some((_, tail)) = long.split_once('.')
        && tail.len() > 1
        && tail[1..].starts_with('5')
        && tail[2..].bytes().all(|b| b == b'0')
    {
        text = format!("{:.1}", ((value * 10.0).floor() + 1.0) / 10.0);
    }
    match text.strip_suffix(".0") {
        Some(whole) => whole.to_owned(),
        None => text,
    }
}

fn exposure_text(seconds: f64) -> String {
    // Shorter than half a second reads as a fraction, as cameras print it.
    if seconds < 0.5 {
        format!("1/{} s", (1.0 / seconds).round())
    } else {
        format!("{} s", trim_number(seconds))
    }
}

/// `Apple iPhone 15 Pro`, without the maker twice when the model already names it.
fn camera(facts: &Facts) -> Option<String> {
    match (&facts.make, &facts.model) {
        (Some(make), Some(model)) => {
            Some(if model.to_lowercase().starts_with(&make.to_lowercase()) {
                model.clone()
            } else {
                format!("{make} {model}")
            })
        }
        (None, Some(model)) => Some(model.clone()),
        (Some(make), None) => Some(make.clone()),
        (None, None) => None,
    }
}

/// The note parts the facts make: `first` (the capture time, which follows the file name
/// on the first line) and `second` (the camera, then the exposure parts).
#[must_use]
pub fn provenance_parts(facts: &Facts) -> (Vec<String>, Vec<String>) {
    let mut first = Vec::new();
    let mut second = Vec::new();
    if let Some(taken_at) = facts.taken_at.as_ref().filter(|t| !t.is_empty()) {
        first.push(taken_at.clone());
    }
    if let Some(body) = camera(facts) {
        second.push(body);
    }
    if let Some(f) = facts.f_number {
        second.push(format!("f/{}", trim_number(f)));
    }
    if let Some(s) = facts.exposure_time {
        second.push(exposure_text(s));
    }
    if let Some(iso) = facts.iso {
        second.push(format!("ISO {}", iso.round()));
    }
    if let Some(mm) = facts.focal_length {
        second.push(format!("{} mm", trim_number(mm)));
    }
    (first, second)
}

/// The `image_exif_facts` action: `image_base64` in; `{facts}` out, `facts` null when the
/// image carries none.
pub(crate) fn facts_answer(request: &Map<String, Value>) -> Result<Value, &'static str> {
    let bytes = STANDARD
        .decode(
            request
                .get("image_base64")
                .and_then(Value::as_str)
                .ok_or("image_base64")?,
        )
        .map_err(|_| "image_base64")?;
    Ok(match read_facts(&bytes) {
        Some(facts) => json!({"outcome":"ok","facts":facts.to_json()}),
        None => json!({"outcome":"ok","facts":Value::Null}),
    })
}

/// The `image_provenance_lines` action: `facts` in (the answer of `image_exif_facts`);
/// `{first, second}` out, the host joining each with " · " and putting its file name
/// label in front of `first`.
pub(crate) fn lines_answer(request: &Map<String, Value>) -> Result<Value, &'static str> {
    let facts = match request.get("facts") {
        Some(Value::Null) | None => Facts::default(),
        Some(value) => Facts::from_json(value).ok_or("facts")?,
    };
    let (first, second) = provenance_parts(&facts);
    Ok(json!({"outcome":"ok","first":first,"second":second}))
}

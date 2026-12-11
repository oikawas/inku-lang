//! The generation date a downloaded PNG carries: an `eXIf` chunk (read as EXIF by Finder,
//! Preview, Lightroom, exiftool) and a `tEXt` "Creation Time" entry for viewers that ignore
//! eXIf, both right after IHDR. The Web, macOS and Android hosts used to write these bytes
//! each in their own code; this is the one writer. The host passes the instant and its UTC
//! offset in minutes, so the core carries no time zone data.
//!
//! Stamping a PNG that already carries the pair this module writes, right after IHDR, replaces
//! that pair: the same instant gives the same bytes again, and another instant leaves one pair
//! with the new date. The pair is recognised by its shape only (an `eXIf` of this module's
//! length and fixed bytes, then a `tEXt` "Creation Time", both with intact CRCs); the date
//! values are not read. Any other chunk right after IHDR, such as a watermark, means the new
//! pair is inserted and the rest is kept as it was.

use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};

const PNG_SIGNATURE: [u8; 8] = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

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

fn chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(12 + data.len());
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    out.extend_from_slice(&crc32(&out[4..]).to_be_bytes());
    out
}

/// The wall-clock reading of an instant at a UTC offset.
struct Local {
    year: i64,
    month: usize,
    day: i64,
    hour: i64,
    minute: i64,
    second: i64,
    weekday: usize,
    offset_minutes: i64,
}

fn local(epoch_ms: i64, offset_minutes: i64) -> Local {
    let seconds = epoch_ms.div_euclid(1000) + offset_minutes * 60;
    let days = seconds.div_euclid(86_400);
    let of_day = seconds.rem_euclid(86_400);
    // Civil date from days since 1970-01-01 (proleptic Gregorian).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    Local {
        year,
        month: month as usize,
        day,
        hour: of_day / 3600,
        minute: of_day % 3600 / 60,
        second: of_day % 60,
        weekday: (days + 4).rem_euclid(7) as usize,
        offset_minutes,
    }
}

impl Local {
    /// "YYYY:MM:DD HH:MM:SS"
    fn exif_date(&self) -> String {
        format!(
            "{}:{:02}:{:02} {:02}:{:02}:{:02}",
            self.year, self.month, self.day, self.hour, self.minute, self.second
        )
    }
    fn offset(&self, colon: bool) -> String {
        let sign = if self.offset_minutes < 0 { '-' } else { '+' };
        let abs = self.offset_minutes.abs();
        let separator = if colon { ":" } else { "" };
        format!("{sign}{:02}{separator}{:02}", abs / 60, abs % 60)
    }
}

/// `text` as ASCII in exactly `length` bytes, cut and NUL-padded.
fn ascii(text: &str, length: usize) -> Vec<u8> {
    let mut bytes = vec![0; length];
    for (slot, byte) in bytes.iter_mut().zip(text.bytes()).take(length - 1) {
        *slot = byte;
    }
    bytes
}

const IFD0_ENTRIES: usize = 2;
const EXIF_ENTRIES: usize = 6;
const IFD0_AT: usize = 8;
const EXIF_IFD_AT: usize = IFD0_AT + 2 + IFD0_ENTRIES * 12 + 4;
/// Where the date values start in the TIFF stream; every byte before is the same for any instant.
const DATE_AT: usize = EXIF_IFD_AT + 2 + EXIF_ENTRIES * 12 + 4;
const OFFSET_AT: usize = DATE_AT + 20;
/// The length of the TIFF stream `exif_block` writes.
const EXIF_LEN: usize = OFFSET_AT + 7;
const CREATION_TIME: &[u8] = b"Creation Time\0";

/// A little-endian TIFF stream holding the date tags only: IFD0 DateTime and the Exif IFD
/// pointer; Exif IFD ExifVersion, DateTimeOriginal, DateTimeDigitized and the three offsets.
fn exif_block(time: &Local) -> Vec<u8> {
    let mut bytes = vec![0_u8; EXIF_LEN];
    bytes[0..2].copy_from_slice(b"II");
    bytes[2..4].copy_from_slice(&42_u16.to_le_bytes());
    bytes[4..8].copy_from_slice(&(IFD0_AT as u32).to_le_bytes());
    fn entry(
        bytes: &mut [u8],
        cursor: &mut usize,
        tag: u16,
        kind: u16,
        count: u32,
        value: [u8; 4],
    ) {
        let at = *cursor;
        bytes[at..at + 2].copy_from_slice(&tag.to_le_bytes());
        bytes[at + 2..at + 4].copy_from_slice(&kind.to_le_bytes());
        bytes[at + 4..at + 8].copy_from_slice(&count.to_le_bytes());
        bytes[at + 8..at + 12].copy_from_slice(&value);
        *cursor += 12;
    }
    const ASCII: u16 = 2;
    const LONG: u16 = 4;
    const UNDEFINED: u16 = 7;
    let long = |value: usize| (value as u32).to_le_bytes();
    let mut cursor = IFD0_AT;
    bytes[cursor..cursor + 2].copy_from_slice(&(IFD0_ENTRIES as u16).to_le_bytes());
    cursor += 2;
    entry(&mut bytes, &mut cursor, 0x0132, ASCII, 20, long(DATE_AT));
    entry(&mut bytes, &mut cursor, 0x8769, LONG, 1, long(EXIF_IFD_AT));
    cursor += 4; // no IFD1
    bytes[cursor..cursor + 2].copy_from_slice(&(EXIF_ENTRIES as u16).to_le_bytes());
    cursor += 2;
    entry(&mut bytes, &mut cursor, 0x9000, UNDEFINED, 4, *b"0231");
    entry(&mut bytes, &mut cursor, 0x9003, ASCII, 20, long(DATE_AT));
    entry(&mut bytes, &mut cursor, 0x9004, ASCII, 20, long(DATE_AT));
    entry(&mut bytes, &mut cursor, 0x9010, ASCII, 7, long(OFFSET_AT));
    entry(&mut bytes, &mut cursor, 0x9011, ASCII, 7, long(OFFSET_AT));
    entry(&mut bytes, &mut cursor, 0x9012, ASCII, 7, long(OFFSET_AT));
    bytes[DATE_AT..DATE_AT + 20].copy_from_slice(&ascii(&time.exif_date(), 20));
    bytes[OFFSET_AT..OFFSET_AT + 7].copy_from_slice(&ascii(&time.offset(true), 7));
    bytes
}

fn creation_time(time: &Local) -> Vec<u8> {
    let text = format!(
        "Creation Time\0{}, {:02} {} {} {:02}:{:02}:{:02} {}",
        DAYS[time.weekday],
        time.day,
        MONTHS[time.month - 1],
        time.year,
        time.hour,
        time.minute,
        time.second,
        time.offset(false)
    );
    chunk(b"tEXt", text.as_bytes())
}

/// The chunk of `kind` that starts at `at`, when it fits in `png` and its CRC holds: its data
/// and the offset just past it.
fn intact_chunk<'a>(png: &'a [u8], at: usize, kind: &[u8; 4]) -> Option<(&'a [u8], usize)> {
    let length = u32::from_be_bytes(png.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize;
    let end = at.checked_add(12)?.checked_add(length)?;
    let body = png.get(at + 4..end - 4)?;
    let crc = u32::from_be_bytes(png.get(end - 4..end)?.try_into().ok()?);
    (&body[..4] == kind && crc32(body) == crc).then(|| (&body[4..], end))
}

/// The offset just past the date pair this module writes, when that pair starts at `at`: an
/// `eXIf` of `exif_block`'s length whose bytes before the date values are `exif_block`'s, then
/// a `tEXt` "Creation Time". The date values themselves are not read.
fn own_date_pair_end(png: &[u8], at: usize) -> Option<usize> {
    let (exif, after_exif) = intact_chunk(png, at, b"eXIf")?;
    if exif.len() != EXIF_LEN || exif[..DATE_AT] != exif_block(&local(0, 0))[..DATE_AT] {
        return None;
    }
    let (text, end) = intact_chunk(png, after_exif, b"tEXt")?;
    text.starts_with(CREATION_TIME).then_some(end)
}

/// A copy of `png` carrying the instant as its capture date, or `None` for bytes that are
/// not a PNG with an IHDR (which a host then keeps as they are). When the chunks right after
/// IHDR are the pair this module wrote, the new pair takes their place; otherwise the new
/// pair is inserted after IHDR and every other chunk is kept.
#[must_use]
pub fn stamp_capture_date(png: &[u8], epoch_ms: i64, offset_minutes: i64) -> Option<Vec<u8>> {
    if png.len() < 8 + 25 || png[..8] != PNG_SIGNATURE {
        return None;
    }
    let ihdr = u32::from_be_bytes(png[8..12].try_into().ok()?) as usize;
    let insert_at = 8 + 12 + ihdr;
    if insert_at > png.len() {
        return None;
    }
    let time = local(epoch_ms, offset_minutes);
    let exif = chunk(b"eXIf", &exif_block(&time));
    let text = creation_time(&time);
    let keep_from = own_date_pair_end(png, insert_at).unwrap_or(insert_at);
    let mut out = Vec::with_capacity(png.len() - (keep_from - insert_at) + exif.len() + text.len());
    out.extend_from_slice(&png[..insert_at]);
    out.extend_from_slice(&exif);
    out.extend_from_slice(&text);
    out.extend_from_slice(&png[keep_from..]);
    Some(out)
}

/// The `png_stamp_capture_date` action: `png_base64`, `epoch_ms` and `utc_offset_minutes`
/// in; `png_base64` out, with `stamped` false (and the bytes as sent) for a non-PNG.
pub(crate) fn answer(request: &serde_json::Map<String, Value>) -> Result<Value, &'static str> {
    let png = STANDARD
        .decode(
            request
                .get("png_base64")
                .and_then(Value::as_str)
                .ok_or("png_base64")?,
        )
        .map_err(|_| "png_base64")?;
    let epoch_ms = request
        .get("epoch_ms")
        .and_then(Value::as_i64)
        .ok_or("epoch_ms")?;
    let offset = request
        .get("utc_offset_minutes")
        .and_then(Value::as_i64)
        .filter(|minutes| minutes.abs() < 24 * 60)
        .ok_or("utc_offset_minutes")?;
    Ok(match stamp_capture_date(&png, epoch_ms, offset) {
        Some(stamped) => {
            json!({"outcome":"ok","stamped":true,"png_base64":STANDARD.encode(stamped)})
        }
        None => json!({"outcome":"ok","stamped":false,"png_base64":STANDARD.encode(png)}),
    })
}

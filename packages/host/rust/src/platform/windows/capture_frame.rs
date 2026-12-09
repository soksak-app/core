//! The images and the records of the stills of Windows without a call of the system: the composition of the windows of a still into
//! one image, the PNG of a still with the ICC profile of its display (capture.rs), and the plan, the frame files, stills.jsonl and
//! the counts of a recording (capture_recording.rs).

use std::borrow::Cow;

use ::windows::Win32::Foundation::RECT;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

/// The frame file of a still of a recording (docs/spec/endpoint.md), as the native library of macOS and Linux writes it: three
/// little-endian u32 (width, height, row stride), eight f64 (content x, y, width and height, content scale, device scale, and the
/// request time and the completion time of the still in ms on the capture clock), the marker LZ4S, the u32 byte count of the
/// compressed block and the u32 CRC-32 (IEEE, as zlib crc32) of the pixels, then one raw LZ4 block of all pixels with their row
/// padding: the block that LZ4_compress_default writes in capture.c, which lz4_flex writes here with compress_into.
pub(super) const FRAME_HEADER_BYTES: usize = 3 * 4 + 8 * 8;
pub(super) const FRAME_ENCODED_HEADER_BYTES: usize = FRAME_HEADER_BYTES + 12;
const FRAME_MARKER: &[u8; 4] = b"LZ4S";

/// The outcome of a still of a recording.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Outcome {
    NotRequested,
    Written,
    Failed,
}

impl Outcome {
    fn name(self) -> &'static str {
        match self {
            Self::NotRequested => "not-requested",
            Self::Written => "written",
            Self::Failed => "failed",
        }
    }
}

/// The plan of a recording: the number of stills, or the reason that the plan is refused, with the messages of the native library:
/// gap from 1 to 1000 ms and one of seconds (above 0, at most 600) and frames (1 to 4096), at most 4096 stills.
pub(super) fn still_plan(gap: f64, seconds: f64, frames: i32) -> Result<usize, String> {
    if !gap.is_finite() || !(1.0..=1000.0).contains(&gap) {
        return Err("gap must be a number of milliseconds from 1 to 1000".to_string());
    }
    let (has_seconds, has_frames) = (seconds != 0.0, frames != 0);
    if has_seconds && has_frames {
        return Err("give seconds or frames, not both".to_string());
    }
    if !has_seconds && !has_frames {
        return Err("a recording needs seconds or frames".to_string());
    }
    if has_seconds {
        if !(seconds > 0.0 && seconds <= 600.0) {
            return Err("seconds must be above 0 and at most 600".to_string());
        }
        // Every still whose planned time n·gap is before the length.
        let count = (seconds * 1000.0 / gap).ceil();
        if count > 4096.0 {
            return Err(format!(
                "the recording plans {count:.0} stills, more than 4096"
            ));
        }
        return Ok(count as usize);
    }
    if !(1..=4096).contains(&frames) {
        return Err("frames must be an integer from 1 to 4096".to_string());
    }
    Ok(frames as usize)
}

/// The time (ns) at which still index of a recording that started at start is planned.
pub(super) fn planned_time(start: u64, gap: f64, index: usize) -> u64 {
    start + (index as f64 * gap * 1e6).round() as u64
}

/// The frame file of still: its header with the scale of its window and the request and completion times (ns), and the LZ4 block of
/// its pixels.
pub(super) fn encode_frame(
    still: &StillImage,
    scale: f64,
    requested: u64,
    completed: u64,
) -> Result<Vec<u8>, String> {
    let pixels = &still.pixels;
    let mut encoded = vec![
        0u8;
        FRAME_ENCODED_HEADER_BYTES
            + lz4_flex::block::get_maximum_output_size(pixels.len())
    ];
    encoded[0..4].copy_from_slice(&(still.width as u32).to_le_bytes());
    encoded[4..8].copy_from_slice(&(still.height as u32).to_le_bytes());
    encoded[8..12].copy_from_slice(&(still.width as u32 * 4).to_le_bytes());
    for (index, value) in [
        0.0,
        0.0,
        still.width as f64 / scale,
        still.height as f64 / scale,
        1.0,
        scale,
        requested as f64 / 1e6,
        completed as f64 / 1e6,
    ]
    .into_iter()
    .enumerate()
    {
        encoded[12 + index * 8..20 + index * 8].copy_from_slice(&value.to_le_bytes());
    }
    encoded[FRAME_HEADER_BYTES..FRAME_HEADER_BYTES + 4].copy_from_slice(FRAME_MARKER);
    let count = lz4_flex::block::compress_into(pixels, &mut encoded[FRAME_ENCODED_HEADER_BYTES..])
        .map_err(|e| format!("the frame could not be losslessly compressed: {e}"))?;
    encoded[FRAME_HEADER_BYTES + 4..FRAME_HEADER_BYTES + 8]
        .copy_from_slice(&(count as u32).to_le_bytes());
    encoded[FRAME_HEADER_BYTES + 8..FRAME_HEADER_BYTES + 12]
        .copy_from_slice(&crc32fast::hash(pixels).to_le_bytes());
    encoded.truncate(FRAME_ENCODED_HEADER_BYTES + count);
    Ok(encoded)
}

/// The record of one planned still, a row of stills.jsonl. A time of 0 is a time that was not read; windows is None for a still that
/// was not requested.
#[derive(Clone, Debug)]
pub(super) struct StillRow {
    pub(super) outcome: Outcome,
    pub(super) requested: u64,
    pub(super) completed: u64,
    pub(super) failure: Option<String>,
    pub(super) profile: Option<String>,
    pub(super) windows: Option<Vec<usize>>,
    pub(super) stages: [u64; 5],
}

impl Default for StillRow {
    fn default() -> Self {
        Self {
            outcome: Outcome::NotRequested,
            requested: 0,
            completed: 0,
            failure: None,
            profile: None,
            windows: None,
            stages: [0; 5],
        }
    }
}

/// The processing ticks of a row, in the order of StillRow::stages.
const STAGE_NAMES: [&str; 5] = [
    "writeStartTime",
    "writeCompleteTime",
    "writerEnqueuedTime",
    "writerStartTime",
    "writerCompleteTime",
];
pub(super) const STAGE_WRITE_START: usize = 0;
pub(super) const STAGE_WRITE_COMPLETE: usize = 1;
pub(super) const STAGE_WRITER_ENQUEUED: usize = 2;
pub(super) const STAGE_WRITER_START: usize = 3;
pub(super) const STAGE_WRITER_COMPLETE: usize = 4;

/// A time of the capture clock as the decimal string of its nanoseconds, or null for a time that was not read.
pub(super) fn tick_text(time: u64) -> Value {
    if time == 0 {
        Value::Null
    } else {
        Value::String(time.to_string())
    }
}

/// stills.jsonl of a recording: one row per planned still, with the times in nanoseconds of the capture clock in the fields of the
/// mach ticks of macOS and the timebase 1/1, as the recordings of Linux write them. The capture names no colour space, so colorSpace
/// is null and the profile file names the space.
pub(super) fn stills_jsonl(rows: &[StillRow], start: u64, gap: f64) -> Result<Vec<u8>, String> {
    let requested_gap = crate::json_write::Finite::at("stills.jsonl requestedGap", gap)?;
    let mut lines = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        let written = row.outcome == Outcome::Written;
        let mut fields = Map::new();
        fields.insert("index".into(), json!(index));
        fields.insert("planned".into(), tick_text(planned_time(start, gap, index)));
        fields.insert("requested".into(), tick_text(row.requested));
        fields.insert("completed".into(), tick_text(row.completed));
        fields.insert("outcome".into(), json!(row.outcome.name()));
        fields.insert("error".into(), json!(row.failure));
        fields.insert(
            "frame".into(),
            json!(written.then(|| format!("frame-{index:04}.bgra"))),
        );
        fields.insert("windows".into(), json!(row.windows));
        fields.insert("colorSpace".into(), Value::Null);
        fields.insert(
            "colorProfile".into(),
            json!(row.profile.as_ref().filter(|_| written)),
        );
        fields.insert("requestedGap".into(), json!(requested_gap));
        fields.insert("machTimebaseNumerator".into(), json!(1));
        fields.insert("machTimebaseDenominator".into(), json!(1));
        for (name, time) in STAGE_NAMES.iter().zip(row.stages) {
            fields.insert((*name).into(), tick_text(time));
        }
        crate::json_write::write_json_to(&mut lines, &Value::Object(fields), false)
            .map_err(|e| format!("stills.jsonl row {index}: {e}"))?;
        lines.push(b'\n');
    }
    Ok(lines)
}

/// The counts of a stopped recording: the planned stills without a written frame, the stills requested more than one gap after
/// their planned time, and the longest interval (ms) between the request times of two consecutive written frames.
pub(super) fn recording_counts(rows: &[StillRow], start: u64, gap: f64) -> (i32, i32, f64) {
    let (mut missed, mut late, mut longest) = (0, 0, 0.0f64);
    let mut previous = 0u64;
    let step = (gap * 1e6).round() as u64;
    for (index, row) in rows.iter().enumerate() {
        if row.outcome != Outcome::Written {
            missed += 1;
        } else {
            if previous != 0 && row.requested > previous {
                longest = longest.max((row.requested - previous) as f64 / 1e6);
            }
            previous = row.requested;
        }
        if row.requested > planned_time(start, gap, index) + step {
            late += 1;
        }
    }
    (missed, late, longest)
}

/// The reason of display-link.json: Windows gives no callback of each refresh of a display, which the trace of macOS records from
/// CADisplayLink, so a recording on Windows observes no display link.
const NO_DISPLAY_LINK: &str = "Windows gives no callback of each refresh of the display, so a recording on Windows observes no display link";

/// display-link.json of a recording on Windows: the state unavailable with its reason and no observation.
pub(super) fn display_link_json() -> Vec<u8> {
    format!(
        "{{\n  \"state\": \"unavailable\",\n  \"reason\": {},\n  \"observations\": [],\n  \"omittedObservations\": 0\n}}\n",
        Value::String(NO_DISPLAY_LINK.to_string())
    )
    .into_bytes()
}

/// A picture in pixels of the screen: BGRA rows of width × 4 bytes with premultiplied alpha, the layout of
/// DXGI_FORMAT_B8G8R8A8_UNORM that the frames of Windows.Graphics.Capture hold.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct StillImage {
    pub(super) width: usize,
    pub(super) height: usize,
    pub(super) pixels: Vec<u8>,
}

/// The picture of one window of a still and the place of its top left corner on the screen, in pixels.
pub(super) struct StillLayer {
    pub(super) x: i32,
    pub(super) y: i32,
    pub(super) image: StillImage,
}

/// Draws layers, given from the front to the back, from the back to the front into one picture of area, the rectangle of the screen
/// that the still holds: a pixel of a window over another is drawn with the operator over of premultiplied alpha, and a pixel that no
/// window covers holds 0, a transparent pixel.
pub(super) fn compose_still(area: &RECT, layers: &[StillLayer]) -> StillImage {
    let width = (area.right - area.left) as usize;
    let height = (area.bottom - area.top) as usize;
    let mut still = StillImage {
        width,
        height,
        pixels: vec![0; width * height * 4],
    };
    for layer in layers.iter().rev() {
        for row in 0..layer.image.height {
            let y = i64::from(layer.y) + row as i64 - i64::from(area.top);
            if y < 0 || y >= height as i64 {
                continue;
            }
            for column in 0..layer.image.width {
                let x = i64::from(layer.x) + column as i64 - i64::from(area.left);
                if x < 0 || x >= width as i64 {
                    continue;
                }
                let source = (row * layer.image.width + column) * 4;
                let target = (y as usize * width + x as usize) * 4;
                over(
                    &mut still.pixels[target..target + 4],
                    &layer.image.pixels[source..source + 4],
                );
            }
        }
    }
    still
}

/// Draws the premultiplied pixel source over the premultiplied pixel target.
fn over(target: &mut [u8], source: &[u8]) {
    let cover = 255 - u32::from(source[3]);
    for channel in 0..4 {
        target[channel] =
            (u32::from(source[channel]) + (u32::from(target[channel]) * cover + 127) / 255) as u8;
    }
}

/// Divides a premultiplied colour by its alpha, rounded, at most 255.
fn straight(colour: u8, alpha: u8) -> u8 {
    ((u32::from(colour) * 255 + u32::from(alpha) / 2) / u32::from(alpha)).min(255) as u8
}

/// The file name of an ICC profile in a recording folder, color-<first 16 hexadecimal digits of its SHA-256>.icc
/// (docs/spec/diagnostics.md).
pub(super) fn profile_name(profile: &[u8]) -> String {
    let digest = Sha256::digest(profile);
    let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("color-{}.icc", &hex[..16])
}

/// Encodes the picture as a PNG with 8 bits per sample, RGB when every pixel is opaque and RGBA otherwise, with straight alpha, that
/// names its colour space by the ICC profile in an iCCP chunk, which png writes after the header.
pub(super) fn still_png(still: &StillImage, profile: &[u8]) -> Result<Vec<u8>, String> {
    if profile.is_empty() {
        return Err("the PNG of the still has no colour profile".to_string());
    }
    let (pixels, _) = still.pixels.as_chunks::<4>();
    let opaque = pixels.iter().all(|pixel| pixel[3] == 255);
    let mut samples = Vec::with_capacity(still.width * still.height * if opaque { 3 } else { 4 });
    for pixel in pixels {
        let (blue, green, red, alpha) = (pixel[0], pixel[1], pixel[2], pixel[3]);
        if opaque {
            samples.extend_from_slice(&[red, green, blue]);
        } else if alpha == 0 {
            samples.extend_from_slice(&[0, 0, 0, 0]);
        } else {
            samples.extend_from_slice(&[
                straight(red, alpha),
                straight(green, alpha),
                straight(blue, alpha),
                alpha,
            ]);
        }
    }
    let mut info = png::Info::with_size(still.width as u32, still.height as u32);
    info.color_type = if opaque {
        png::ColorType::Rgb
    } else {
        png::ColorType::Rgba
    };
    info.bit_depth = png::BitDepth::Eight;
    info.icc_profile = Some(Cow::Borrowed(profile));
    let mut data = Vec::new();
    let encoder = png::Encoder::with_info(&mut data, info)
        .map_err(|e| format!("the PNG of the still was not encoded: {e}"))?;
    let mut writer = encoder
        .write_header()
        .map_err(|e| format!("the PNG of the still was not encoded: {e}"))?;
    writer
        .write_image_data(&samples)
        .map_err(|e| format!("the PNG of the still was not encoded: {e}"))?;
    writer
        .finish()
        .map_err(|e| format!("the PNG of the still was not encoded: {e}"))?;
    Ok(data)
}

#[cfg(test)]
#[path = "capture_frame_test.rs"]
pub(super) mod tests;

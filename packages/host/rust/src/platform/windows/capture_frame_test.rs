use super::*;

use std::io::Cursor;

/// A picture of width × height pixels that all hold the premultiplied BGRA pixel.
fn filled_image(width: usize, height: usize, pixel: [u8; 4]) -> StillImage {
    StillImage {
        width,
        height,
        pixels: pixel.repeat(width * height),
    }
}

/// The premultiplied BGRA pixel of still at (x, y).
fn pixel_of(still: &StillImage, x: usize, y: usize) -> [u8; 4] {
    let at = (y * still.width + x) * 4;
    still.pixels[at..at + 4].try_into().expect("four bytes")
}

/// Decodes a PNG and returns its samples, its colour type and the ICC profile that it names.
fn decode_png(data: &[u8]) -> (Vec<u8>, png::ColorType, Option<Vec<u8>>) {
    let mut reader = png::Decoder::new(Cursor::new(data))
        .read_info()
        .expect("the PNG has a header");
    let profile = reader
        .info()
        .icc_profile
        .as_ref()
        .map(|profile| profile.to_vec());
    let mut samples = vec![0; reader.output_buffer_size().expect("the PNG has a size")];
    let frame = reader.next_frame(&mut samples).expect("the PNG has pixels");
    samples.truncate(frame.buffer_size());
    (samples, frame.color_type, profile)
}

// A window in front covers the window behind it, a translucent pixel is drawn over the pixel behind it, and a pixel of the
// rectangle that no window covers is transparent.
// contract: platform.windows.capture.still-composes-windows-front-to-back
#[test]
fn a_still_draws_its_windows_from_the_back_to_the_front() {
    let area = RECT {
        left: 100,
        top: 50,
        right: 110,
        bottom: 60,
    };
    let back = StillLayer {
        x: 100,
        y: 50,
        image: filled_image(6, 6, [0, 0, 255, 255]),
    };
    let front = StillLayer {
        x: 103,
        y: 53,
        image: filled_image(6, 6, [255, 0, 0, 255]),
    };
    let half = StillLayer {
        x: 100,
        y: 50,
        image: filled_image(2, 2, [0, 128, 0, 128]),
    };
    let still = compose_still(&area, &[half, front, back]);
    for (x, y, want) in [
        (2, 2, [0, 0, 255, 255]),
        (4, 4, [255, 0, 0, 255]),
        (8, 8, [255, 0, 0, 255]),
        (0, 0, [0, 128, 127, 255]),
        (9, 0, [0, 0, 0, 0]),
    ] {
        assert_eq!(pixel_of(&still, x, y), want, "the pixel at {x}, {y}");
    }
}

// The PNG holds the colours of the still with straight alpha and names its colour space by the profile in an iCCP chunk after its
// header; a still without a profile has no PNG.
// contract: platform.windows.capture.still-png-names-its-profile
#[test]
fn the_still_png_holds_the_pixels_and_the_profile() {
    let mut still = filled_image(2, 1, [0, 0, 255, 255]);
    still.pixels[4..8].copy_from_slice(&[0, 64, 0, 128]);
    let profile = b"an ICC profile of a display";
    let data = still_png(&still, profile).expect("the PNG is encoded");
    assert_eq!(&data[12..16], b"IHDR");
    assert_eq!(&data[37..41], b"iCCP", "the iCCP chunk follows the header");
    let (samples, colour, named) = decode_png(&data);
    assert_eq!(colour, png::ColorType::Rgba);
    assert_eq!(samples, [255, 0, 0, 255, 0, 128, 0, 128]);
    assert_eq!(named.as_deref(), Some(&profile[..]));
    assert!(still_png(&still, b"").is_err());
}

// contract: platform.windows.capture.still-png-names-its-profile
#[test]
fn the_profile_file_is_named_by_its_digest() {
    let name = profile_name(b"an ICC profile of a display");
    assert_eq!(name.len(), "color-".len() + 16 + ".icc".len(), "{name}");
    assert!(
        name.starts_with("color-") && name.ends_with(".icc"),
        "{name}"
    );
    assert!(
        name[6..22]
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()),
        "{name}"
    );
    assert_ne!(profile_name(b"another profile"), name);
}

/// A frame file as the reader of recordings reads it (packages/window-check): its size, its row stride, its eight header values and
/// its pixels.
pub(crate) struct DecodedFrame {
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) stride: usize,
    pub(crate) values: [f64; 8],
    pub(crate) pixels: Vec<u8>,
}

/// Reads a frame file as the reader of recordings does: an 88-byte header with the marker LZ4S at byte 76, exactly the declared
/// count of compressed bytes after it, one LZ4 block that restores stride × height bytes, and the CRC-32 of those bytes.
pub(crate) fn read_frame(data: &[u8]) -> Result<DecodedFrame, String> {
    if data.len() < FRAME_ENCODED_HEADER_BYTES {
        return Err(format!(
            "the frame has {} bytes, fewer than its header",
            data.len()
        ));
    }
    if &data[76..80] != b"LZ4S" {
        return Err(format!("the frame has the marker {:?}", &data[76..80]));
    }
    let word = |at: usize| u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]);
    let (width, height, stride) = (word(0) as usize, word(4) as usize, word(8) as usize);
    let mut values = [0.0; 8];
    for (index, value) in values.iter_mut().enumerate() {
        let mut bytes = [0u8; 8];
        bytes.copy_from_slice(&data[12 + index * 8..20 + index * 8]);
        *value = f64::from_le_bytes(bytes);
    }
    let (count, checksum) = (word(80) as usize, word(84));
    if data.len() != FRAME_ENCODED_HEADER_BYTES + count {
        return Err(format!(
            "the frame has {} bytes after its header, not the declared {count}",
            data.len() - FRAME_ENCODED_HEADER_BYTES
        ));
    }
    let mut pixels = vec![0; stride * height];
    let restored = lz4_flex::block::decompress_into(&data[88..], &mut pixels)
        .map_err(|e| format!("the block was not restored: {e}"))?;
    if restored != pixels.len() {
        return Err(format!(
            "the block restored {restored} of {} bytes",
            pixels.len()
        ));
    }
    if crc32fast::hash(&pixels) != checksum {
        return Err(format!(
            "the pixels do not match the checksum {checksum:#x}"
        ));
    }
    Ok(DecodedFrame {
        width,
        height,
        stride,
        values,
        pixels,
    })
}

// The plan of a recording takes the gap and one length with the messages of the native start.
// contract: platform.windows.capture.recording-plans-its-stills
#[test]
fn the_recording_plan_takes_the_gap_and_one_length() {
    for (gap, seconds, frames, want) in [
        (20.0, 0.0, 5, Ok(5)),
        (10.0, 1.0, 0, Ok(100)),
        (3.0, 0.01, 0, Ok(4)),
        (
            0.5,
            0.0,
            5,
            Err("gap must be a number of milliseconds from 1 to 1000"),
        ),
        (
            f64::NAN,
            0.0,
            5,
            Err("gap must be a number of milliseconds from 1 to 1000"),
        ),
        (10.0, 1.0, 5, Err("give seconds or frames, not both")),
        (10.0, 0.0, 0, Err("a recording needs seconds or frames")),
        (
            10.0,
            601.0,
            0,
            Err("seconds must be above 0 and at most 600"),
        ),
        (
            10.0,
            0.0,
            4097,
            Err("frames must be an integer from 1 to 4096"),
        ),
        (
            1.0,
            5.0,
            0,
            Err("the recording plans 5000 stills, more than 4096"),
        ),
    ] {
        assert_eq!(
            still_plan(gap, seconds, frames),
            want.map_err(str::to_string),
            "plan {gap} {seconds} {frames}"
        );
    }
}

// A frame file holds the header of the native frames and an LZ4 block that the reader of recordings restores to the pixels.
// contract: platform.windows.capture.recording-frame-is-the-native-format
#[test]
fn a_frame_file_is_read_as_the_native_frames() {
    let mut still = filled_image(3, 2, [1, 2, 3, 255]);
    still.pixels[4..8].copy_from_slice(&[9, 8, 7, 128]);
    let data = encode_frame(&still, 1.5, 2_000_000, 3_500_000).expect("the frame is encoded");
    let frame = read_frame(&data).expect("the frame is read");
    assert_eq!((frame.width, frame.height, frame.stride), (3, 2, 12));
    assert_eq!(frame.values, [0.0, 0.0, 2.0, 2.0 / 1.5, 1.0, 1.5, 2.0, 3.5]);
    assert_eq!(frame.pixels, still.pixels);
    let mut broken = data.clone();
    broken[84] = broken[84].wrapping_add(1);
    assert!(
        read_frame(&broken).is_err(),
        "a frame with a wrong checksum was read"
    );
}

// stills.jsonl has one row per planned still with the times as decimal strings of nanoseconds, and the counts follow the rows.
// contract: platform.windows.capture.recording-records-its-stills
#[test]
fn the_still_rows_and_the_counts_of_a_recording() {
    let profile = Some("color-0123456789abcdef.icc".to_string());
    let rows = [
        StillRow {
            outcome: Outcome::Written,
            requested: 1_000_000,
            completed: 1_500_000,
            profile: profile.clone(),
            windows: Some(vec![7, 9]),
            stages: [1_600_000, 1_700_000, 1_800_000, 1_900_000, 2_000_000],
            ..StillRow::default()
        },
        StillRow {
            outcome: Outcome::Failed,
            requested: 32_000_000,
            failure: Some("window 7 is not on screen".to_string()),
            windows: Some(Vec::new()),
            ..StillRow::default()
        },
        StillRow {
            outcome: Outcome::Written,
            requested: 41_000_000,
            completed: 41_200_000,
            profile,
            windows: Some(vec![7]),
            ..StillRow::default()
        },
        StillRow::default(),
    ];
    let data = stills_jsonl(&rows, 1_000_000, 10.0).expect("the rows are encoded");
    let lines: Vec<Value> = String::from_utf8(data)
        .expect("text")
        .lines()
        .map(|line| serde_json::from_str(line).expect("a row"))
        .collect();
    assert_eq!(lines.len(), 4);
    for (name, want) in [
        ("index", json!(0)),
        ("planned", json!("1000000")),
        ("requested", json!("1000000")),
        ("completed", json!("1500000")),
        ("outcome", json!("written")),
        ("error", Value::Null),
        ("frame", json!("frame-0000.bgra")),
        ("windows", json!([7, 9])),
        ("colorSpace", Value::Null),
        ("colorProfile", json!("color-0123456789abcdef.icc")),
        ("requestedGap", json!(10.0)),
        ("machTimebaseNumerator", json!(1)),
        ("machTimebaseDenominator", json!(1)),
        ("writerCompleteTime", json!("2000000")),
    ] {
        assert_eq!(lines[0][name], want, "row 0 {name}");
    }
    assert_eq!(lines[1]["error"], json!("window 7 is not on screen"));
    assert_eq!(lines[1]["frame"], Value::Null);
    assert_eq!(lines[1]["completed"], Value::Null);
    assert_eq!(lines[3]["requested"], Value::Null);
    assert_eq!(lines[3]["windows"], Value::Null);
    assert_eq!(lines[3]["outcome"], json!("not-requested"));
    assert_eq!(lines[3]["planned"], json!("31000000"));
    // Still 1 is requested 21 ms after its plan of 11 ms, more than one gap of 10 ms; stills 1 and 3 have no frame.
    assert_eq!(recording_counts(&rows, 1_000_000, 10.0), (2, 2, 40.0));
}

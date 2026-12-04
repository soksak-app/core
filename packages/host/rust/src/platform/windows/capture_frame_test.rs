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

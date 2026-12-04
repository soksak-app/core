//! The images of the stills of Windows without a call of the system: the composition of the windows of a still into one image and
//! the PNG of a still with the ICC profile of its display (capture.rs).

use std::borrow::Cow;

use ::windows::Win32::Foundation::RECT;
use sha2::{Digest, Sha256};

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
mod tests;

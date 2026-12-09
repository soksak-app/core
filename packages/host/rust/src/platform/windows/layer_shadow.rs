//! The shadow of the host of a layer (docs/spec/native-surfaces.md#surface-host-container): the shadow of the frame of a layer of canvas
//! 9 of Main.dc.html, 0 14px 40px rgba(20, 24, 40, 0.28), which the shadow host of a host of layer 20 draws. It is pure arithmetic, so it
//! builds and is tested on every platform, and the Go host computes the same pixels (docs/spec/cases/layer-shadow.json).

/// The radius of the corners of the host of a layer, and the reach of its shadow around the host, in device-independent pixels: the
/// blur of 40 moved down by the offset of 14.
pub(crate) const CORNER: f64 = 10.0;
pub(crate) const SIDE: f64 = 40.0;
pub(crate) const TOP: f64 = 26.0;
pub(crate) const BOTTOM: f64 = 54.0;
const OFFSET: f64 = 14.0;
const BLUR: f64 = 40.0;
const OPACITY: f64 = 0.28;

/// The complementary error function by the rational approximation 7.1.26 of Abramowitz and Stegun, whose error stays below 1.5e-7, far
/// below one step of an 8-bit alpha. The Go host uses the same approximation, so both draw the same bytes.
fn erfc(x: f64) -> f64 {
    let z = x.abs();
    let t = 1.0 / (1.0 + 0.327_591_1 * z);
    let poly = t
        * (0.254_829_592
            + t * (-0.284_496_736
                + t * (1.421_413_741 + t * (-1.453_152_027 + t * 1.061_405_429))));
    let tail = poly * (-z * z).exp();
    if x >= 0.0 { tail } else { 2.0 - tail }
}

/// The premultiplied B, G, R, A pixels of a shadow of width × height pixels at scale, top row first: the shadow of the rounded
/// rectangle that lies inside it at the reach of the shadow, moved down by the offset, blurred as CSS blurs a shadow, by a Gaussian of
/// half the blur as its deviation.
pub(crate) fn shadow_pixels(width: i32, height: i32, scale: f64) -> Vec<u32> {
    let mut pixels = Vec::with_capacity(width.max(0) as usize * height.max(0) as usize);
    let (left, top) = (SIDE * scale, (TOP + OFFSET) * scale);
    let (right, bottom) = (
        f64::from(width) - SIDE * scale,
        f64::from(height) - (BOTTOM - OFFSET) * scale,
    );
    let (radius, deviation) = (CORNER * scale, BLUR / 2.0 * scale);
    let channel = |value: u32, alpha: u32| (value * alpha + 127) / 255;
    for y in 0..height {
        for x in 0..width {
            // The signed distance of the centre of the pixel to the rounded rectangle, negative inside it.
            let (px, py) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
            let across = (left + radius - px).max(px - (right - radius));
            let down = (top + radius - py).max(py - (bottom - radius));
            let distance =
                across.max(0.0).hypot(down.max(0.0)) + across.max(down).min(0.0) - radius;
            let coverage = 0.5 * erfc(distance / (deviation * std::f64::consts::SQRT_2));
            let alpha = (OPACITY * coverage * 255.0).round() as u32;
            pixels.push(
                alpha << 24
                    | channel(20, alpha) << 16
                    | channel(24, alpha) << 8
                    | channel(40, alpha),
            );
        }
    }
    pixels
}

#[cfg(test)]
#[path = "layer_shadow_test.rs"]
mod tests;

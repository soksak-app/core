//! The text of a number in the messages and paths of the layout, in the form that the specification writes it.

/// The shortest text that reads back as `value`, without a fraction for a whole number, as a JSON number is written;
/// a value that is not finite is written as JavaScript writes it.
pub fn text(value: f64) -> String {
    if value.is_nan() {
        return "NaN".to_string();
    }
    if value.is_infinite() {
        return if value > 0.0 { "Infinity" } else { "-Infinity" }.to_string();
    }
    if value == 0.0 {
        return "0".to_string();
    }
    if value.fract() == 0.0 && value.abs() < 1e21 {
        return format!("{value:.0}");
    }
    format!("{value}")
}

/// `value` with `places` digits after the point. A value that lies exactly halfway between two texts takes the one
/// farther from zero, and a negative value keeps its sign, as the path text of an outline states it; Rust formatting
/// takes the even text at an exact half, so this function decides that case itself.
pub fn fixed(value: f64, places: usize) -> String {
    if value < 0.0 {
        return format!("-{}", fixed(-value, places));
    }
    if exactly_half(value, places) {
        let scale = 10f64.powi(places as i32);
        let up = ((value * scale).floor() + 1.0) / scale;
        return format!("{up:.places$}");
    }
    format!("{value:.places$}")
}

/// Whether `value` lies exactly halfway between two texts of `places` digits. The exact decimal expansion of the
/// binary value decides it: a value whose expansion lies below the half rounds down.
fn exactly_half(value: f64, places: usize) -> bool {
    let long = format!("{value:.1100}");
    let Some(point) = long.find('.') else {
        return false;
    };
    let tail = &long[point + 1 + places..];
    tail.starts_with('5') && tail[1..].bytes().all(|digit| digit == b'0')
}

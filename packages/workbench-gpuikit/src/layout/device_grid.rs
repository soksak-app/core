//! Sizes on the device pixel grid of a window ([example model](../../../../docs/spec/example-model.md)).

/// `size` moved to the nearest device pixel of `ratio`; a size halfway between two pixels takes the larger.
pub fn on_device_grid(size: f64, ratio: f64) -> Result<f64, String> {
    if !size.is_finite() || size < 0.0 || !ratio.is_finite() || ratio <= 0.0 {
        return Err("invalid sidebar size or device pixel ratio".into());
    }
    Ok((size * ratio + 0.5).floor() / ratio)
}

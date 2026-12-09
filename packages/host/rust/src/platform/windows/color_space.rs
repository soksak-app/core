//! The color space of a window for `diagnostics.native.window-color-space` (docs/spec/endpoint.md): the ICC profile that Windows
//! associates with the display of the monitor that holds most of the window, named by the description of its desc tag and fingerprinted
//! by the SHA-256 of the profile.

#[cfg(test)]
#[path = "color_space_test.rs"]
mod tests;

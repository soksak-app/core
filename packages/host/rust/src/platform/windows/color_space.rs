//! The color space of a window for `diagnostics.native.window-color-space` (docs/spec/endpoint.md): the ICC profile that Windows
//! associates with the display of the monitor that holds most of the window, named by the description of its desc tag and fingerprinted
//! by the SHA-256 of the profile.

use sha2::{Digest, Sha256};

use super::super::Handle;
use super::capture::display_profile;

/// Reads the big-endian u32 at offset of bytes, or names what is cut.
fn word(bytes: &[u8], offset: usize, what: &str) -> Result<u32, String> {
    bytes
        .get(offset..offset + 4)
        .map(|field| u32::from_be_bytes([field[0], field[1], field[2], field[3]]))
        .ok_or_else(|| format!("the ICC profile is cut in {what}"))
}

/// The description of an ICC profile: the text of its desc tag, a textDescriptionType (ICC.1:2001-04) or the first record of a
/// multiLocalizedUnicodeType (ICC.1:2004-10). A profile without a readable, nonempty description is an error.
pub(super) fn profile_description(bytes: &[u8]) -> Result<String, String> {
    let count = word(bytes, 128, "its tag count")? as usize;
    let entry = (0..count)
        .map(|index| 132 + index * 12)
        .find(|entry| bytes.get(*entry..entry + 4) == Some(b"desc".as_slice()))
        .ok_or("the ICC profile has no desc tag")?;
    let offset = word(bytes, entry + 4, "the desc tag")?;
    let size = word(bytes, entry + 8, "the desc tag")?;
    let tag = bytes
        .get(offset as usize..offset as usize + size as usize)
        .ok_or("the ICC profile is cut in its desc tag")?;
    let text = match tag.get(..4) {
        Some(b"desc") => {
            let length = word(tag, 8, "its text description")? as usize;
            let ascii = tag
                .get(12..12 + length)
                .ok_or("the ICC profile is cut in its text description")?;
            String::from_utf8_lossy(ascii)
                .trim_end_matches('\0')
                .to_string()
        }
        Some(b"mluc") => {
            if word(tag, 8, "its localized description")? == 0 {
                return Err("the localized description of the ICC profile has no record".into());
            }
            let length = word(tag, 20, "its localized description")? as usize;
            let start = word(tag, 24, "its localized description")? as usize;
            let units: Vec<u16> = tag
                .get(start..start + length)
                .ok_or("the ICC profile is cut in its localized description")?
                .chunks_exact(2)
                .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
                .collect();
            String::from_utf16_lossy(&units)
                .trim_end_matches('\0')
                .to_string()
        }
        _ => return Err("the desc tag of the ICC profile is neither desc nor mluc".into()),
    };
    if text.is_empty() {
        return Err("the description of the ICC profile is empty".into());
    }
    Ok(text)
}

/// The color space of window as `{name, iccSHA256}`: the description and the lowercase SHA-256 of the ICC profile of its display.
pub fn window_color_space(window: Handle) -> Result<serde_json::Value, String> {
    let profile = display_profile(window)?;
    let name = profile_description(&profile)?;
    let digest: String = Sha256::digest(&profile)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    Ok(serde_json::json!({"name": name, "iccSHA256": digest}))
}

#[cfg(test)]
#[path = "color_space_test.rs"]
mod tests;

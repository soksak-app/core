//! The clipboard of the Windows module (clipboard.rs). The clipboard is the clipboard of the person, which a test does not change, so
//! the test judges the conversions of the bytes of each format and the refusals before the system.

use super::*;

/// A DROPFILES that lists paths, of wide characters when wide.
fn drop_files(wide: bool, paths: &[&str]) -> Vec<u8> {
    let mut data = vec![0u8; DROP_FILES_HEADER];
    data[0..4].copy_from_slice(&(DROP_FILES_HEADER as u32).to_le_bytes());
    if wide {
        data[16..20].copy_from_slice(&1u32.to_le_bytes());
    }
    for path in paths.iter().chain([&""]) {
        for unit in path.encode_utf16().chain([0]) {
            data.extend(unit.to_le_bytes());
        }
    }
    data
}

// A read of text is CF_UNICODETEXT up to its first NUL, of png the registered PNG up to 16 MiB and of fileURLs the paths of
// CF_HDROP as file URLs; a file list without wide characters and a larger PNG are refused, and a write of text puts CF_UNICODETEXT
// and refuses a text with a NUL character before the system.
// contract: platform.windows.clipboard-reads-the-formats-of-the-system
#[test]
fn the_clipboard_converts_the_formats_of_the_system() {
    let mut units: Vec<u16> = "copied ✓ 😀".encode_utf16().collect();
    units.extend([0, u16::from(b'x')]);
    assert_eq!(clipboard_text(&units), "copied ✓ 😀");
    let unended: Vec<u16> = "no end".encode_utf16().collect();
    assert_eq!(clipboard_text(&unended), "no end");
    assert_eq!(
        text_units("written"),
        Ok("written".encode_utf16().chain([0]).collect::<Vec<_>>())
    );
    assert_eq!(
        text_units("a\0b"),
        Err("clipboard text holds a NUL character".into())
    );
    assert_eq!(
        write_text("a\0b"),
        Err("clipboard text holds a NUL character".into())
    );
    let png = vec![0x89, b'P', b'N', b'G'];
    assert_eq!(clipboard_png(png.clone()), Ok(png));
    assert_eq!(
        clipboard_png(vec![0; PNG_LIMIT + 1]),
        Err("clipboard PNG exceeds 16 MiB".into())
    );

    let folder = std::env::temp_dir().join(format!("clipboard-test-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("a b é#.txt");
    std::fs::write(&file, b"").unwrap();
    let urls = drop_file_urls(&drop_files(
        true,
        &[file.to_str().unwrap(), folder.to_str().unwrap()],
    ));
    let file_want = file_url(&file).unwrap();
    let folder_want = file_url(&folder).unwrap();
    assert!(file_want.ends_with("/a%20b%20%C3%A9%23.txt"), "{file_want}");
    assert!(folder_want.ends_with('/'), "{folder_want}");
    assert_eq!(urls, Ok(vec![file_want, folder_want]));
    assert_eq!(drop_file_urls(&drop_files(true, &[])), Ok(vec![]));
    let missing = folder.join("missing");
    assert!(drop_file_urls(&drop_files(true, &[missing.to_str().unwrap()])).is_err());
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(
        drop_file_urls(&drop_files(false, &["C:\\a"])),
        Err("the file list of the clipboard does not hold wide characters".into())
    );
    let unended = drop_files(true, &["C:\\a"]);
    assert_eq!(
        drop_file_urls(&unended[..unended.len() - 4]),
        Err("the file list of the clipboard has no end".into())
    );
    assert_eq!(
        drop_file_urls(&[0; 8]),
        Err("the file list of the clipboard is shorter than its header".into())
    );
    assert_eq!(read("rtf"), Err("unsupported clipboard type rtf".into()));
}

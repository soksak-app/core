use super::application::{
    bundle_version, copy_bundle, executable_bundle, extract_bundle, is_bundle,
};
use std::path::{Path, PathBuf};

/// Writes an application folder with the version file text, an executable and a page, and returns the folder.
fn application_folder(root: &Path, text: &str) -> PathBuf {
    let folder = root.join("soksak");
    std::fs::create_dir_all(folder.join("frontend")).unwrap();
    for (name, body) in [
        ("version", text),
        ("sok-tauriv2.exe", "program"),
        ("frontend\\index.html", "page"),
    ] {
        std::fs::write(folder.join(name), body).unwrap();
    }
    folder
}

// contract: sok.windows.application-folder-holds-the-version-file
#[test]
fn a_windows_application_is_a_folder_with_the_version_file() {
    let root = tempfile::tempdir().unwrap();
    let folder = application_folder(root.path(), "0.0.9\n");
    for (path, want) in [
        (folder.clone(), true),
        (root.path().to_path_buf(), false),
        (folder.join("missing"), false),
        (folder.join("version"), false),
    ] {
        assert_eq!(is_bundle(&path), Ok(want), "{}", path.display());
    }
    assert_eq!(
        executable_bundle(&folder.join("sok-tauriv2.exe")),
        Ok(Some(folder.clone()))
    );
    assert_eq!(
        executable_bundle(&folder.join("frontend").join("sok-tauriv2.exe")),
        Ok(None)
    );
    assert_eq!(bundle_version(&folder), Ok("0.0.9".to_string()));
    for (index, text) in ["0.0.9", "0.0.9\n\n", "0.0.9\r\n", "\n"]
        .into_iter()
        .enumerate()
    {
        let wrong = application_folder(&root.path().join(index.to_string()), text);
        let error = bundle_version(&wrong).unwrap_err();
        assert!(
            error.contains("the version file must hold the version and one newline"),
            "the version file {text:?} gave {error}"
        );
    }
}

/// An entry of a test release: its name, its content, its creator (the upper byte of "version made by"), its external
/// attributes and its flags.
struct Entry {
    name: Vec<u8>,
    body: &'static [u8],
    creator: u8,
    attributes: u32,
    flags: u16,
}

/// An entry that a Windows creator stored, with a UTF-8 name.
fn entry(name: &str, body: &'static [u8]) -> Entry {
    Entry {
        name: name.as_bytes().to_vec(),
        body,
        creator: 0,
        attributes: 0,
        flags: 0x800,
    }
}

/// Writes a zip of the stored entries into root and returns its path. The test writes the headers itself, so an entry holds
/// exactly the creator, the attributes and the flags that a check names (APPNOTE.TXT 4.3.7, 4.3.12 and 4.3.16).
fn write_release(root: &Path, entries: &[Entry]) -> PathBuf {
    let mut data = Vec::new();
    let mut central = Vec::new();
    for entry in entries {
        let offset = data.len() as u32;
        let mut crc = flate2::Crc::new();
        crc.update(entry.body);
        let (crc, size) = (crc.sum(), entry.body.len() as u32);
        data.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        data.extend_from_slice(&20u16.to_le_bytes());
        data.extend_from_slice(&entry.flags.to_le_bytes());
        data.extend_from_slice(&0u16.to_le_bytes()); // stored
        data.extend_from_slice(&0u32.to_le_bytes()); // time and date
        data.extend_from_slice(&crc.to_le_bytes());
        data.extend_from_slice(&size.to_le_bytes());
        data.extend_from_slice(&size.to_le_bytes());
        data.extend_from_slice(&(entry.name.len() as u16).to_le_bytes());
        data.extend_from_slice(&0u16.to_le_bytes());
        data.extend_from_slice(&entry.name);
        data.extend_from_slice(entry.body);
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&u16::from_le_bytes([20, entry.creator]).to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&entry.flags.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&(entry.name.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // extra
        central.extend_from_slice(&0u16.to_le_bytes()); // comment
        central.extend_from_slice(&0u16.to_le_bytes()); // disk
        central.extend_from_slice(&0u16.to_le_bytes()); // internal attributes
        central.extend_from_slice(&entry.attributes.to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(&entry.name);
    }
    let start = data.len() as u32;
    data.extend_from_slice(&central);
    data.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    data.extend_from_slice(&0u16.to_le_bytes());
    data.extend_from_slice(&0u16.to_le_bytes());
    data.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    data.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    data.extend_from_slice(&(central.len() as u32).to_le_bytes());
    data.extend_from_slice(&start.to_le_bytes());
    data.extend_from_slice(&0u16.to_le_bytes());
    let path = root.join("release.zip");
    std::fs::write(&path, data).unwrap();
    path
}

// contract: sok.windows.release-extraction-accepts-only-files-and-folders
#[test]
fn the_windows_release_extraction_accepts_only_files_and_folders() {
    let root = tempfile::tempdir().unwrap();
    let release = write_release(
        root.path(),
        &[
            entry("soksak/", b""),
            entry("soksak/version", b"0.0.9\n"),
            entry("soksak/frontend/index.html", b"page"),
        ],
    );
    let folder = root.path().join("extracted");
    std::fs::create_dir(&folder).unwrap();
    extract_bundle(&release, &folder).unwrap();
    for (name, want) in [("version", "0.0.9\n"), ("frontend\\index.html", "page")] {
        assert_eq!(
            std::fs::read_to_string(folder.join("soksak").join(name)).unwrap(),
            want,
            "{name}"
        );
    }
    let link = Entry {
        creator: 3,
        attributes: (0o120777 << 16),
        ..entry("soksak/link", b"version")
    };
    let reparse = Entry {
        attributes: 0x400,
        ..entry("soksak/point", b"")
    };
    let encrypted = Entry {
        flags: 0x800 | 0x1,
        ..entry("soksak/secret", b"")
    };
    let ansi = Entry {
        flags: 0,
        ..entry("soksak/é", b"")
    };
    let cases = [
        (
            entry("/soksak/version", b""),
            "release entry /soksak/version leaves the folder",
        ),
        (
            entry("soksak/../version", b""),
            "release entry soksak/../version leaves the folder",
        ),
        (
            entry("soksak\\version", b""),
            "release entry soksak\\version leaves the folder",
        ),
        (
            entry("C:soksak/version", b""),
            "release entry C:soksak/version leaves the folder",
        ),
        (
            entry("soksak/version:stream", b""),
            "release entry soksak/version:stream leaves the folder",
        ),
        (
            link,
            "release entry soksak/link is neither a regular file nor a folder",
        ),
        (
            reparse,
            "release entry soksak/point is neither a regular file nor a folder",
        ),
        (encrypted, "release entry soksak/secret is encrypted"),
        (
            ansi,
            "release entry soksak/é is named outside ASCII without the UTF-8 flag",
        ),
    ];
    for (index, (entry, want)) in cases.into_iter().enumerate() {
        let case = root.path().join(format!("case-{index}"));
        std::fs::create_dir(&case).unwrap();
        let release = write_release(&case, &[entry]);
        let target = case.join("extracted");
        std::fs::create_dir(&target).unwrap();
        assert_eq!(
            extract_bundle(&release, &target),
            Err(want.to_string()),
            "case {index}"
        );
    }
}

// contract: sok.windows.application-copy-copies-the-folder
#[test]
fn the_windows_application_copy_copies_the_folder() {
    let root = tempfile::tempdir().unwrap();
    let source = application_folder(root.path(), "0.0.9\n");
    let destination = root.path().join("soksak.new");
    copy_bundle(&source, &destination).unwrap();
    for (name, want) in [
        ("version", "0.0.9\n"),
        ("sok-tauriv2.exe", "program"),
        ("frontend\\index.html", "page"),
    ] {
        assert_eq!(
            std::fs::read_to_string(destination.join(name)).unwrap(),
            want,
            "{name}"
        );
    }
    let error = copy_bundle(&source, &destination).unwrap_err();
    assert!(
        error.starts_with(&destination.display().to_string()),
        "a copy to a destination that exists gave {error}"
    );
}

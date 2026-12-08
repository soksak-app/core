use super::super::private_files::{create_private_directories, create_private_file};
use super::*;

// contract: platform.windows.file-mode.access-list-mapping
#[test]
fn the_bits_map_to_the_rights_of_the_access_list() {
    assert_eq!(mask_bits(0x1f01ff, true), 0o7);
    assert_eq!(mask_bits(0x1f01ff, false), 0o6);
    assert_eq!(mask_bits(0x8000_0000, true), 0o4);
    assert_eq!(rights(0o7), "FA");
    assert_eq!(rights(0o6), "FRFWSD");
    assert_eq!(rights(0o5), "FRFX");
    assert_eq!(
        mode_access("S-1-5-21-1", 0o755, false),
        "D:P(A;;FA;;;S-1-5-21-1)(A;;FRFX;;;WD)"
    );
    assert_eq!(
        mode_access("S-1-5-21-1", 0o700, true),
        "D:P(A;OICI;FA;;;S-1-5-21-1)"
    );
}

// contract: platform.windows.file-mode.access-list-mapping
#[test]
fn a_private_file_reads_0600_and_a_private_directory_0700() {
    let folder = tempfile::tempdir().expect("folder");
    let directory = folder.path().join("private");
    create_private_directories(&directory).expect("directory");
    let file = directory.join("state.json");
    create_private_file(&file).expect("file");
    assert_eq!(file_mode(&directory), Ok(0o700));
    assert_eq!(file_mode(&file), Ok(0o600));
}

// contract: platform.windows.file-mode.access-list-mapping
#[test]
fn a_written_mode_reads_back_with_its_bits() {
    let folder = tempfile::tempdir().expect("folder");
    let program = folder.path().join("tool.exe");
    let script = folder.path().join("tool");
    std::fs::write(&program, "").expect("program");
    std::fs::write(&script, "").expect("script");
    for (path, mode, want) in [
        (&program, 0o755, 0o755),
        (&program, 0o644, 0o644),
        (&program, 0o700, 0o700),
        (&program, 0o750, 0o700),
        (&script, 0o755, 0o644),
        (&script, 0o600, 0o600),
    ] {
        set_file_mode(path, mode).expect("set");
        assert_eq!(file_mode(path), Ok(want), "{} {mode:o}", path.display());
    }
    let directory = folder.path().join("home");
    std::fs::create_dir(&directory).expect("directory");
    set_file_mode(&directory, 0o700).expect("set");
    assert_eq!(file_mode(&directory), Ok(0o700));
    set_file_mode(&program, 0o644).expect("set");
}

// contract: platform.windows.file-mode.access-list-mapping
#[test]
fn a_missing_file_has_no_mode() {
    let folder = tempfile::tempdir().expect("folder");
    let missing = folder.path().join("missing");
    assert!(file_mode(&missing).is_err());
    assert!(set_file_mode(&missing, 0o600).is_err());
}

// The names of the environment of Windows are not case sensitive, so PATH in any letter case names the PATH, as the logon
// environment names it Path (docs/spec/sidecars.md#processes-of-a-surface).
// contract: sidecars.environment.sok-folder-first-on-path
#[test]
fn the_path_variable_is_named_in_any_letter_case() {
    for (name, want) in [
        ("PATH", true),
        ("Path", true),
        ("path", true),
        ("PATHEXT", false),
        ("", false),
    ] {
        assert_eq!(path_variable(name), want, "path_variable({name:?})");
    }
}

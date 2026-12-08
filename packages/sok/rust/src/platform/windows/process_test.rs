use std::path::Path;

use super::{program_extension, program_extensions_of};

// contract: platform.windows.file-mode.program-extensions
#[test]
fn a_program_has_an_extension_of_pathext() {
    let extensions = Some(".COM;.EXE;.BAT;.CMD;.PS1");
    for program in ["tool.exe", "tool.EXE", "run.cmd", "x.Ps1"] {
        assert!(
            program_extension(Path::new(program), extensions),
            "{program}"
        );
    }
    for other in ["tool", "tool.sh", "notes.txt", "tool.exe.txt"] {
        assert!(!program_extension(Path::new(other), extensions), "{other}");
    }
    assert!(program_extension(Path::new("tool.bat"), None));
    assert!(!program_extension(Path::new("tool.ps1"), None));
}

// contract: platform.windows.file-mode.program-extensions
#[test]
fn a_pathext_that_is_no_unicode_text_is_an_error() {
    use std::os::windows::ffi::OsStringExt;
    assert_eq!(
        program_extensions_of(Ok(".EXE;.CMD".into())),
        Ok(Some(".EXE;.CMD".to_string()))
    );
    assert_eq!(program_extensions_of(Ok(String::new())), Ok(None));
    assert_eq!(
        program_extensions_of(Err(std::env::VarError::NotPresent)),
        Ok(None)
    );
    let value = std::ffi::OsString::from_wide(&[0x2E, 0xD800]);
    let refused = program_extensions_of(Err(std::env::VarError::NotUnicode(value)))
        .expect_err("a PATHEXT that is no Unicode text was taken");
    assert!(
        refused.starts_with("PATHEXT holds no Unicode text"),
        "{refused}"
    );
}

// contract: platform.windows.sidecar.declared-executable-is-its-exe-file
#[test]
fn a_declared_executable_starts_its_exe_file() {
    use crate::platform::Platform;
    let folder = tempfile::tempdir().expect("a test folder");
    std::fs::copy(
        std::env::current_exe().expect("the test program"),
        folder.path().join("declared.exe"),
    )
    .expect("copy the test program");
    let declared = folder.path().join("declared");
    let file = super::Windows::of_the_system().program_file(&declared);
    assert_eq!(file, folder.path().join("declared.exe"));
    // The copy of this test program lists its tests and ends with exit status 0.
    let output = std::process::Command::new(&file)
        .arg("--list")
        .output()
        .unwrap_or_else(|error| panic!("start {}: {error}", file.display()));
    assert!(output.status.success(), "{output:?}");
}

// contract: platform.windows.sidecar.declared-executable-is-its-exe-file
#[test]
fn a_declared_executable_does_not_start_a_batch_file_of_its_name() {
    use crate::platform::Platform;
    let folder = tempfile::tempdir().expect("a test folder");
    std::fs::write(folder.path().join("declared.cmd"), "@echo running\r\n").expect("a batch file");
    let file = super::Windows::of_the_system().program_file(&folder.path().join("declared"));
    match std::process::Command::new(file).spawn() {
        Ok(mut child) => {
            let ended = child.kill();
            panic!(
                "the batch file started (end: {ended:?}, wait: {:?}), want no start",
                child.wait()
            );
        }
        Err(error) => assert_eq!(
            error.kind(),
            std::io::ErrorKind::NotFound,
            "the start failed with {error}, want a missing declared.exe"
        ),
    }
}

// contract: platform.windows.file-url.drive-path
#[test]
fn the_file_url_of_windows_names_a_path_on_a_drive_letter() {
    use crate::platform::Platform;
    let system = super::Windows::of_the_system();
    for (path, want) in [
        (r"C:\a b\x", "/C:/a b/x"),
        (r"d:\", "/d:/"),
        ("C:/a/x", "/C:/a/x"),
    ] {
        assert_eq!(
            system.url_path(Path::new(path)).as_deref(),
            Ok(want),
            "{path}"
        );
    }
    for (url_path, want) in [("/C:/a b/x", r"C:\a b\x"), ("/d:/", r"d:\")] {
        assert_eq!(
            system.local_path(url_path).as_deref(),
            Ok(want),
            "{url_path}"
        );
    }
    for url_path in ["/srv/a", "/C:", "/C:a", "//server/share/a", "/1:/a", "C:/a"] {
        assert_eq!(
            system.local_path(url_path),
            Err("url names no path on a drive letter".to_string()),
            "{url_path}"
        );
    }
    for path in [r"\\server\share\a", r"\\?\C:\a", "C:a", r"a\b"] {
        assert_eq!(
            system.url_path(Path::new(path)),
            Err(format!(
                "{path}: a file: URL names only a path on a drive letter"
            )),
            "{path}"
        );
    }
}

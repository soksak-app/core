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

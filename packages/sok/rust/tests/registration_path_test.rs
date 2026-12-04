//! The search of a command on the PATH of the setup environment.

use soksak_sok::platform;
use soksak_sok::registration::claude_command;
use soksak_sok::setup::Environment;

// contract: cli.path-search.program-file-names
#[test]
fn the_path_search_finds_the_program_under_its_file_names() {
    let platform = platform::current().expect("select platform");
    let names = platform.program_file_names("claude").expect("PATHEXT");
    // The last file name of the search order is found only after the others are missing: claude on Unix, claude.cmd on
    // Windows.
    let last = names.last().expect("the program claude has a file name");
    let empty = tempfile::tempdir().expect("folder");
    let folder = tempfile::tempdir().expect("folder");
    let file = folder.path().join(last);
    std::fs::write(&file, "").expect("program");
    platform.set_executable(&file, true).expect("executable");
    let path = std::env::join_paths([empty.path(), folder.path()]).expect("PATH");
    let environment = Environment {
        path: Some(path.into_string().expect("UTF-8")),
        home: None,
        claude_config_dir: None,
        variables: std::collections::BTreeMap::new(),
    };
    assert_eq!(
        claude_command(&environment),
        Ok(Some(std::fs::canonicalize(&file).expect("canonical")))
    );
    let environment = Environment {
        path: Some(empty.path().to_str().expect("UTF-8").to_string()),
        home: None,
        claude_config_dir: None,
        variables: std::collections::BTreeMap::new(),
    };
    assert_eq!(claude_command(&environment), Ok(None));
}

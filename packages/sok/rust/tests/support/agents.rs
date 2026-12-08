//! Shared parts of the tests of the agent commands of sok (docs/spec/cli.md#agents): a disposable machine whose application bundle
//! folders hold the built sok, the run of a sok with only the variables that a test sets, and the native fixture program
//! docs/spec/cases/setup/fixture.go built once and copied as the claude, codex and sudo commands.

#![allow(dead_code)]

#[path = "built_sok.rs"]
mod built_sok;

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

use serde_json::Value;

use super::folder::Folder;
use super::signal_end;

/// Whether the tests that run the command of the hook through /bin/sh run on this system (system::hook_shell). A test that does
/// not run ends at once with the reason on the standard error.
pub fn hook_shell_runs() -> bool {
    match crate::system::hook_shell() {
        Ok(()) => true,
        Err(reason) => {
            eprintln!("skipped: {reason}");
            false
        }
    }
}

/// Sets the Unix mode of the file at path, for a file that only a test that runs on Unix writes.
pub fn set_mode(path: &Path, mode: u32) {
    crate::system::set_mode(path, mode).expect("mode");
}

/// The fixture program of the external commands of the setup operations: docs/spec/cases/setup/fixture.go, found from the
/// manifest folder upwards, built once for the test process into the temporary folder of the build with the program extension of
/// the system. The program is a module of its own outside the workspace of the repository, and the build cache of go keeps a
/// repeated build short.
pub fn fixture_program() -> PathBuf {
    static PROGRAM: OnceLock<PathBuf> = OnceLock::new();
    PROGRAM
        .get_or_init(|| {
            let start = Path::new(env!("CARGO_MANIFEST_DIR"));
            let source = start
                .ancestors()
                .map(|folder| folder.join("docs/spec/cases/setup"))
                .find(|folder| folder.join("fixture.go").is_file())
                .unwrap_or_else(|| {
                    panic!(
                        "no docs/spec/cases/setup/fixture.go holds {}",
                        start.display()
                    )
                });
            let folder = Path::new(env!("CARGO_TARGET_TMPDIR"))
                .join(format!("setup-fixture-{}", std::process::id()));
            std::fs::create_dir_all(&folder).expect("fixture folder");
            let program = folder.join(format!("fixture{}", std::env::consts::EXE_SUFFIX));
            let output = Command::new("go")
                .args(["build", "-o"])
                .arg(&program)
                .arg(".")
                .current_dir(&source)
                .env("GOWORK", "off")
                .output()
                .unwrap_or_else(|error| panic!("go build of the setup fixture program: {error}"));
            assert!(
                output.status.success(),
                "go build of the setup fixture program: {}: {}",
                output.status,
                String::from_utf8_lossy(&output.stderr)
            );
            program
        })
        .clone()
}

/// A disposable machine: a home folder and application bundle folders that hold a copy of the built sok, so each is a sok of an
/// application bundle at its own path.
pub struct Machine {
    pub root: Folder,
    pub home: PathBuf,
}

impl Machine {
    pub fn new(label: &str) -> Machine {
        let root = Folder::new(label);
        let home = root.path().join("home");
        std::fs::create_dir(&home).expect("home");
        Machine { root, home }
    }

    /// Places the built sok in `<root>/<bundle>/Contents/MacOS` and returns its path with symbolic links resolved.
    pub fn bundle_sok(&self, bundle: &str) -> PathBuf {
        let folder = self.root.path().join(bundle).join("Contents/MacOS");
        self.sok_in(&folder)
    }

    /// Places a copy of the built sok in the folder (built_sok::place_built_sok) and returns its path with symbolic links resolved.
    pub fn sok_in(&self, folder: &Path) -> PathBuf {
        dunce::canonicalize(built_sok::place_built_sok(folder)).expect("canonical sok")
    }

    /// The folder of the home at the relative path name, whose parts "/" separates, created with its parents.
    pub fn folder(&self, name: &str) -> PathBuf {
        let folder = name
            .split('/')
            .fold(self.home.clone(), |path, part| path.join(part));
        std::fs::create_dir_all(&folder).expect("folder");
        folder
    }

    pub fn home_text(&self) -> String {
        self.home.display().to_string()
    }

    /// The folder `<root>/tools` with the fixture program copied under each of the names, such as `claude` and `sudo`, with the
    /// program extension of the system.
    pub fn tools(&self, names: &[&str]) -> PathBuf {
        let tools = self.root.path().join("tools");
        std::fs::create_dir_all(&tools).expect("tools");
        for name in names {
            let tool = tools.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
            std::fs::copy(fixture_program(), &tool).expect("copy fixture");
            crate::system::set_mode(&tool, 0o755).expect("mode");
        }
        tools
    }

    /// The log of the fixture program, which the variable SETUP_FIXTURE_LOG names.
    pub fn log(&self) -> PathBuf {
        self.root.path().join("fixture.log")
    }

    /// The PATH of the claude fixture and the system tools.
    pub fn claude_path(&self) -> String {
        path_of(&[
            &self.tools(&["claude"]),
            Path::new("/usr/bin"),
            Path::new("/bin"),
        ])
    }
}

/// The result of one run of sok.
pub struct Run {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

impl Run {
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.stdout)
            .unwrap_or_else(|error| panic!("{error}: {} {}", self.stdout, self.stderr))
    }
}

/// Runs the sok with only the given variables in its environment and standard input from /dev/null. With HOME, the sok also takes
/// the variables of `system::sok_environment` for that home, and the fixture program logs to `fixture.log` beside the home folder
/// of the machine.
pub fn run_sok(sok: &Path, args: &[&str], variables: &[(&str, &str)]) -> Run {
    run_command(Command::new(sok), args, variables)
}

/// Runs command, which starts a sok, with the arguments added, as `run_sok` runs the sok.
pub fn run_command(mut command: Command, args: &[&str], variables: &[(&str, &str)]) -> Run {
    command
        .args(args)
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (name, value) in variables {
        command.env(name, value);
        if *name == "HOME" {
            // The variables through which the sok finds its folders on this system, each in the home folder of the machine.
            command.envs(crate::system::sok_environment(Path::new(value)));
            let log = Path::new(value).parent().expect("root").join("fixture.log");
            command.env("SETUP_FIXTURE_LOG", log);
        }
    }
    let ended = signal_end::run(&mut command);
    Run {
        // A sok that a signal ended has no exit status; the failure names the signal, the time from the start of the process to its
        // end, the bytes that it wrote and its use, and carries the SOKSAK-SIGNAL-END line that the test runner records.
        code: ended.code(&format!("sok {args:?}")),
        stdout: String::from_utf8(ended.stdout).expect("stdout"),
        stderr: String::from_utf8(ended.stderr).expect("stderr"),
    }
}

pub fn path_of(folders: &[&Path]) -> String {
    std::env::join_paths(folders)
        .expect("PATH")
        .into_string()
        .expect("UTF-8 PATH")
}

/// The skill text that sok writes: the text that it embeds (docs/spec/cli.md#agent-sources).
pub fn skill_text() -> Vec<u8> {
    soksak_sok::agents::SKILL.as_bytes().to_vec()
}

/// The names of the files of a folder that are not the given ones, such as a temporary file that a write left.
pub fn other_files(folder: &Path, names: &[&str]) -> Vec<String> {
    std::fs::read_dir(folder)
        .expect("read folder")
        .map(|entry| {
            entry
                .expect("entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .filter(|name| !names.contains(&name.as_str()))
        .collect()
}

/// The commands that the fixture program ran, one line each.
pub fn calls(machine: &Machine) -> Vec<String> {
    match std::fs::read_to_string(machine.log()) {
        Ok(text) => text.lines().map(String::from).collect(),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(error) => panic!("fixture.log: {error}"),
    }
}

/// A registration entry of the configuration file.
pub fn entry(command: &Path) -> Value {
    serde_json::json!({"type": "stdio", "command": command.display().to_string(), "args": ["mcp"], "env": {}})
}

pub fn add_call(registered: &Path) -> String {
    format!(
        "claude mcp add --scope user soksak -- {} mcp",
        registered.display()
    )
}

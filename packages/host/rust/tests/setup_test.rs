//! Checks the setup parts in the application (docs/spec/cli.md#agents-in-the-application): the host reads the environment of
//! the person, brings the skill current at start and runs the setup operations of the setup library. The checks read the
//! environment in the form that the platform reads it: where the system holds no environment of a logon apart from a shell, the
//! real login shell /bin/zsh runs with start files in a disposable home; where it holds one (Windows), the read starts the sok
//! with a logon block of the disposable home, and a stand-in sok, the sidecar fixture program, takes the place of the start files
//! where a check needs their output, a process that they leave or their wait. The sok of the workspace is built once, and the
//! external commands are the setup fixture program (docs/spec/cases/setup/fixture.go).

use soksak_host_test_support::folder;
use soksak_host_test_support::platform::process_exit::wait_exited;
use soksak_host_test_support::records;
use soksak_host_test_support::setup as support;
use soksak_host_test_support::test_system::{self, Fifo};

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use soksak_host::platform::{self, Platform};
use soksak_host::setup::{
    InstallRequest, LoginShellProcesses, Parts, SetupStart, Setups, setup_start_of,
};

/// The login shell of the checks on a system without a logon environment: zsh reads .zprofile and .zshrc of the disposable home
/// as a login and interactive shell.
const SHELL: &str = "/bin/zsh";

/// The tests change the home and the user variables of this process, so they run one at a time.
static SERIAL: Mutex<()> = Mutex::new(());

/// The platform of the sok library, which names the program files, the variable of the home and the user variable Path.
fn sok_system() -> std::sync::Arc<dyn soksak_sok::platform::Platform + Send + Sync> {
    soksak_sok::platform::current().unwrap_or_else(|error| panic!("{error}"))
}

/// The platform of this system with the environment of the disposable home: /bin/zsh as the login shell, because the test
/// cannot change the user database, or the logon block of the home, to which a new logon appends the user variable Path, as
/// the system does.
struct SetupLogin {
    platform: &'static dyn Platform,
    held: bool,
    block: Vec<(OsString, OsString)>,
}

impl LoginShellProcesses for SetupLogin {
    fn login_shell(&self) -> Result<String, String> {
        if self.held {
            return self.platform.login_shell();
        }
        Ok(SHELL.to_string())
    }
    fn logon_environment(&self) -> Result<Option<Vec<(OsString, OsString)>>, String> {
        if !self.held {
            return self.platform.logon_environment();
        }
        let user = support::user_path();
        let mut block = self.block.clone();
        if !user.is_empty() {
            for (name, value) in &mut block {
                if name == "PATH" {
                    value.push(";");
                    value.push(&user);
                }
            }
        }
        Ok(Some(block))
    }
    fn start_process_group(
        &self,
        program: platform::ProgramStart<'_>,
    ) -> Result<platform::StartedProgram, std::io::Error> {
        self.platform.start_process_group(program)
    }
    fn end_process_group(&self, pid: u32) -> Result<(), String> {
        self.platform.end_process_group(pid)
    }
}

/// Copies the file to path and returns the canonical path of the copy, which the user of the test can run.
fn copy_to(source: &Path, path: &Path) -> PathBuf {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::copy(source, path)
        .unwrap_or_else(|error| panic!("copy {} to {}: {error}", source.display(), path.display()));
    platform::current()
        .unwrap()
        .set_file_mode(path, 0o755)
        .unwrap();
    dunce::canonicalize(path).unwrap()
}

/// One step of the start of the environment of the person before the environment line: the start files of the login shell, or
/// the stand-in sok of the logon read.
enum Start {
    /// Writes the text to standard output.
    Output(&'static str),
    /// Writes the text to standard error.
    Error(&'static str),
    /// Starts a process that holds the output open after the line and writes its process id to the file.
    Background(PathBuf),
    /// Ends the start with the exit code.
    Exit(i32),
    /// Writes the process id of the start to the file.
    ProcessId(PathBuf),
    /// Reads a line of the gate.
    Wait(PathBuf),
    /// Reads a line of the gate and creates the marker, unless the marker exists.
    WaitOnce(PathBuf, PathBuf),
    /// Gives the environment the PATH of the system alone, without the folders of the home.
    SystemPath,
}

/// A FIFO that a step reads and the test writes: a reader waits until the test writes a line.
fn new_gate(folder: &Path) -> Fifo {
    let mut gate =
        test_system::fifo(folder, "gate").unwrap_or_else(|error| panic!("the gate: {error}"));
    gate.hold()
        .unwrap_or_else(|error| panic!("hold the gate: {error}"));
    gate
}

/// A disposable home whose environment finds the claude fixture and the sok of an application only through its PATH, and sets
/// CLAUDE_CONFIG_DIR.
struct Home {
    folder: folder::Folder,
    log: folder::Folder,
    sok: PathBuf,
    config: PathBuf,
    /// The login shell that the failures of the read name.
    shell: String,
    held: bool,
    block: Vec<(OsString, OsString)>,
    /// The FIFOs that the processes of the stand-in sok copy, held until the home ends.
    _holds: Vec<Fifo>,
    /// The user variables of the test, which the user PATH registration writes on a system that holds them.
    _user: support::UserEnvironment,
}

impl Home {
    fn new(steps: &[Start]) -> Home {
        // The sok of the workspace, which cargo built from the main of soksak-sok before it built this test.
        let built = PathBuf::from(env!("CARGO_BIN_EXE_workspace-sok"));
        let system = platform::current().unwrap();
        let held = system.logon_environment().unwrap().is_some();
        let user = support::isolate_user_environment();
        let folder = folder::Folder::new();
        let home = dunce::canonicalize(folder.path()).unwrap();
        // The space in the application folder makes the step quote <sok>.
        let application = home
            .join("Applications")
            .join("Fixture App.app")
            .join("Contents")
            .join("MacOS");
        let stand_in = held && steps.iter().any(|step| !matches!(step, Start::SystemPath));
        let sok = if stand_in {
            std::fs::create_dir_all(&application).unwrap();
            folder::install_fixture(&application, "sok", "exit 2\n");
            dunce::canonicalize(sok_system().program_file(&application.join("sok"))).unwrap()
        } else {
            let sok = copy_to(&built, &sok_system().program_file(&application.join("sok")));
            // The first run of a new executable can wait at its start while the system checks the file, so the test runs it
            // once before the bound of the read applies.
            let first = Command::new(&sok)
                .args(["setup", "environment"])
                .output()
                .unwrap();
            assert!(
                first.status.success(),
                "the first run of {}: {first:?}",
                sok.display()
            );
            sok
        };
        let tools = home.join("tools");
        // The fixture as sudo records a run of sudo, which no operation of the application may start.
        for name in ["claude", "sudo"] {
            copy_to(
                &support::setup_fixture_program(),
                &sok_system().program_file(&tools.join(name)),
            );
        }
        let config = home.join("agent-config");
        for dir in [home.join(".claude"), config.clone()] {
            std::fs::create_dir_all(dir).unwrap();
        }
        let log = folder::Folder::new();
        let mut holds = Vec::new();
        let (shell, block) = if held {
            let block = logon_block(&home, &application, &tools, &config, steps);
            if stand_in {
                let control = format!(
                    "{}write {}\nexit 0\n",
                    stand_in_control(steps, log.path(), &mut holds),
                    environment_line(&block)
                );
                std::fs::write(application.join("control"), control).unwrap();
            }
            (system.login_shell().unwrap(), block)
        } else {
            // The login PATH leaves out every directory that holds a codex command, so the registration with codex runs the
            // same way on any machine; the codex registration has its own case (docs/spec/cli.md#mcp-registration).
            let zprofile = format!(
                "export PATH={:?}:{:?}:$PATH\nwithout=\"\"\nfor dir in ${{(s,:,)PATH}}; do [ -x \"$dir/codex\" ] || without=\"$without:$dir\"; done\nexport PATH=\"${{without#:}}\"\nexport CLAUDE_CONFIG_DIR={:?}\n",
                application, tools, config
            );
            std::fs::write(home.join(".zprofile"), zprofile).unwrap();
            std::fs::write(home.join(".zshrc"), start_files(steps)).unwrap();
            (SHELL.to_string(), Vec::new())
        };
        // SAFETY: the tests of this file hold SERIAL while they change the environment, and no other thread of this test
        // executable reads it meanwhile. The commands that the setup library starts inherit the environment of the host process
        // with the three variables of the read, so the log of the fixture is named in the environment of this process.
        unsafe {
            std::env::set_var(sok_system().home_variable(), &home);
            for name in [
                "ZDOTDIR",
                "CLAUDE_CONFIG_DIR",
                "SETUP_FIXTURE_FAIL",
                "SETUP_FIXTURE_SKIP_WRITE",
                "SOKSAK_FIXTURE_LEAK",
            ] {
                std::env::remove_var(name);
            }
            std::env::set_var("SETUP_FIXTURE_LOG", log.path().join("commands.log"));
        }
        Home {
            folder,
            log,
            sok,
            config,
            shell,
            held,
            block,
            _holds: holds,
            _user: user,
        }
    }

    fn home(&self) -> PathBuf {
        dunce::canonicalize(self.folder.path()).unwrap()
    }

    /// Whether the user PATH registration of the sok is in place: the folder of the sok in the user variable Path on a system
    /// that holds one, else the link ~/.local/bin/sok to the sok.
    fn registered(&self) -> bool {
        if sok_system().user_path_variable().is_some() {
            let folder = self.sok.parent().unwrap().to_string_lossy().to_lowercase();
            return std::env::split_paths(&support::user_path())
                .any(|entry| entry.to_string_lossy().to_lowercase() == folder);
        }
        dunce::canonicalize(self.home().join(".local").join("bin").join("sok"))
            .is_ok_and(|link| link == self.sok)
    }

    /// The lines of the fixture log: the external commands that ran.
    fn commands(&self) -> Vec<String> {
        match std::fs::read_to_string(self.log.path().join("commands.log")) {
            Ok(text) => text.lines().map(str::to_string).collect(),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(error) => panic!("read the fixture log: {error}"),
        }
    }

    /// The setup operations of the bundle sok of the home, and the receiver of each setup-changed.
    fn setups(&self) -> (Setups, Receiver<()>) {
        self.setups_starting(SetupStart::default())
    }

    /// The setups with the start of the setup.
    fn setups_starting(&self, start: SetupStart) -> (Setups, Receiver<()>) {
        let (changed, receive) = mpsc::channel();
        let changed = Mutex::new(changed);
        let setups = Setups::new(
            self.sok.clone(),
            "com.soksak.test".into(),
            start,
            Box::new(SetupLogin {
                platform: platform::current().unwrap(),
                held: self.held,
                block: self.block.clone(),
            }),
            Box::new(move || changed.lock().unwrap().send(()).unwrap()),
        )
        .unwrap();
        (setups, receive)
    }
}

/// The .zshrc of the steps.
fn start_files(steps: &[Start]) -> String {
    let mut text = String::new();
    for step in steps {
        text.push_str(&match step {
            Start::Output(line) => format!("echo {line}\n"),
            Start::Error(line) => format!("echo {line} >&2\n"),
            Start::Background(file) => format!("sleep 600 &\necho $! > {file:?}\n"),
            Start::Exit(code) => format!("exit {code}\n"),
            Start::ProcessId(file) => format!("echo $$ > {file:?}\n"),
            Start::Wait(gate) => format!("read line < {gate:?}\n"),
            Start::WaitOnce(gate, marker) => {
                format!(
                    "if [ ! -e {marker:?} ]; then\n  read line < {gate:?}\n  : > {marker:?}\nfi\n"
                )
            }
            Start::SystemPath => "export PATH=/usr/bin:/bin\n".to_string(),
        });
    }
    text
}

/// The logon block of the home: the folder of the application and the tools before the folder of the system on the PATH, or
/// the folder of the system alone for Start::SystemPath, CLAUDE_CONFIG_DIR, and the variables that a program needs to start.
fn logon_block(
    home: &Path,
    application: &Path,
    tools: &Path,
    config: &Path,
    steps: &[Start],
) -> Vec<(OsString, OsString)> {
    let root =
        std::env::var_os("SystemRoot").expect("%SystemRoot% of the test process is not defined");
    let system = Path::new(&root).join("System32");
    let path = if steps.iter().any(|step| matches!(step, Start::SystemPath)) {
        system.into_os_string()
    } else {
        std::env::join_paths([application, tools, &system]).unwrap()
    };
    let mut block = vec![
        (sok_system().home_variable().into(), home.into()),
        (
            "APPDATA".into(),
            home.join("AppData").join("Roaming").into(),
        ),
        ("PATH".into(), path),
        ("CLAUDE_CONFIG_DIR".into(), config.into()),
        ("SystemRoot".into(), root),
    ];
    for name in ["PATHEXT", "ComSpec"] {
        if let Some(value) = std::env::var_os(name) {
            block.push((name.into(), value));
        }
    }
    block
}

/// The line that sok setup environment prints in the logon block.
fn environment_line(block: &[(OsString, OsString)]) -> String {
    let variables: std::collections::BTreeMap<String, String> = block
        .iter()
        .map(|(name, value)| {
            (
                name.to_str().unwrap().to_string(),
                value.to_str().unwrap().to_string(),
            )
        })
        .collect();
    soksak_sok::setup::Environment {
        home: variables.get(sok_system().home_variable()).cloned(),
        path: variables.get("PATH").cloned(),
        claude_config_dir: variables.get("CLAUDE_CONFIG_DIR").cloned(),
        variables,
    }
    .line()
    .unwrap()
}

/// The control text of the stand-in sok for the steps (docs/spec/cases/sidecars/fixture.go). A FIFO that a process of the steps
/// copies goes to holds, which keeps it until the home ends.
fn stand_in_control(steps: &[Start], folder: &Path, holds: &mut Vec<Fifo>) -> String {
    let mut text = String::new();
    for (index, step) in steps.iter().enumerate() {
        text.push_str(&match step {
            Start::Output(line) => format!("write {line}\n"),
            Start::Error(line) => format!("stderr {line}\n"),
            Start::Background(file) => {
                // The process copies a FIFO that no one writes, so it holds the output open until its group ends.
                let mut hold = test_system::fifo(folder, &format!("hold{index}"))
                    .unwrap_or_else(|error| panic!("the hold: {error}"));
                hold.hold()
                    .unwrap_or_else(|error| panic!("hold the hold: {error}"));
                let line = format!("holder {} {}\n", hold.path().display(), file.display());
                holds.push(hold);
                line
            }
            Start::Exit(code) => format!("exit {code}\n"),
            Start::ProcessId(file) => format!("record-pid {}\n", file.display()),
            Start::Wait(gate) => format!("wait {}\n", gate.display()),
            Start::WaitOnce(gate, marker) => format!(
                "if-present {marker} once{index}\nwait {gate}\ntouch {marker}\nlabel once{index}\n",
                gate = gate.display(),
                marker = marker.display()
            ),
            Start::SystemPath => String::new(),
        });
    }
    text
}

/// The process id that a start step wrote to the file.
fn pid_of(file: &Path) -> i32 {
    std::fs::read_to_string(file)
        .unwrap()
        .trim()
        .parse()
        .unwrap()
}

/// The parts as `part | file | state | reason | step` lines without the user PATH registration, and the step of that registration.
fn lines(parts: &Parts) -> (Vec<String>, Option<String>) {
    let value = serde_json::to_value(parts).unwrap();
    let mut path = None;
    let mut lines = Vec::new();
    for part in value["parts"].as_array().unwrap() {
        if part["part"] == "path" {
            path = Some(part["step"].as_str().unwrap().to_string());
            continue;
        }
        lines.push(format!(
            "{} | {} | {} | {} | {}",
            part["part"].as_str().unwrap(),
            part["file"].as_str().unwrap(),
            part["state"].as_str().unwrap(),
            part["reason"].as_str().unwrap_or(""),
            part["step"].as_str().unwrap()
        ));
    }
    (lines, path)
}

// contract: setup.host.reads-the-login-shell-environment, setup.host.start-brings-the-skill-current, setup.host.start-brings-the-agent-parts-current
#[test]
fn setup_reads_the_login_shell_environment_and_brings_the_skill_current() {
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    // The start files print before the line, and a process that they start holds the output open after it.
    let files = folder::Folder::new();
    let background = files.path().join("background.pid");
    let h = Home::new(&[
        Start::Output("start-file output"),
        Start::Error("start-file error"),
        Start::Background(background.clone()),
    ]);
    let differing = h.config.join("skills").join("soksak").join("SKILL.md");
    std::fs::create_dir_all(differing.parent().unwrap()).unwrap();
    std::fs::write(&differing, "an earlier skill\n").unwrap();
    let (setups, changed) = h.setups();
    setups.start();
    setups.start();
    changed.recv().unwrap();
    wait_exited(pid_of(&background));
    let skill = soksak_sok::agents::SKILL;
    let home_skill = h
        .home()
        .join(".claude")
        .join("skills")
        .join("soksak")
        .join("SKILL.md");
    for file in [&home_skill, &differing] {
        assert_eq!(
            std::fs::read_to_string(file).unwrap(),
            skill,
            "the start did not bring {} current",
            file.display()
        );
    }
    // The start registers the sok of the bundle with the claude command once and runs no sudo.
    assert_eq!(
        h.commands(),
        [format!(
            "claude mcp add --scope user soksak -- {} mcp",
            h.sok.display()
        )],
        "the start ran other commands"
    );
    let step = format!("'{}'", h.sok.display());
    let (got, path) = lines(&setups.state().unwrap());
    // The user PATH registration applies on macOS and preserves the existing command.
    if let Some(path) = path {
        assert!(path.is_empty(), "{path}");
    }
    assert_eq!(
        got,
        [
            format!(
                "skill | {} | ok |  | {step} skill install",
                home_skill.display()
            ),
            format!(
                "skill | {} | ok |  | {step} skill install",
                differing.display()
            ),
            format!(
                "mcp | {} | ok |  | {step} mcp install",
                h.config.join(".claude.json").display()
            ),
            format!(
                "hook | {} | ok |  | {step} setup install hook",
                h.home().join(".claude").join("settings.json").display()
            ),
            format!(
                "hook | {} | ok |  | {step} setup install hook",
                h.config.join("settings.json").display()
            ),
        ]
    );
}

// contract: setup.host.reads-the-login-shell-environment-without-the-launcher
#[test]
fn the_sidecar_environment_is_the_login_shell_environment_without_the_variables_of_the_launcher() {
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let h = Home::new(&[]);
    // SAFETY: the test holds SERIAL while it changes the environment. The variable stands for a variable of the process that
    // started the application, such as a session variable of an agent.
    unsafe { std::env::set_var("SOKSAK_FIXTURE_LEAK", "launcher") };
    let (setups, changed) = h.setups();
    setups.start();
    changed.recv().unwrap();
    let environment = setups.sidecar_environment().unwrap();
    // SAFETY: as above.
    unsafe { std::env::remove_var("SOKSAK_FIXTURE_LEAK") };
    assert_eq!(
        environment.get("SOKSAK_FIXTURE_LEAK"),
        None,
        "a variable of the launcher reached the login shell: {environment:?}"
    );
    let variable = sok_system().home_variable();
    assert_eq!(
        environment.get(variable),
        Some(&h.home().display().to_string()),
        "{variable} of the environment: {environment:?}"
    );
    // The start files of the system, such as one that loads Nix, can add folders before and after the folders of the home, so the
    // test judges that the PATH holds the two folders that the .zprofile of the home adds next to each other, in their order.
    let added = [
        h.sok.parent().unwrap().to_path_buf(),
        h.home().join("tools"),
    ];
    assert!(
        environment
            .get("PATH")
            .is_some_and(|path| std::env::split_paths(path)
                .collect::<Vec<_>>()
                .windows(2)
                .any(|pair| pair == added)),
        "the PATH of the start files lacks {added:?}: {environment:?}"
    );
    for name in ["PWD", "SHLVL", "_"] {
        assert_eq!(
            environment.get(name),
            None,
            "{name} of the shell process: {environment:?}"
        );
    }
}

// contract: setup.host.reconciles-user-path
#[test]
fn setup_registers_user_path_on_start() {
    let _serial = SERIAL.lock().unwrap_or_else(|error| error.into_inner());
    let home = Home::new(&[Start::SystemPath]);
    let (setups, changed) = home.setups();
    setups.start();
    changed.recv().unwrap();
    assert!(
        home.registered(),
        "the start did not register {} on the user PATH",
        home.sok.display()
    );
    assert!(home.commands().is_empty());
    let before = setups.state().unwrap();
    assert_eq!(before.parts[0].state, soksak_sok::setup::State::Ok);
    let disabled = setups
        .change(soksak_host::setup::ChangeRequest {
            part: "path".into(),
            enabled: false,
        })
        .unwrap();
    assert_eq!(disabled.parts[0].enabled, Some(false));
    let (restarted, changed) = home.setups();
    restarted.start();
    changed.recv().unwrap();
    assert_eq!(restarted.state().unwrap().parts[0].enabled, Some(false));
    assert!(
        !home.registered(),
        "restart did not leave the owned registration absent"
    );
}

// contract: setup.host.start-brings-the-skill-current
#[test]
fn setup_records_a_skill_file_that_cannot_be_written() {
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let logs = folder::Folder::new();
    let log = records::start_writer(logs.path());
    // The start of the writer writes the records that the earlier tests of this process made while no writer was in use, so the
    // test judges only the records after them.
    log.flush().unwrap();
    let earlier = records::read_events(&records::event_log_path(logs.path())).len();
    let h = Home::new(&[]);
    // Both agent folders hold a differing skill file in a folder that cannot be written; each one is recorded.
    let mut unwritable = Vec::new();
    let mut want = Vec::new();
    for agent_folder in [h.home().join(".claude"), h.config.clone()] {
        let folder = agent_folder.join("skills").join("soksak");
        let file = folder.join("SKILL.md");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(&file, "an earlier skill\n").unwrap();
        unwritable.push(support::unwritable_folder(&folder));
        want.push(json!(["error", { "file": file.display().to_string(), "reason": support::denied_reason() }]));
    }
    let (setups, changed) = h.setups();
    // A process of uid 0 passes the mode, so the start runs bound by the file permission bits; its thread takes the
    // capabilities of the thread that starts it.
    soksak_host_test_support::test_system::with_file_permissions(|| {
        setups.start();
        changed.recv().unwrap();
    });
    drop(unwritable);
    log.flush().unwrap();
    soksak_host::event_record::use_host_event_log(None);
    let recorded: Vec<Value> = records::read_events(&records::event_log_path(logs.path()))
        .into_iter()
        .skip(earlier)
        .filter(|event| event["event"] == "host.setup.skill")
        .map(|event| json!([event["level"], event["fields"]]))
        .collect();
    assert_eq!(recorded, want);
    assert!(
        h.commands()
            .iter()
            .all(|command| !command.starts_with("sudo ")),
        "the start ran {:?}",
        h.commands()
    );
}

// contract: setup.host.start-brings-the-agent-parts-current
#[test]
fn setup_records_an_agent_part_that_the_start_cannot_install() {
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let logs = folder::Folder::new();
    let log = records::start_writer(logs.path());
    log.flush().unwrap();
    let earlier = records::read_events(&records::event_log_path(logs.path())).len();
    let h = Home::new(&[]);
    // SAFETY: SERIAL holds every test of this binary that reads or changes the environment.
    unsafe { std::env::set_var("SETUP_FIXTURE_FAIL", "add") };
    let (setups, changed) = h.setups();
    setups.start();
    changed.recv().unwrap();
    // SAFETY: as above.
    unsafe { std::env::remove_var("SETUP_FIXTURE_FAIL") };
    log.flush().unwrap();
    soksak_host::event_record::use_host_event_log(None);
    let recorded: Vec<Value> = records::read_events(&records::event_log_path(logs.path()))
        .into_iter()
        .skip(earlier)
        .filter(|event| event["event"] == "host.setup.install")
        .collect();
    let prefix = format!(
        "setup parts are not current: mcp {}",
        h.config.join(".claude.json").display()
    );
    assert!(
        recorded.len() == 1
            && recorded[0]["level"] == "error"
            && recorded[0]["fields"]["reason"]
                .as_str()
                .is_some_and(|reason| reason.starts_with(&prefix)),
        "the start recorded {recorded:?}, not one error that names the mcp part"
    );
    // The hooks do not depend on the registration, so the start installs them although the registration failed.
    let state = serde_json::to_value(setups.state().unwrap()).unwrap();
    for part in state["parts"].as_array().unwrap() {
        assert!(
            part["part"] != "hook" || part["state"] == "ok",
            "the start left the hook part {part}"
        );
    }
}

// contract: setup.host.reads-the-login-shell-environment
#[test]
fn setup_fails_when_the_login_shell_ends_before_the_line() {
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let h = Home::new(&[
        Start::Output("start-file output"),
        Start::Error("boom"),
        Start::Error("second"),
        Start::Exit(3),
    ]);
    let (setups, changed) = h.setups();
    setups.start();
    changed.recv().unwrap();
    let want = format!("login shell {}: exit status 3: boom", h.shell);
    assert_eq!(setups.state(), Err(want.clone()));
    assert_eq!(
        setups.install(InstallRequest {
            parts: json!(["skill"])
        }),
        Err(want)
    );
}

// contract: setup.host.reads-the-login-shell-environment
#[test]
fn setup_fails_when_the_login_shell_waits() {
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let files = folder::Folder::new();
    let gate = new_gate(files.path());
    let shell = files.path().join("shell.pid");
    let h = Home::new(&[
        Start::Output("start-file output"),
        Start::ProcessId(shell.clone()),
        Start::Wait(gate.path().to_path_buf()),
    ]);
    let (setups, changed) = h.setups();
    setups.start();
    changed.recv().unwrap();
    assert_eq!(
        setups.state(),
        Err(format!(
            "login shell {}: no environment within 10 s",
            h.shell
        ))
    );
    wait_exited(pid_of(&shell));
}

// contract: setup.host.state-and-install
#[test]
fn setup_installs_the_skill_and_the_registration_one_at_a_time() {
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let files = folder::Folder::new();
    let gate = new_gate(files.path());
    // The start waits at the gate, so the first install holds the setup operation while it waits for the environment.
    let h = Home::new(&[Start::WaitOnce(
        gate.path().to_path_buf(),
        files.path().join("setup-read"),
    )]);
    let (setups, changed) = h.setups();
    setups.start();
    let (answer, answers) = mpsc::channel();
    let setups = Arc::new(setups);
    for _ in 0..2 {
        let (setups, answer) = (Arc::clone(&setups), answer.clone());
        std::thread::spawn(move || {
            answer
                .send(setups.install(InstallRequest {
                    parts: json!(["skill", "mcp"]),
                }))
                .unwrap();
        });
    }
    let refused = answers.recv().unwrap();
    assert_eq!(
        refused,
        Err("another setup operation is running".to_string())
    );
    gate.write("open\n").unwrap();
    let installed = serde_json::to_value(answers.recv().unwrap().unwrap()).unwrap();
    let states: Vec<String> = installed["parts"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|part| part["part"] != "path")
        .map(|part| {
            format!(
                "{} {} {}",
                part["part"].as_str().unwrap(),
                part["state"].as_str().unwrap(),
                part["changed"]
            )
        })
        .collect();
    // The install lists every part as the check reads it afterwards. The start, which ends before the install takes the environment,
    // wrote the skill files, the registration and the hooks, so the install changes nothing.
    assert_eq!(
        states,
        [
            "skill ok false",
            "skill ok false",
            "mcp ok false",
            "hook ok false",
            "hook ok false"
        ]
    );
    assert_eq!(
        h.commands(),
        [format!(
            "claude mcp add --scope user soksak -- {} mcp",
            h.sok.display()
        )],
        "the start and the install ran other commands"
    );
    // One setup-changed after the skill write at start and one after the install.
    changed.recv().unwrap();
    changed.recv().unwrap();
    let state = serde_json::to_value(setups.state().unwrap()).unwrap();
    let mcp = state["parts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|part| part["part"] == "mcp")
        .unwrap()
        .clone();
    assert_eq!(mcp["state"], json!("ok"));

    // The application installs no part that needs administrator rights, so path is no part of an install.
    assert_eq!(
        setups.install(InstallRequest {
            parts: json!(["path", "skill"])
        }),
        Err("unknown setup part: path".to_string())
    );
    for parts in [
        json!(null),
        json!([]),
        json!(["skill", "skill"]),
        json!("skill"),
        json!([1]),
    ] {
        assert_eq!(
            setups.install(InstallRequest {
                parts: parts.clone()
            }),
            Err("parts must be a non-empty list of setup parts without repetition".to_string()),
            "parts {parts}"
        );
    }
    assert_eq!(
        setups.install(InstallRequest {
            parts: json!(["other"])
        }),
        Err("unknown setup part: other".to_string())
    );
    assert!(
        changed.try_recv().is_err(),
        "a refused install sent setup-changed"
    );
}

/// The start of a debug build, of a run with a given configuration directory and of a translocated executable changes no setup
/// file of the person, and the setup operations still read the environment (docs/spec/cli.md#agents-in-the-application).
// contract: setup.host.start-changes-no-file-of-another-run
#[test]
fn setup_start_of_a_run_beside_the_person_changes_no_file() {
    let kept = |reason: &str| SetupStart {
        kept: Some(reason.into()),
        translocated: None,
    };
    let moved = "/private/var/folders/x/T/AppTranslocation/ID/d/soksak.app/Contents/MacOS";
    for (identifier, config, executable, want) in [
        (
            "app.soksak.example",
            None,
            "/Applications/soksak.app/Contents/MacOS/sok-example",
            SetupStart::default(),
        ),
        (
            "app.soksak.example.dev",
            None,
            "/work/target/debug/sok-example",
            kept("the debug build app.soksak.example.dev"),
        ),
        (
            "app.soksak.example",
            Some("/tmp/check"),
            "/Applications/soksak.app/Contents/MacOS/sok-example",
            kept("the configuration directory /tmp/check"),
        ),
        (
            "app.soksak.example",
            None,
            &format!("{moved}/sok-example"),
            SetupStart {
                kept: None,
                translocated: Some(moved.into()),
            },
        ),
    ] {
        assert_eq!(
            setup_start_of(identifier, config, Path::new(executable)),
            want,
            "the start of {identifier} {config:?} {executable}"
        );
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    for (start, event, level, field) in [
        (
            kept("the debug build app.soksak.example.dev"),
            "host.setup.kept",
            "info",
            "the debug build app.soksak.example.dev",
        ),
        (
            SetupStart {
                kept: None,
                translocated: Some(moved.into()),
            },
            "host.setup.translocated",
            "error",
            moved,
        ),
    ] {
        let logs = folder::Folder::new();
        let log = records::start_writer(logs.path());
        let h = Home::new(&[]);
        let (setups, changed) = h.setups_starting(start);
        setups.start();
        changed.recv().unwrap();
        log.flush().unwrap();
        soksak_host::event_record::use_host_event_log(None);
        assert_eq!(
            h.commands(),
            Vec::<String>::new(),
            "the start of {event} ran commands"
        );
        assert!(
            !h.config
                .join("skills")
                .join("soksak")
                .join("SKILL.md")
                .exists(),
            "the start of {event} wrote the skill"
        );
        assert!(
            !h.config.join("settings.json").exists(),
            "the start of {event} wrote the hooks"
        );
        assert!(
            !h.registered(),
            "the start of {event} registered the sok on the user PATH"
        );
        let parts = setups
            .state()
            .unwrap_or_else(|error| panic!("the setup state after the start of {event}: {error}"));
        let path = serde_json::to_value(&parts.parts[0]).unwrap();
        assert_eq!(
            (
                path["part"].as_str(),
                path["file"].as_str(),
                path["state"].as_str()
            ),
            (Some("path"), h.sok.to_str(), Some("ok")),
            "the user PATH part after the start of {event}"
        );
        let recorded: Vec<String> = records::read_events(&records::event_log_path(logs.path()))
            .into_iter()
            .filter(|record| record["event"] == event)
            .map(|record| {
                format!(
                    "{} {}",
                    record["level"].as_str().unwrap_or(""),
                    record["fields"]
                        .as_object()
                        .and_then(|fields| fields.values().next())
                        .and_then(Value::as_str)
                        .unwrap_or("")
                )
            })
            .collect();
        assert_eq!(
            recorded,
            vec![format!("{level} {field}")],
            "the start recorded {recorded:?}"
        );
    }
}

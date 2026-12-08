//! Tests of the program runs of plugin pages (docs/spec/native-surfaces.md#program-runs). Each test starts real programs
//! without a shell and carries the contract row that it checks.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use crate::program_run::{
    Declaration, Declarations, End, Finished, ProgramRuns, RUNS_PER_SURFACE, Request, Slot,
};

use crate::test_folder as folder;

const SURFACE: &str = "surface-a";
const PLUGIN: &str = "plugin-a";

fn environment(project: &Path) -> Vec<(OsString, OsString)> {
    vec![
        ("PATH".into(), "/usr/bin:/bin".into()),
        (
            "SOKSAK_CONFIG_DIR".into(),
            project.join("config").into_os_string(),
        ),
    ]
}

fn declared(program: &str, slots: Vec<Slot>) -> Declarations {
    Declarations::from([(
        "run".to_string(),
        Declaration {
            program: program.to_string(),
            slots,
        },
    )])
}

fn runs_with(declarations: Declarations) -> Arc<ProgramRuns> {
    let runs = Arc::new(ProgramRuns::new());
    runs.declare(SURFACE, PLUGIN, declarations);
    runs
}

fn request(id: u64, name: &str, args: &[&str], project: &Path) -> Request {
    Request {
        surface: SURFACE.to_string(),
        plugin: PLUGIN.to_string(),
        id,
        name: name.to_string(),
        args: args.iter().map(|arg| arg.to_string()).collect(),
        project: Some(project.to_path_buf()),
        plugin_folder: Ok(project.join("plugin")),
        environment: environment(project),
        account: None,
    }
}

fn script(project: &Path, relative: &str, body: &str) {
    let path = project.join(relative);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    crate::platform::current()
        .unwrap()
        .set_file_mode(&path, 0o755)
        .unwrap();
}

/// A program that starts a child in the background, writes the identifier of the child to its first argument and waits. The child
/// sleeps longer than the limit of a test, so a child that no group kill ended outlives the test and fails it at its limit.
const HOLDING_BODY: &str = "sleep 600 & echo $! > \"$1\"\nwait";

/// Starts a run of the holding program and waits until the program writes the identifier of its child to marker. It fails the
/// test with the answer of the run when the run ends before that, so a run that fails before its start ends the test at once.
fn start_holding(
    runs: &Arc<ProgramRuns>,
    project: &Path,
    id: u64,
    marker: &Path,
) -> (JoinHandle<Result<Finished, String>>, u32) {
    let runs = Arc::clone(runs);
    let request = request(id, "run", &[marker.to_str().unwrap()], project);
    let handle = std::thread::spawn(move || runs.run(request));
    // The start of the program is judged by its marker and by nothing else: no timer judges it, and the limit of the test bounds the
    // wait (docs/spec/verification.md#agent-verification-rules). A new program file can take seconds to start on a loaded machine.
    loop {
        if let Ok(text) = std::fs::read_to_string(marker)
            && let Some(pid) = text.strip_suffix('\n')
        {
            return (handle, pid.parse().unwrap());
        }
        if handle.is_finished() {
            panic!(
                "the run ended before its start: {:?}",
                handle.join().unwrap()
            );
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Whether a process of this identifier exists, which signal 0 checks without sending a signal.
fn process_alive(pid: u32) -> bool {
    crate::test_system::process_exists(pid as i32)
}

fn assert_ends_with_group_kill(pid: u32) {
    // The end of the child is judged by its process and by nothing else; the limit of the test bounds the wait, which the child of
    // HOLDING_BODY outlives unless a group kill ends it.
    while process_alive(pid) {
        std::thread::sleep(Duration::from_millis(20));
    }
}

// contract: program.run.exit-reply
#[test]
fn a_program_that_exits_replies_with_its_status_and_output() {
    let project = folder::Folder::new();
    script(project.path(), "bin/tool", "echo ok\necho warn >&2\nexit 3");
    let runs = runs_with(declared("bin/tool", vec![]));
    let finished = runs.run(request(1, "run", &[], project.path())).unwrap();
    assert_eq!(finished.end, None);
    assert_eq!(finished.code, Some(3));
    assert_eq!(finished.signal, None);
    assert_eq!(finished.stdout.text, "ok\n");
    assert_eq!(finished.stderr.text, "warn\n");
    assert!(!finished.stdout.truncated && !finished.stderr.truncated);
}

// contract: program.run.argument-vector-without-shell
#[test]
fn arguments_reach_the_program_unchanged_without_a_shell() {
    let project = folder::Folder::new();
    let slots = vec![
        Slot::Text("%s\n".to_string()),
        Slot::Pattern(".*".to_string()),
        Slot::Pattern(".*".to_string()),
        Slot::Pattern(".*".to_string()),
    ];
    let runs = runs_with(declared("/usr/bin/printf", slots));
    let finished = runs
        .run(request(
            1,
            "run",
            &["%s\n", "$HOME", ";", "a b"],
            project.path(),
        ))
        .unwrap();
    assert_eq!(finished.stdout.text, "$HOME\n;\na b\n");
}

// contract: program.run.working-directory-is-project
#[test]
fn the_working_directory_of_a_run_is_the_project_folder() {
    let project = folder::Folder::new();
    let runs = runs_with(declared("/bin/pwd", vec![]));
    let finished = runs.run(request(1, "run", &[], project.path())).unwrap();
    let printed = dunce::canonicalize(finished.stdout.text.trim_end()).unwrap();
    assert_eq!(printed, dunce::canonicalize(project.path()).unwrap());
}

// contract: program.run.path-lookup-as-terminal
#[test]
fn a_bare_name_is_found_through_the_path_of_the_run_environment() {
    let project = folder::Folder::new();
    script(project.path(), "tools/soksak-run-tool", "echo found");
    let runs = runs_with(declared("soksak-run-tool", vec![]));
    let mut found = request(1, "run", &[], project.path());
    let tools = project.path().join("tools");
    found.environment[0].1 = format!("{}:/usr/bin:/bin", tools.display()).into();
    assert_eq!(runs.run(found).unwrap().stdout.text, "found\n");

    let runs = runs_with(declared("soksak-no-such-tool", vec![]));
    let error = runs
        .run(request(2, "run", &[], project.path()))
        .unwrap_err();
    assert_eq!(error, "program not found: soksak-no-such-tool");
}

// contract: program.run.path-lookup-reports-platform-error
#[test]
fn an_error_of_the_platform_while_a_candidate_is_tested_fails_the_lookup() {
    let project = folder::Folder::new();
    let tools = project.path().join("tools");
    std::fs::create_dir_all(&tools).unwrap();
    std::fs::write(tools.join("soksak-run-tool"), "").unwrap();
    let environment = vec![(OsString::from("PATH"), tools.into_os_string())];
    let refused =
        |_: &std::path::Path| Err("file mode is not implemented on this system".to_string());
    assert_eq!(
        super::resolve_with(
            "soksak-run-tool",
            project.path(),
            &environment,
            &super::Lookup {
                names: &["soksak-run-tool".to_string()],
                path_variable: &|name| name == "PATH",
                file_mode: &refused,
            }
        ),
        Err("program soksak-run-tool: file mode is not implemented on this system".to_string())
    );
}

/// The PATH value of a run environment that lists the folders in their order.
fn path_of(folders: &[&Path]) -> Vec<(OsString, OsString)> {
    vec![(
        OsString::from("PATH"),
        std::env::join_paths(folders).unwrap(),
    )]
}

// A folder of the PATH holds a bare name under each program file name of the platform: the name on macOS and Linux, and on
// Windows the name with each extension of PATHEXT, so the lookup finds tool.exe for tool there. The PATH is the entry that the
// name rule of the platform names PATH, which on Windows is Path as well (docs/spec/native-surfaces.md#program-runs).
// contract: program.run.path-lookup-as-terminal
#[test]
fn a_bare_name_is_found_under_the_program_file_names_of_the_platform() {
    let project = folder::Folder::new();
    let tools = project.path().join("tools");
    std::fs::create_dir_all(&tools).unwrap();
    let sok = soksak_sok::platform::current().unwrap();
    let program = sok.program_file(&tools.join("soksak-run-tool"));
    std::fs::copy(std::env::current_exe().unwrap(), &program).unwrap();
    let path_name = if crate::platform::current().unwrap().path_variable("Path") {
        "Path"
    } else {
        "PATH"
    };
    let environment = vec![(OsString::from(path_name), tools.clone().into_os_string())];
    let found = super::resolve("soksak-run-tool", project.path(), &environment)
        .unwrap()
        .expect("the program is found");
    assert_eq!(
        std::fs::canonicalize(found).unwrap(),
        std::fs::canonicalize(&program).unwrap()
    );
}

// A path with "/" or the separator of the system resolves from the project folder.
// contract: program.run.relative-path-from-project
#[test]
fn a_path_with_a_slash_is_a_path_on_every_system() {
    let project = folder::Folder::new();
    std::fs::create_dir_all(project.path().join("bin")).unwrap();
    std::fs::write(project.path().join("bin").join("tool"), "").unwrap();
    for program in [
        "bin/tool".to_string(),
        format!("bin{}tool", std::path::MAIN_SEPARATOR),
    ] {
        assert_eq!(
            super::resolve(&program, project.path(), &path_of(&[])),
            Ok(Some(project.path().join(&program))),
            "{program}"
        );
    }
}

// contract: program.run.path-lookup-passes-as-exec
#[test]
fn a_missing_or_denied_candidate_passes_to_the_next_folder_of_the_path() {
    let project = folder::Folder::new();
    script(project.path(), "tools/soksak-run-tool", "echo found");
    let tools = project.path().join("tools");
    // A file as a folder of the PATH makes its candidate fail with ENOTDIR.
    let file = project.path().join("file");
    std::fs::write(&file, "").unwrap();
    // A regular file without an execute bit and a folder are candidates that execve refuses with EACCES.
    let plain = project.path().join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    std::fs::write(plain.join("soksak-run-tool"), "#!/bin/sh\necho plain\n").unwrap();
    crate::platform::current()
        .unwrap()
        .set_file_mode(&plain.join("soksak-run-tool"), 0o644)
        .unwrap();
    let folders = project.path().join("folders");
    std::fs::create_dir_all(folders.join("soksak-run-tool")).unwrap();

    assert_eq!(
        super::resolve(
            "soksak-run-tool",
            project.path(),
            &path_of(&[&file, &plain, &folders, &tools])
        ),
        Ok(Some(tools.join("soksak-run-tool")))
    );
    assert_eq!(
        super::resolve(
            "soksak-run-tool",
            project.path(),
            &path_of(&[&file, &plain, &folders])
        ),
        Err(format!(
            "program soksak-run-tool: permission denied: {}",
            plain.join("soksak-run-tool").display()
        ))
    );
    assert_eq!(
        super::resolve("soksak-run-tool", project.path(), &path_of(&[&file])),
        Ok(None)
    );
}

// contract: program.run.path-lookup-passes-as-exec, program.run.relative-path-reports-error
#[test]
fn a_folder_that_the_user_cannot_search_passes_and_is_reported_when_no_candidate_runs() {
    let project = folder::Folder::new();
    script(project.path(), "tools/soksak-run-tool", "echo found");
    let tools = project.path().join("tools");
    let locked = project.path().join("locked");
    std::fs::create_dir_all(&locked).unwrap();
    let platform = crate::platform::current().unwrap();
    platform.set_file_mode(&locked, 0o000).unwrap();
    // A process of uid 0 passes the mode, so the lookup runs bound by the file permission bits.
    let (passed, denied, relative) = crate::test_system::with_file_permissions(|| {
        (
            super::resolve(
                "soksak-run-tool",
                project.path(),
                &path_of(&[&locked, &tools]),
            ),
            super::resolve("soksak-run-tool", project.path(), &path_of(&[&locked])),
            super::resolve(
                "locked/soksak-run-tool",
                project.path(),
                &path_of(&[&tools]),
            ),
        )
    });
    platform.set_file_mode(&locked, 0o755).unwrap();
    let candidate = locked.join("soksak-run-tool");
    assert_eq!(passed, Ok(Some(tools.join("soksak-run-tool"))));
    assert_eq!(
        denied,
        Err(format!(
            "program soksak-run-tool: permission denied: {}",
            candidate.display()
        ))
    );
    let want = format!("program locked/soksak-run-tool: {}: ", candidate.display());
    match relative {
        Err(error) => assert!(
            error.starts_with(&want),
            "error = {error}, want the prefix {want}"
        ),
        Ok(found) => panic!("resolved {found:?} although its folder cannot be searched"),
    }
}

// contract: program.run.path-lookup-reports-other-error
#[test]
fn an_error_of_a_candidate_other_than_a_missing_or_denied_file_fails_the_lookup() {
    let project = folder::Folder::new();
    script(project.path(), "tools/soksak-run-tool", "echo found");
    let tools = project.path().join("tools");
    // A symbolic link to itself makes its candidate fail with ELOOP.
    let looped = project.path().join("looped");
    std::fs::create_dir_all(&looped).unwrap();
    let candidate = looped.join("soksak-run-tool");
    crate::test_system::link(&candidate, &candidate).unwrap();
    let want = format!("program soksak-run-tool: {}: ", candidate.display());
    match super::resolve(
        "soksak-run-tool",
        project.path(),
        &path_of(&[&looped, &tools]),
    ) {
        Err(error) => assert!(
            error.starts_with(&want),
            "error = {error}, want the prefix {want}"
        ),
        Ok(found) => panic!("resolved {found:?} past a candidate that cannot be read"),
    }
}

// contract: program.run.relative-path-from-project
#[test]
fn a_path_with_a_separator_resolves_from_the_project_folder() {
    let project = folder::Folder::new();
    script(project.path(), "bin/tool", "echo relative");
    let runs = runs_with(declared("bin/tool", vec![]));
    assert_eq!(
        runs.run(request(1, "run", &[], project.path()))
            .unwrap()
            .stdout
            .text,
        "relative\n"
    );
    let runs = runs_with(declared(
        "/usr/bin/printf",
        vec![Slot::Text("absolute\n".to_string())],
    ));
    assert_eq!(
        runs.run(request(2, "run", &["absolute\n"], project.path()))
            .unwrap()
            .stdout
            .text,
        "absolute\n"
    );
}

// contract: program.run.relative-path-reports-error
#[test]
fn a_path_with_a_separator_reports_an_error_other_than_a_missing_file() {
    let project = folder::Folder::new();
    std::fs::create_dir_all(project.path().join("bin")).unwrap();
    let looped = project.path().join("bin/loop");
    crate::test_system::link(&looped, &looped).unwrap();
    let want = format!("program bin/loop: {}: ", looped.display());
    match super::resolve("bin/loop", project.path(), &path_of(&[])) {
        Err(error) => assert!(
            error.starts_with(&want),
            "error = {error}, want the prefix {want}"
        ),
        Ok(found) => panic!("resolved {found:?} although it cannot be read"),
    }
    // A file as a folder of the path makes the path fail with ENOTDIR, which names no file.
    std::fs::write(project.path().join("file"), "").unwrap();
    assert_eq!(
        super::resolve("file/tool", project.path(), &path_of(&[])),
        Ok(None)
    );
    let runs = runs_with(declared("file/tool", vec![]));
    let error = runs
        .run(request(1, "run", &[], project.path()))
        .unwrap_err();
    assert_eq!(error, "program not found: file/tool");
}

// contract: program.run.environment-as-sidecar
#[test]
fn the_program_receives_exactly_the_environment_of_the_run() {
    let project = folder::Folder::new();
    let runs = runs_with(declared("/usr/bin/env", vec![]));
    let mut run = request(1, "run", &[], project.path());
    run.environment = vec![
        ("PATH".into(), "/usr/bin:/bin".into()),
        ("SOKSAK_CONFIG_DIR".into(), "/cfg".into()),
    ];
    let finished = runs.run(run).unwrap();
    assert_eq!(
        finished.stdout.text,
        "PATH=/usr/bin:/bin\nSOKSAK_CONFIG_DIR=/cfg\n"
    );
}

// contract: program.run.standard-input-is-null
#[test]
fn a_program_that_reads_standard_input_receives_end_of_file() {
    let project = folder::Folder::new();
    let runs = runs_with(declared("/bin/cat", vec![]));
    let finished = runs.run(request(1, "run", &[], project.path())).unwrap();
    assert_eq!(finished.code, Some(0));
    assert_eq!(finished.stdout.text, "");
    assert_eq!(finished.stdout.bytes, 0);
}

// contract: program.run.output-bound-truncates
#[test]
fn output_beyond_the_bound_is_discarded_and_marked() {
    let project = folder::Folder::new();
    let slots = vec![
        Slot::Text("-c".to_string()),
        Slot::Text("1048577".to_string()),
        Slot::Text("/dev/zero".to_string()),
    ];
    let runs = runs_with(declared("/usr/bin/head", slots));
    let finished = runs
        .run(request(
            1,
            "run",
            &["-c", "1048577", "/dev/zero"],
            project.path(),
        ))
        .unwrap();
    assert_eq!(finished.end, None);
    assert_eq!(finished.stdout.text.len(), 1 << 20);
    assert_eq!(finished.stdout.bytes, (1 << 20) + 1);
    assert!(finished.stdout.truncated);
    assert!(!finished.stderr.truncated);
}

// contract: program.run.output-not-utf8-fails
#[test]
fn a_kept_stderr_that_is_not_utf8_fails_the_run() {
    let project = folder::Folder::new();
    script(project.path(), "bin/tool", "printf '\\377' >&2");
    let runs = runs_with(declared("bin/tool", vec![]));
    let error = runs
        .run(request(1, "run", &[], project.path()))
        .unwrap_err();
    assert_eq!(error, "program run: stderr is not UTF-8");
}

// contract: program.run.start-failure-text
#[test]
fn a_program_file_that_the_system_refuses_to_start_fails_the_run() {
    let project = folder::Folder::new();
    let path = project.path().join("bin/tool");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "not a program\n").unwrap();
    crate::platform::current()
        .unwrap()
        .set_file_mode(&path, 0o644)
        .unwrap();
    let runs = runs_with(declared("bin/tool", vec![]));
    let error = runs
        .run(request(1, "run", &[], project.path()))
        .unwrap_err();
    assert!(
        error.starts_with("program bin/tool: start failed: "),
        "unexpected refusal: {error}"
    );
}

// contract: program.run.plugin-path-runs-installed-file
#[test]
fn a_plugin_path_runs_the_file_of_the_installed_plugin_folder() {
    let project = folder::Folder::new();
    script(&project.path().join("plugin"), "bin/tool", "echo ok");
    let runs = runs_with(declared("plugin:bin/tool", vec![]));
    let finished = runs
        .run(request(1, "run", &[], project.path()))
        .expect("the run of the plugin file");
    assert_eq!(finished.code, Some(0));
    assert_eq!(finished.stdout.text, "ok\n");
}

// contract: program.run.plugin-path-not-found
#[test]
fn a_plugin_path_is_not_found_in_the_project_folder() {
    let project = folder::Folder::new();
    script(project.path(), "bin/tool", "echo ran");
    let runs = runs_with(declared("plugin:bin/tool", vec![]));
    let error = runs
        .run(request(1, "run", &[], project.path()))
        .unwrap_err();
    assert_eq!(error, "program not found: plugin:bin/tool");
}

// contract: program.run.plugin-path-not-executable
#[test]
fn a_plugin_path_without_an_execute_bit_fails_the_run() {
    let project = folder::Folder::new();
    let path = project.path().join("plugin/bin/tool");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "#!/bin/sh\necho ran\n").unwrap();
    crate::platform::current()
        .unwrap()
        .set_file_mode(&path, 0o644)
        .unwrap();
    let runs = runs_with(declared("plugin:bin/tool", vec![]));
    let error = runs
        .run(request(1, "run", &[], project.path()))
        .unwrap_err();
    assert_eq!(
        error,
        "program plugin:bin/tool is not a regular executable file"
    );
}

// contract: program.run.plugin-path-refuses-invalid-path
#[test]
fn a_declared_plugin_path_that_leaves_the_folder_is_refused_at_the_boundary() {
    for program in [
        "plugin:../tool",
        "plugin:/tool",
        "plugin:",
        "plugin:bin//tool",
    ] {
        let value = serde_json::json!({"lint": {"program": program}});
        let error = soksak_host::program_run::parse_declarations(&value).unwrap_err();
        assert_eq!(
            error,
            "programs.lint program plugin path must be a relative path of / separated segments that are not empty, . or .., without a backslash",
            "{program}"
        );
    }
}

// contract: program.run.refuses-undeclared-name
#[test]
fn a_name_that_the_declaration_lacks_is_refused_before_a_start() {
    let project = folder::Folder::new();
    let runs = runs_with(declared("/bin/cat", vec![]));
    let error = runs
        .run(request(1, "missing", &[], project.path()))
        .unwrap_err();
    assert_eq!(error, "program missing is not declared by plugin-a");
}

// contract: program.run.refuses-surface-without-view
#[test]
fn a_run_of_a_surface_without_a_view_is_refused_with_the_no_view_text() {
    let project = folder::Folder::new();
    let runs = Arc::new(ProgramRuns::new());
    let error = runs
        .run(request(1, "run", &[], project.path()))
        .unwrap_err();
    assert_eq!(error, "program run: surface surface-a has no view");
}

// contract: program.run.refuses-argument-count
#[test]
fn two_arguments_for_one_slot_are_refused() {
    let project = folder::Folder::new();
    let runs = runs_with(declared("/bin/cat", vec![Slot::Pattern(".*".to_string())]));
    let error = runs
        .run(request(1, "run", &["a", "b"], project.path()))
        .unwrap_err();
    assert_eq!(error, "program run takes 1 arguments, 2 given");
}

// contract: program.run.refuses-argument-outside-pattern
#[test]
fn an_argument_that_does_not_match_its_pattern_in_full_is_refused() {
    let project = folder::Folder::new();
    let slots = vec![
        Slot::Text("a".to_string()),
        Slot::Pattern("[0-9]+".to_string()),
    ];
    let runs = runs_with(declared("/bin/cat", slots));
    let error = runs
        .run(request(1, "run", &["a", "12x"], project.path()))
        .unwrap_err();
    assert_eq!(
        error,
        "program run argument 2 12x does not match its pattern"
    );
}

// contract: program.run.refuses-pattern-that-does-not-compile
#[test]
fn a_pattern_that_does_not_compile_is_refused() {
    let error = crate::program_run::parse_declarations(&serde_json::json!({
        "run": {"program": "/bin/cat", "args": [{"pattern": "("}]}
    }))
    .unwrap_err();
    assert!(
        error.starts_with("programs.run pattern does not compile: "),
        "unexpected refusal: {error}"
    );
}

// contract: program.run.refuses-without-project
#[test]
fn a_run_from_a_window_without_a_project_is_refused() {
    let project = folder::Folder::new();
    let runs = runs_with(declared("/bin/cat", vec![]));
    let mut run = request(1, "run", &[], project.path());
    run.project = None;
    assert_eq!(
        runs.run(run).unwrap_err(),
        "program run: the window shows no project"
    );
}

// contract: program.run.refuses-fifth-open-run
#[test]
fn the_fifth_open_run_of_a_surface_is_refused_and_the_first_four_continue() {
    assert_eq!(RUNS_PER_SURFACE, 4);
    let project = folder::Folder::new();
    script(project.path(), "bin/tool", HOLDING_BODY);
    let runs = runs_with(declared("bin/tool", vec![Slot::Pattern(".*".to_string())]));
    let markers: Vec<PathBuf> = (1..=4)
        .map(|id| project.path().join(format!("marker-{id}")))
        .collect();
    let handles: Vec<_> = markers
        .iter()
        .enumerate()
        .map(|(index, marker)| start_holding(&runs, project.path(), index as u64 + 1, marker).0)
        .collect();
    let fifth = runs
        .run(request(
            5,
            "run",
            &[markers[0].to_str().unwrap()],
            project.path(),
        ))
        .unwrap_err();
    assert_eq!(fifth, "program run: 4 runs are open on surface surface-a");
    assert!(handles.iter().all(|handle| !handle.is_finished()));
    runs.end_surface(SURFACE);
    for handle in handles {
        let finished = handle.join().unwrap().unwrap();
        assert_eq!(finished.end, Some(End::SurfaceClosed));
    }
}

// contract: program.run.refuses-argument-not-equal-text
#[test]
fn a_literal_argument_that_differs_from_its_text_is_refused() {
    let project = folder::Folder::new();
    let runs = runs_with(declared("/bin/cat", vec![Slot::Text("a".to_string())]));
    let error = runs
        .run(request(1, "run", &["b"], project.path()))
        .unwrap_err();
    assert_eq!(error, "program run argument 1 b does not equal its text");
}

// contract: program.run.refuses-open-call-id
#[test]
fn a_view_call_identifier_that_names_an_open_run_is_refused() {
    let project = folder::Folder::new();
    script(project.path(), "bin/tool", HOLDING_BODY);
    let runs = runs_with(declared("bin/tool", vec![Slot::Pattern(".*".to_string())]));
    let marker = project.path().join("marker-open");
    let (handle, _) = start_holding(&runs, project.path(), 1, &marker);
    let again = runs
        .run(request(
            1,
            "run",
            &[marker.to_str().unwrap()],
            project.path(),
        ))
        .unwrap_err();
    assert_eq!(
        again,
        "program run: call 1 is already open on surface surface-a"
    );
    runs.end_surface(SURFACE);
    let finished = handle.join().unwrap().unwrap();
    assert_eq!(finished.end, Some(End::SurfaceClosed));
}

// contract: program.run.cancel-ends-the-group
#[test]
fn a_cancel_sends_the_kill_to_the_group_and_sends_no_reply() {
    let project = folder::Folder::new();
    script(project.path(), "bin/tool", HOLDING_BODY);
    let runs = runs_with(declared("bin/tool", vec![Slot::Pattern(".*".to_string())]));
    let marker = project.path().join("child");
    let (handle, child) = start_holding(&runs, project.path(), 1, &marker);
    runs.cancel(SURFACE, 1);
    let finished = handle.join().unwrap().unwrap();
    assert_eq!(finished.end, Some(End::Cancelled));
    assert_eq!(finished.code, None);
    assert_eq!(finished.signal.as_deref(), Some("SIGKILL"));
    assert_ends_with_group_kill(child);
}

// contract: program.run.view-end-ends-the-run
#[test]
fn the_end_of_the_view_ends_its_open_runs_with_process_ended() {
    let project = folder::Folder::new();
    script(project.path(), "bin/tool", HOLDING_BODY);
    let runs = runs_with(declared("bin/tool", vec![Slot::Pattern(".*".to_string())]));
    let marker = project.path().join("child");
    let (handle, child) = start_holding(&runs, project.path(), 1, &marker);
    runs.end_view(SURFACE);
    let finished = handle.join().unwrap().unwrap();
    assert_eq!(finished.end, Some(End::ProcessEnded));
    assert_eq!(finished.signal.as_deref(), Some("SIGKILL"));
    assert_ends_with_group_kill(child);
}

// contract: program.run.surface-close-ends-the-run
#[test]
fn the_close_of_a_surface_ends_its_open_runs_with_surface_closed() {
    let project = folder::Folder::new();
    script(project.path(), "bin/tool", HOLDING_BODY);
    let runs = runs_with(declared("bin/tool", vec![Slot::Pattern(".*".to_string())]));
    let marker = project.path().join("child");
    let (handle, _) = start_holding(&runs, project.path(), 1, &marker);
    runs.end_surface(SURFACE);
    let finished = handle.join().unwrap().unwrap();
    assert_eq!(finished.end, Some(End::SurfaceClosed));
    let refused = runs
        .run(request(
            2,
            "run",
            &[marker.to_str().unwrap()],
            project.path(),
        ))
        .unwrap_err();
    assert_eq!(refused, "program run: surface surface-a has no view");
}

// contract: program.run.window-close-ends-the-run
#[test]
fn the_end_of_a_window_ends_its_open_runs_with_window_closed() {
    let project = folder::Folder::new();
    script(project.path(), "bin/tool", HOLDING_BODY);
    let runs = runs_with(declared("bin/tool", vec![Slot::Pattern(".*".to_string())]));
    let marker = project.path().join("child");
    let (handle, _) = start_holding(&runs, project.path(), 1, &marker);
    runs.end_window();
    let finished = handle.join().unwrap().unwrap();
    assert_eq!(finished.end, Some(End::WindowClosed));
}

// contract: program.run.declaration-is-checked-at-the-boundary
#[test]
fn a_declaration_is_read_with_its_slots_and_refuses_an_invalid_member() {
    let declarations = crate::program_run::parse_declarations(&serde_json::json!({
        "lint": {"program": "bin/lint", "args": ["src", {"pattern": "[a-z]+"}]},
        "version": {"program": "/usr/bin/true"},
    }))
    .unwrap();
    assert_eq!(declarations["lint"].program, "bin/lint");
    assert_eq!(
        declarations["lint"].slots,
        vec![
            Slot::Text("src".to_string()),
            Slot::Pattern("[a-z]+".to_string())
        ]
    );
    assert!(declarations["version"].slots.is_empty());

    let refused =
        |value: serde_json::Value| crate::program_run::parse_declarations(&value).unwrap_err();
    assert_eq!(
        refused(serde_json::json!({"Lint": {"program": "x"}})),
        "programs.Lint name is not of the form [a-z][a-z0-9-]*"
    );
    assert_eq!(
        refused(serde_json::json!({"lint": {"program": "x", "extra": 1}})),
        "programs.lint has an unknown member extra"
    );
    assert_eq!(
        refused(serde_json::json!({"lint": {"program": "x", "args": [{"pattern": "a", "x": 1}]}})),
        "programs.lint args.0 is neither a text nor an object with the single member pattern"
    );
    let uncompiled =
        refused(serde_json::json!({"lint": {"program": "x", "args": [{"pattern": "("}]}}));
    assert!(
        uncompiled.starts_with("programs.lint pattern does not compile: "),
        "unexpected refusal: {uncompiled}"
    );
}

// contract: program.run.surface-close-ends-the-run
#[test]
fn a_placement_that_leaves_out_a_surface_ends_its_open_runs() {
    let project = folder::Folder::new();
    script(project.path(), "bin/tool", HOLDING_BODY);
    let runs = runs_with(declared("bin/tool", vec![Slot::Pattern(".*".to_string())]));
    let marker = project.path().join("child");
    let (handle, _) = start_holding(&runs, project.path(), 1, &marker);
    runs.retain(&["another-surface"]);
    let finished = handle.join().unwrap().unwrap();
    assert_eq!(finished.end, Some(End::SurfaceClosed));
    let refused = runs
        .run(request(
            2,
            "run",
            &[marker.to_str().unwrap()],
            project.path(),
        ))
        .unwrap_err();
    assert_eq!(refused, "program run: surface surface-a has no view");
}

// contract: program.run.output-bound-keeps-whole-characters
#[test]
fn a_bound_inside_a_character_keeps_the_part_before_that_character() {
    let project = folder::Folder::new();
    script(
        project.path(),
        "bin/tool",
        "head -c 1048575 /dev/zero | tr '\\000' a; printf '\\303\\251'",
    );
    let runs = runs_with(declared("bin/tool", vec![]));
    let finished = runs.run(request(1, "run", &[], project.path())).unwrap();
    assert_eq!(finished.stdout.text.len(), (1 << 20) - 1);
    assert!(finished.stdout.truncated);
}

// contract: program.run.accepts-matching-arguments
#[test]
fn a_run_whose_arguments_match_its_slots_starts_the_program_with_them() {
    let project = folder::Folder::new();
    script(project.path(), "bin/tool", "echo \"$1 $2\"; pwd -P");
    let slots = vec![
        Slot::Text("status".to_string()),
        Slot::Pattern("-[a-z]+".to_string()),
    ];
    let runs = runs_with(declared("bin/tool", slots));
    let finished = runs
        .run(request(1, "run", &["status", "-s"], project.path()))
        .unwrap();
    let root = dunce::canonicalize(project.path()).unwrap();
    assert_eq!(
        finished.stdout.text,
        format!("status -s\n{}\n", root.display())
    );
}

// contract: program.run.cancel-is-idempotent
#[test]
fn a_repeated_cancel_ends_the_run_once_and_a_cancel_of_another_id_changes_nothing() {
    let project = folder::Folder::new();
    script(project.path(), "bin/tool", HOLDING_BODY);
    let runs = runs_with(declared("bin/tool", vec![Slot::Pattern(".*".to_string())]));
    let marker = project.path().join("child");
    let (handle, _) = start_holding(&runs, project.path(), 1, &marker);
    runs.cancel(SURFACE, 2);
    runs.cancel(SURFACE, 1);
    runs.cancel(SURFACE, 1);
    let finished = handle.join().unwrap().unwrap();
    assert_eq!(finished.end, Some(End::Cancelled));
    runs.cancel(SURFACE, 1);
}

// contract: program.run.call-id-is-an-integer
#[test]
fn the_run_and_cancel_calls_decode_the_integer_view_call_id() {
    use crate::program_run::{CancelCall, RunCall};
    let run: RunCall = serde_json::from_value(
        serde_json::json!({"surface": "s1", "id": 7, "name": "lint", "args": ["src"]}),
    )
    .unwrap();
    assert_eq!(
        (run.surface.as_str(), run.id, run.name.as_str()),
        ("s1", 7, "lint")
    );
    let cancel: CancelCall =
        serde_json::from_value(serde_json::json!({"surface": "s1", "id": 7})).unwrap();
    assert_eq!(cancel.id, 7);
    assert!(
        serde_json::from_value::<RunCall>(
            serde_json::json!({"surface": "s1", "id": "7", "name": "lint", "args": []})
        )
        .is_err(),
        "a text view call identifier decoded as a run call"
    );
}

// The check of the reload of a window, which ends the runs of the views of its surfaces, uses the helpers of these checks.
#[cfg(test)]
#[path = "program_run_reload_test.rs"]
mod program_run_reload_test;

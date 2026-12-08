//! Tests of the program runs of plugin pages (docs/spec/native-surfaces.md#program-runs). Each test starts real programs
//! without a shell and carries the contract row that it checks. The program of a run is this test binary in a program child role
//! (program_child_test.rs), which runs on every system.

use std::ffi::OsString;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc;
use std::thread::JoinHandle;

use crate::program_child_test::{
    child_environment, child_program, place_child_program, program_file, read_started,
};
use crate::program_run::{
    Declaration, Declarations, End, Finished, ProgramRuns, RUNS_PER_SURFACE, Request, Slot,
};

use crate::test_folder as folder;

const SURFACE: &str = "surface-a";
const PLUGIN: &str = "plugin-a";

/// The environment of a run of a test: a PATH that names no folder, so each program is a path or a folder that the test names,
/// and the configuration folder of the project.
fn environment(project: &Path) -> Vec<(OsString, OsString)> {
    let mut environment = path_of(&[]);
    environment.push((
        "SOKSAK_CONFIG_DIR".into(),
        project.join("config").into_os_string(),
    ));
    environment
}

/// The text of the path of this test binary, which a declaration names as an absolute program.
fn child_program_text() -> String {
    child_program()
        .to_str()
        .expect("a test binary path of UTF-8")
        .to_string()
}

/// The request of a run of the test binary in the role: the environment of the project with the variable of the role.
fn child_request(id: u64, role: &str, args: &[&str], project: &Path) -> Request {
    let mut run = request(id, "run", args, project);
    run.environment = child_environment(role, environment(project));
    run
}

/// The program `bin/tool` of the project, the test binary under the program file name of the system, as a relative path of the
/// declaration.
fn project_tool(project: &Path) -> String {
    let name = format!("bin/{}", program_file("tool"));
    place_child_program(project, &name);
    name
}

/// Writes a file at the relative path of folder with the text and the Unix mode, as a program file that a test does not start.
fn write_program_file(folder: &Path, relative: &str, text: &str, mode: u32) {
    let path = folder.join(relative);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, text).unwrap();
    crate::platform::current()
        .unwrap()
        .set_file_mode(&path, mode)
        .unwrap();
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

/// What a test of a group run receives first: the line of the group role after its start, or the end of the run.
enum GroupEvent {
    Started(std::io::Result<()>),
    Ended,
}

/// Starts a run of `bin/tool` of the project, declared with one pattern slot, in the role group, and waits for the first of two
/// events: the role writes the line "started" to a local socket of the test after it started its sleeper, or the run ends. The
/// sleeper holds the standard output of the run, so the run ends only when the kill of its end reaches the whole group, and a run
/// that no end reaches never ends; the limit of the runner bounds the test (docs/spec/verification.md#agent-verification-rules).
/// A run that ends before its start fails the test with its answer. Each start uses the socket `started-<id>-<n>` of the project.
fn start_group(
    runs: &Arc<ProgramRuns>,
    project: &Path,
    id: u64,
) -> JoinHandle<Result<Finished, String>> {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let socket = project.join(format!(
        "started-{id}-{}",
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let listener = crate::test_system::bind_listener(&socket).unwrap();
    let address = crate::test_system::endpoint_address(&socket);
    let request = child_request(id, &format!("group:{address}"), &["group"], project);
    let (events, received) = mpsc::channel();
    let ended = events.clone();
    let runs = Arc::clone(runs);
    let handle = std::thread::spawn(move || {
        let finished = runs.run(request);
        if ended.send(GroupEvent::Ended).is_err() {
            // default: the test took the start of the run first and no longer receives its events.
        }
        finished
    });
    std::thread::spawn(move || {
        let started = listener
            .accept()
            .and_then(|(mut stream, _)| read_started(&mut stream));
        if events.send(GroupEvent::Started(started)).is_err() {
            // default: the test took the end of the run first and no longer receives its events.
        }
    });
    match received.recv().expect("an event of the run") {
        GroupEvent::Started(Ok(())) => handle,
        GroupEvent::Started(Err(error)) => panic!("the start of the group role: {error}"),
        GroupEvent::Ended => panic!(
            "the run ended before its start: {:?}",
            handle.join().unwrap()
        ),
    }
}

/// The programs of a project whose run of `run` is the group role: `bin/tool` with one pattern slot.
fn group_runs(project: &Path) -> Arc<ProgramRuns> {
    runs_with(declared(
        &project_tool(project),
        vec![Slot::Pattern(".*".to_string())],
    ))
}

// contract: program.run.exit-reply
#[test]
fn a_program_that_exits_replies_with_its_status_and_output() {
    let project = folder::Folder::new();
    let runs = runs_with(declared(&child_program_text(), vec![]));
    let finished = runs
        .run(child_request(1, "exit-reply", &[], project.path()))
        .unwrap();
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
    let slots = vec![Slot::Pattern(".*".to_string()); 4];
    let runs = runs_with(declared(&child_program_text(), slots));
    let finished = runs
        .run(child_request(
            1,
            "arguments",
            &["$HOME", ";", "a b", "\"%PATH%\""],
            project.path(),
        ))
        .unwrap();
    assert_eq!(finished.stdout.text, "$HOME\n;\na b\n\"%PATH%\"\n");
}

// contract: program.run.working-directory-is-project
#[test]
fn the_working_directory_of_a_run_is_the_project_folder() {
    let project = folder::Folder::new();
    let runs = runs_with(declared(&child_program_text(), vec![]));
    let finished = runs
        .run(child_request(1, "directory", &[], project.path()))
        .unwrap();
    let printed = dunce::canonicalize(finished.stdout.text.trim_end()).unwrap();
    assert_eq!(printed, dunce::canonicalize(project.path()).unwrap());
}

// contract: program.run.path-lookup-as-terminal
#[test]
fn a_bare_name_is_found_through_the_path_of_the_run_environment() {
    let project = folder::Folder::new();
    let tools = project.path().join("tools");
    place_child_program(&tools, &program_file("soksak-run-tool"));
    let runs = runs_with(declared("soksak-run-tool", vec![]));
    let mut found = request(1, "run", &[], project.path());
    found.environment = child_environment(
        "say:found",
        path_of(&[&project.path().join("missing"), &tools]),
    );
    assert_eq!(runs.run(found).unwrap().stdout.text, "found\n");

    let runs = runs_with(declared("soksak-no-such-tool", vec![]));
    let mut missing = request(2, "run", &[], project.path());
    missing.environment = path_of(&[&tools]);
    assert_eq!(
        runs.run(missing).unwrap_err(),
        "program not found: soksak-no-such-tool"
    );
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
    let name = program_file("soksak-run-tool");
    let tools = project.path().join("tools");
    place_child_program(&tools, &name);
    // A file as a folder of the PATH makes its candidate fail with ENOTDIR, or on Windows with ERROR_PATH_NOT_FOUND.
    let file = project.path().join("file");
    std::fs::write(&file, "").unwrap();
    // A folder under the file name of the program is a candidate that is not a regular file, which execve refuses with EACCES. A
    // regular file without an execute bit is checked on macOS and Linux (tests/platform/unix/program_run_test.rs).
    let folders = project.path().join("folders");
    std::fs::create_dir_all(folders.join(&name)).unwrap();

    assert_eq!(
        super::resolve(
            "soksak-run-tool",
            project.path(),
            &path_of(&[&file, &folders, &tools])
        ),
        Ok(Some(tools.join(&name)))
    );
    assert_eq!(
        super::resolve(
            "soksak-run-tool",
            project.path(),
            &path_of(&[&file, &folders])
        ),
        Err(format!(
            "program soksak-run-tool: permission denied: {}",
            folders.join(&name).display()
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
    let name = program_file("soksak-run-tool");
    let tools = project.path().join("tools");
    place_child_program(&tools, &name);
    // The locked folder holds the program, and the user has no access to the folder: on macOS and Linux its mode is 0000, and on
    // Windows its access list holds no entry of the user, which the program in it takes as well.
    let locked = project.path().join("locked");
    place_child_program(&locked, &name);
    let platform = crate::platform::current().unwrap();
    platform.set_file_mode(&locked, 0o000).unwrap();
    let relative_name = format!("locked/{name}");
    // A process of uid 0 passes the mode, so the lookup runs bound by the file permission bits.
    let (passed, denied, relative) = crate::test_system::with_file_permissions(|| {
        (
            super::resolve(
                "soksak-run-tool",
                project.path(),
                &path_of(&[&locked, &tools]),
            ),
            super::resolve("soksak-run-tool", project.path(), &path_of(&[&locked])),
            super::resolve(&relative_name, project.path(), &path_of(&[&tools])),
        )
    });
    platform.set_file_mode(&locked, 0o755).unwrap();
    let candidate = locked.join(&name);
    assert_eq!(passed, Ok(Some(tools.join(&name))));
    assert_eq!(
        denied,
        Err(format!(
            "program soksak-run-tool: permission denied: {}",
            candidate.display()
        ))
    );
    let want = format!("program {relative_name}: {}: ", candidate.display());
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
    let name = program_file("soksak-run-tool");
    let tools = project.path().join("tools");
    place_child_program(&tools, &name);
    // A symbolic link to itself makes its candidate fail with ELOOP, or on Windows with ERROR_CANT_RESOLVE_FILENAME.
    let looped = project.path().join("looped");
    std::fs::create_dir_all(&looped).unwrap();
    let candidate = looped.join(&name);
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
    let name = project_tool(project.path());
    let runs = runs_with(declared(&name, vec![]));
    assert_eq!(
        runs.run(child_request(1, "say:relative", &[], project.path()))
            .unwrap()
            .stdout
            .text,
        "relative\n"
    );
    let runs = runs_with(declared(&child_program_text(), vec![]));
    assert_eq!(
        runs.run(child_request(2, "say:absolute", &[], project.path()))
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
    let looped = project.path().join("bin").join("loop");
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
    let runs = runs_with(declared(&child_program_text(), vec![]));
    let mut run = request(1, "run", &[], project.path());
    run.environment = child_environment(
        "environment",
        vec![
            ("PATH".into(), project.path().as_os_str().to_owned()),
            ("SOKSAK_CONFIG_DIR".into(), "/cfg".into()),
        ],
    );
    let finished = runs.run(run).unwrap();
    // Windows keeps the variables of a process sorted by name, so the lines are compared as a sorted list.
    let mut lines: Vec<&str> = finished.stdout.text.lines().collect();
    lines.sort_unstable();
    assert_eq!(
        lines,
        vec![
            format!("PATH={}", project.path().display()),
            "SOKSAK_CONFIG_DIR=/cfg".to_string(),
            "SOKSAK_TEST_PROGRAM_CHILD=environment".to_string(),
        ]
    );
}

// contract: program.run.standard-input-is-null
#[test]
fn a_program_that_reads_standard_input_receives_end_of_file() {
    let project = folder::Folder::new();
    let runs = runs_with(declared(&child_program_text(), vec![]));
    let finished = runs
        .run(child_request(1, "copy", &[], project.path()))
        .unwrap();
    assert_eq!(finished.code, Some(0));
    assert_eq!(finished.stdout.text, "");
    assert_eq!(finished.stdout.bytes, 0);
}

// contract: program.run.output-bound-truncates
#[test]
fn output_beyond_the_bound_is_discarded_and_marked() {
    let project = folder::Folder::new();
    let runs = runs_with(declared(&child_program_text(), vec![]));
    let finished = runs
        .run(child_request(1, "zeros", &[], project.path()))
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
    let runs = runs_with(declared(&child_program_text(), vec![]));
    let error = runs
        .run(child_request(1, "not-utf8", &[], project.path()))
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
    // The installed file is a program of the system: on Windows its name has the program extension .exe.
    let name = project_tool(&project.path().join("plugin"));
    let runs = runs_with(declared(
        &format!("plugin:{name}"),
        vec![Slot::Pattern(".*".to_string())],
    ));
    let finished = runs
        .run(child_request(1, "arguments", &["$HOME"], project.path()))
        .expect("the run of the plugin file");
    assert_eq!(finished.code, Some(0));
    assert_eq!(finished.stdout.text, "$HOME\n");
}

// contract: program.run.plugin-path-not-found
#[test]
fn a_plugin_path_is_not_found_in_the_project_folder() {
    let project = folder::Folder::new();
    write_program_file(project.path(), "bin/tool", "#!/bin/sh\necho ran\n", 0o755);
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
    write_program_file(
        &project.path().join("plugin"),
        "bin/tool",
        "#!/bin/sh\necho ran\n",
        0o644,
    );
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
    let runs = group_runs(project.path());
    let handles: Vec<_> = (1..=4)
        .map(|id| start_group(&runs, project.path(), id))
        .collect();
    let fifth = runs
        .run(request(5, "run", &["group"], project.path()))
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
    let runs = group_runs(project.path());
    let handle = start_group(&runs, project.path(), 1);
    let again = runs
        .run(request(1, "run", &["group"], project.path()))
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
    let runs = group_runs(project.path());
    let handle = start_group(&runs, project.path(), 1);
    runs.cancel(SURFACE, 1);
    // The sleeper of the group holds the standard output of the run, so the run ends only when the kill ends the whole group.
    let finished = handle.join().unwrap().unwrap();
    assert_eq!(finished.end, Some(End::Cancelled));
    assert_eq!(finished.code, None);
    assert_eq!(finished.signal.as_deref(), Some("SIGKILL"));
}

// contract: program.run.view-end-ends-the-run
#[test]
fn the_end_of_the_view_ends_its_open_runs_with_process_ended() {
    let project = folder::Folder::new();
    let runs = group_runs(project.path());
    let handle = start_group(&runs, project.path(), 1);
    runs.end_view(SURFACE);
    // The sleeper of the group holds the standard output of the run, so the run ends only when the kill ends the whole group.
    let finished = handle.join().unwrap().unwrap();
    assert_eq!(finished.end, Some(End::ProcessEnded));
    assert_eq!(finished.signal.as_deref(), Some("SIGKILL"));
}

// contract: program.run.surface-close-ends-the-run
#[test]
fn the_close_of_a_surface_ends_its_open_runs_with_surface_closed() {
    let project = folder::Folder::new();
    let runs = group_runs(project.path());
    let handle = start_group(&runs, project.path(), 1);
    runs.end_surface(SURFACE);
    let finished = handle.join().unwrap().unwrap();
    assert_eq!(finished.end, Some(End::SurfaceClosed));
    let refused = runs
        .run(request(2, "run", &["group"], project.path()))
        .unwrap_err();
    assert_eq!(refused, "program run: surface surface-a has no view");
}

// contract: program.run.window-close-ends-the-run
#[test]
fn the_end_of_a_window_ends_its_open_runs_with_window_closed() {
    let project = folder::Folder::new();
    let runs = group_runs(project.path());
    let handle = start_group(&runs, project.path(), 1);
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
    let runs = group_runs(project.path());
    let handle = start_group(&runs, project.path(), 1);
    runs.retain(&["another-surface"]);
    let finished = handle.join().unwrap().unwrap();
    assert_eq!(finished.end, Some(End::SurfaceClosed));
    let refused = runs
        .run(request(2, "run", &["group"], project.path()))
        .unwrap_err();
    assert_eq!(refused, "program run: surface surface-a has no view");
}

// contract: program.run.output-bound-keeps-whole-characters
#[test]
fn a_bound_inside_a_character_keeps_the_part_before_that_character() {
    let project = folder::Folder::new();
    let runs = runs_with(declared(&child_program_text(), vec![]));
    let finished = runs
        .run(child_request(1, "cut-character", &[], project.path()))
        .unwrap();
    assert_eq!(finished.stdout.text.len(), (1 << 20) - 1);
    assert!(finished.stdout.truncated);
}

// contract: program.run.accepts-matching-arguments
#[test]
fn a_run_whose_arguments_match_its_slots_starts_the_program_with_them() {
    let project = folder::Folder::new();
    let slots = vec![
        Slot::Text("status".to_string()),
        Slot::Pattern("-[a-z]+".to_string()),
    ];
    let runs = runs_with(declared(&project_tool(project.path()), slots));
    let finished = runs
        .run(child_request(
            1,
            "arguments",
            &["status", "-s"],
            project.path(),
        ))
        .unwrap();
    assert_eq!(finished.stdout.text, "status\n-s\n");
}

// contract: program.run.cancel-is-idempotent
#[test]
fn a_repeated_cancel_ends_the_run_once_and_a_cancel_of_another_id_changes_nothing() {
    let project = folder::Folder::new();
    let runs = group_runs(project.path());
    let handle = start_group(&runs, project.path(), 1);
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

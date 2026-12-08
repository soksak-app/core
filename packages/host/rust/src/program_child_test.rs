//! The program child roles of the unit tests: the variable `SOKSAK_TEST_PROGRAM_CHILD` makes this test binary the program of a
//! program run, so the checks of a run start one program on every system in place of the programs of Unix (/bin/sh, /bin/cat,
//! /bin/sleep), as the program child roles of the Go host do (program_child_test.go). Its value names the role:
//!
//!   - say:<text> writes the text and a line end to standard output;
//!   - arguments writes each argument on a line of standard output;
//!   - exit-reply writes "ok" to standard output and "warn" to standard error, each on a line, and exits with 3;
//!   - directory writes the working directory and a line end;
//!   - copy copies standard input to standard output;
//!   - zeros writes 1048577 zero bytes, one byte beyond the bound of an output;
//!   - cut-character writes 1048575 bytes "a" and the two bytes of "é", so the bound cuts the character;
//!   - not-utf8 writes the byte 0xff to standard error;
//!   - environment writes each variable of its environment on a line;
//!   - sleeper waits until it is killed;
//!   - group:<address> starts a sleeper that holds standard output, writes "started" and a line end to the local socket at the
//!     address (`test_system::connect_local`), and waits for the sleeper.
//!
//! The harness of the unit tests writes its own lines to standard output before a test runs, so a role runs before the main
//! function of the harness: the constructor of `ctor` runs it when the process starts and exits the process with its code.

use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::thread::JoinHandle;

use crate::program_run::{Finished, ProgramRuns, Request};

/// The variable that names the program child role of a run of this test binary.
pub(crate) const PROGRAM_CHILD_ROLE: &str = "SOKSAK_TEST_PROGRAM_CHILD";

// SAFETY: the constructor reads the environment, the arguments and the standard streams, starts a process and exits; it touches
// no state of the harness or of another constructor, and it returns at once when the variable is not set.
#[ctor::ctor(unsafe)]
fn program_child() {
    let Some(role) = std::env::var_os(PROGRAM_CHILD_ROLE) else {
        return;
    };
    let code = match role.into_string() {
        Ok(role) => run_program_child(&role),
        Err(role) => {
            eprintln!("the program child role {role:?} is no Unicode text");
            2
        }
    };
    std::process::exit(code);
}

/// The body of the test binary in a program child role; it answers the exit code.
fn run_program_child(role: &str) -> i32 {
    if let Some(text) = role.strip_prefix("say:") {
        println!("{text}");
        return 0;
    }
    if let Some(address) = role.strip_prefix("group:") {
        return group(address);
    }
    let result = match role {
        "arguments" => std::env::args_os().skip(1).try_for_each(|argument| {
            let mut output = std::io::stdout().lock();
            output.write_all(argument.as_encoded_bytes())?;
            output.write_all(b"\n")
        }),
        "exit-reply" => {
            println!("ok");
            eprintln!("warn");
            return 3;
        }
        "directory" => std::env::current_dir().and_then(|directory| {
            let mut output = std::io::stdout().lock();
            output.write_all(directory.as_os_str().as_encoded_bytes())?;
            output.write_all(b"\n")
        }),
        "copy" => {
            std::io::copy(&mut std::io::stdin().lock(), &mut std::io::stdout().lock()).map(|_| ())
        }
        "zeros" => write_all_flushed(
            &mut std::io::stdout().lock(),
            &vec![0u8; crate::program_run::OUTPUT_LIMIT + 1],
        ),
        "cut-character" => {
            let mut bytes = vec![b'a'; crate::program_run::OUTPUT_LIMIT - 1];
            bytes.extend_from_slice("é".as_bytes());
            write_all_flushed(&mut std::io::stdout().lock(), &bytes)
        }
        "not-utf8" => write_all_flushed(&mut std::io::stderr().lock(), &[0xff]),
        "environment" => std::env::vars_os().try_for_each(|(name, value)| {
            let mut output = std::io::stdout().lock();
            output.write_all(name.as_encoded_bytes())?;
            output.write_all(b"=")?;
            output.write_all(value.as_encoded_bytes())?;
            output.write_all(b"\n")
        }),
        // The sleeper waits for no event: it ends only by the kill of its run, so no timer bounds it.
        "sleeper" => loop {
            std::thread::park();
        },
        _ => {
            eprintln!("unknown program child role {role:?}");
            return 2;
        }
    };
    match result {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("program child {role}: {error}");
            2
        }
    }
}

/// Writes bytes to output and flushes it.
fn write_all_flushed(output: &mut impl Write, bytes: &[u8]) -> std::io::Result<()> {
    output.write_all(bytes)?;
    output.flush()
}

/// The role group: a sleeper that holds standard output, so the run ends only when the kill of the run ends the whole group,
/// and the line "started" to the local socket at address after the sleeper started, which is the event of the start of the run.
fn group(address: &str) -> i32 {
    let started = (|| -> std::io::Result<std::process::Child> {
        let sleeper = std::process::Command::new(std::env::current_exe()?)
            .env(PROGRAM_CHILD_ROLE, "sleeper")
            .stdin(std::process::Stdio::null())
            .spawn()?;
        let mut stream = crate::test_system::connect_local(address)?;
        stream.write_all(b"started\n")?;
        stream.flush()?;
        Ok(sleeper)
    })();
    let mut sleeper = match started {
        Ok(sleeper) => sleeper,
        Err(error) => {
            eprintln!("program child group: {error}");
            return 2;
        }
    };
    match sleeper.wait() {
        Ok(_) => 0,
        Err(error) => {
            eprintln!("program child group: wait for the sleeper: {error}");
            2
        }
    }
}

/// The path of this test binary, the program of each program child role.
pub(crate) fn child_program() -> PathBuf {
    std::env::current_exe().expect("the path of the test binary")
}

/// The environment of a run of a program child in the role, after the entries.
pub(crate) fn child_environment(
    role: &str,
    entries: Vec<(OsString, OsString)>,
) -> Vec<(OsString, OsString)> {
    let mut environment = entries;
    environment.push((PROGRAM_CHILD_ROLE.into(), role.into()));
    environment
}

/// The file name under which a folder holds the program name on the system of the test: the name on macOS and Linux, and the
/// name with the extension .exe on Windows, which the lookup of a bare name finds through PATHEXT.
pub(crate) fn program_file(name: &str) -> String {
    soksak_sok::platform::current()
        .expect("the platform of sok")
        .program_file(Path::new(name))
        .to_str()
        .expect("a program file name of UTF-8")
        .to_string()
}

/// Places this test binary at the relative path name in folder, creating the folders, so a run of that file is a program child:
/// a copy of the binary with the permission to execute, a file of its own (test-support.placed-executable.is-a-file-of-its-own).
/// It answers the path of the file.
pub(crate) fn place_child_program(folder: &Path, name: &str) -> PathBuf {
    let path = folder.join(name);
    let parent = path.parent().expect("a folder of the program");
    std::fs::create_dir_all(parent)
        .unwrap_or_else(|error| panic!("cannot create {}: {error}", parent.display()));
    // The copy goes to a name of its own and is renamed after the copy closed its file, so no process starts the program while a
    // descriptor that writes it is open (ETXTBSY on Linux), as install_fixture of the test support places a program.
    let copy = parent.join(format!(
        ".{}-copy",
        path.file_name().expect("a file name").to_string_lossy()
    ));
    std::fs::copy(child_program(), &copy).unwrap_or_else(|error| {
        panic!("cannot copy the test binary to {}: {error}", copy.display())
    });
    std::fs::rename(&copy, &path).unwrap_or_else(|error| {
        panic!(
            "cannot rename {} to {}: {error}",
            copy.display(),
            path.display()
        )
    });
    path
}

/// Reads what a group role writes to its connection of the local socket until the role closes it, and checks that it is the
/// line "started".
pub(crate) fn read_started(stream: &mut impl Read) -> std::io::Result<()> {
    let mut text = String::new();
    stream.read_to_string(&mut text)?;
    if text == "started\n" {
        Ok(())
    } else {
        Err(std::io::Error::other(format!(
            "the group role wrote {text:?}, not the line started"
        )))
    }
}

/// What a test of a group run receives first: the line of the group role after its start, or the end of the run.
enum GroupEvent {
    Started(std::io::Result<()>),
    Ended,
}

/// Starts the request that request_of makes for the role group with the address of a local socket at socket, and waits for the
/// first of two events: the role writes the line "started" to that socket after it started its sleeper, or the run ends. The
/// sleeper holds the standard output of the run, so the run ends only when the kill of its end reaches the whole group, and a run
/// that no end reaches never ends; the limit of the runner bounds the test (docs/spec/verification.md#agent-verification-rules).
/// A run that ends before its start fails the test with its answer.
pub(crate) fn start_group_run(
    runs: &Arc<ProgramRuns>,
    socket: &Path,
    request_of: impl FnOnce(String) -> Request,
) -> JoinHandle<Result<Finished, String>> {
    let listener = crate::test_system::bind_listener(socket).unwrap();
    let request = request_of(format!(
        "group:{}",
        crate::test_system::endpoint_address(socket)
    ));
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

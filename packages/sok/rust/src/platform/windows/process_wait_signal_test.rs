//! Checks that a SIGINT or SIGTERM that sok receives ends sok process wait on Windows, where they are console control events: the
//! Ctrl+Break event that Windows delivers to one process group of a console, and the close event that it delivers to every
//! process of a console whose window closes (docs/spec/cli.md#commands). The test runs the wait in a child of this test binary
//! that has a hidden console of its own and leads a process group of its own, so no event reaches the test or another process
//! group, and a second child attaches to that console and sends the event.

use std::ffi::c_void;
use std::io::{BufRead, BufReader, PipeReader, Read};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::os::windows::process::CommandExt;

use windows::Win32::Foundation::{
    HANDLE, HANDLE_FLAG_INHERIT, LPARAM, SetHandleInformation, WPARAM,
};
use windows::Win32::System::Console::{
    AttachConsole, CTRL_BREAK_EVENT, FreeConsole, GenerateConsoleCtrlEvent, GetConsoleWindow,
};
use windows::Win32::System::Threading::{
    CREATE_NEW_CONSOLE, CREATE_NEW_PROCESS_GROUP, CREATE_UNICODE_ENVIRONMENT, CreateProcessW,
    DETACHED_PROCESS, GetExitCodeProcess, INFINITE, PROCESS_INFORMATION, STARTF_USESHOWWINDOW,
    STARTF_USESTDHANDLES, STARTUPINFOW, TerminateProcess, WaitForSingleObject,
};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, SW_HIDE, WM_CLOSE};
use windows::core::{PCWSTR, PWSTR};

use crate::process_wait_tests::run_wait;

/// The role of this test binary as a child: `wait` runs the wait, `break` and `close` send that event to the console of the
/// process `TARGET`.
const ROLE: &str = "SOKSAK_PROCESS_WAIT_SIGNAL_ROLE";

/// The process ID of the waiting child, whose console the sending child attaches to.
const TARGET: &str = "SOKSAK_PROCESS_WAIT_SIGNAL_TARGET";

/// The line that the waiting child writes to its standard output when the wait of the platform began.
const WAIT_BEGAN: &str = "wait began";

/// The start of the line that holds the answer of the wait as JSON.
const ANSWER: &str = "answer ";

/// The name of this test, which each child runs alone.
fn test_name() -> String {
    let module = module_path!();
    let module = module.split_once("::").map_or(module, |(_, rest)| rest);
    format!("{module}::process_wait_ends_by_a_console_event_on_windows")
}

// A Ctrl+Break event and the close of the console end the wait, as SIGINT and SIGTERM. The waiting child writes a line when the
// wait began, at which point the command watches the console events and the wait has not ended; the test then sends the event
// and reads the answer that the child writes after the command returned. The system ends a process when its handler of the
// close event returns, so a child that the close ended before it answered fails the test with its exit code.
// The name of the test names its platform: the darwin, linux and windows modules hold the same test, and a test name has one
// declaration in its crate, which the contract run reads.
// contract: cli.process-wait.signal-ends-the-wait
#[test]
fn process_wait_ends_by_a_console_event_on_windows() {
    match std::env::var(ROLE).as_deref() {
        Ok("wait") => wait_in_the_child(),
        Ok(event) => send_to_the_console(event),
        Err(std::env::VarError::NotPresent) => {}
        Err(error) => panic!("{ROLE}: {error}"),
    }
    for (event, signal) in [("break", "SIGINT"), ("close", "SIGTERM")] {
        let mut child = WaitingChild::start();
        child.read_until_the_wait_began();
        let sent = std::process::Command::new(std::env::current_exe().expect("test executable"))
            .args(["--exact", &test_name(), "--nocapture"])
            .env(ROLE, event)
            .env(TARGET, child.pid.to_string())
            .creation_flags(DETACHED_PROCESS.0)
            .output()
            .expect("start the sending child");
        assert!(
            sent.status.success(),
            "{signal}: the sending child ended with {}: {}",
            sent.status,
            String::from_utf8_lossy(&sent.stderr)
        );
        let (answer, exit_code, stderr) = child.finish();
        let answer = answer.unwrap_or_else(|| {
            panic!("{signal}: the child ended with the exit code {exit_code:#x} before it answered; stderr {stderr:?}")
        });
        assert_eq!(exit_code, 0, "{signal}: stderr {stderr:?}");
        assert_eq!(answer["status"], 1, "{signal}: {answer}");
        assert_eq!(answer["stdout"], "", "{signal}: {answer}");
        assert_eq!(
            answer["stderr"],
            format!("sok: process 1234 wait was interrupted by {signal}\n"),
            "{signal}"
        );
    }
}

/// The waiting child: runs `process wait 1234` with a wait that writes `WAIT_BEGAN` and then does not end, writes the answer of
/// the command and ends.
fn wait_in_the_child() -> ! {
    let (status, stdout, stderr) = run_wait(Box::new(|_pid: i32| {
        println!("{WAIT_BEGAN}");
        loop {
            std::thread::park();
        }
    }));
    let answer = serde_json::json!({"status": status, "stdout": stdout, "stderr": stderr});
    println!("{ANSWER}{answer}");
    std::process::exit(0)
}

/// The sending child, which starts without a console: attaches to the console of the waiting child and sends the Ctrl+Break
/// event to its process group, or closes the window of the console.
fn send_to_the_console(event: &str) -> ! {
    let target: u32 = std::env::var(TARGET)
        .expect("the process of the console")
        .parse()
        .expect("a process ID");
    // SAFETY: the process has no console, and the call attaches it to the console of the target.
    unsafe { AttachConsole(target) }.expect("attach to the console of the waiting child");
    match event {
        // The waiting child leads its process group, whose ID is its process ID.
        // SAFETY: the process is attached to the console of the group.
        "break" => unsafe { GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, target) }
            .expect("send the Ctrl+Break event to the group of the waiting child"),
        "close" => {
            // SAFETY: the process is attached to the console, whose window the call returns.
            let window = unsafe { GetConsoleWindow() };
            assert!(!window.is_invalid(), "the console has no window");
            // The sending child leaves the console first, so the close reaches only the waiting child.
            // SAFETY: the process is attached to a console.
            unsafe { FreeConsole() }.expect("leave the console");
            // SAFETY: the window is the window of the console, which takes WM_CLOSE from another process.
            unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) }
                .expect("close the window of the console");
        }
        other => panic!("{ROLE} {other} is no role"),
    }
    std::process::exit(0)
}

/// The waiting child with its process, its process ID and the read ends of its standard output and error. A child that the test
/// leaves running is terminated when the test fails.
struct WaitingChild {
    process: OwnedHandle,
    pid: u32,
    stdout: BufReader<PipeReader>,
    stderr: Option<std::thread::JoinHandle<String>>,
    ended: bool,
}

impl WaitingChild {
    /// Starts this test binary in the role `wait` with a hidden console of its own (CREATE_NEW_CONSOLE with SW_HIDE) as the
    /// leader of a new process group. `std::process::Command` sets no show state, so the console window of its child would show
    /// and take the activation; the start calls CreateProcessW with the startup information itself.
    fn start() -> WaitingChild {
        let (stdout_read, stdout_write) = std::io::pipe().expect("stdout pipe");
        let (stderr_read, stderr_write) = std::io::pipe().expect("stderr pipe");
        let input = std::fs::File::open("NUL").expect("open NUL");
        let streams = [
            HANDLE(input.as_raw_handle()),
            HANDLE(stdout_write.as_raw_handle()),
            HANDLE(stderr_write.as_raw_handle()),
        ];
        for handle in streams {
            // SAFETY: the handle is an open handle of this process.
            unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT.0, HANDLE_FLAG_INHERIT) }
                .expect("make a stream of the child inheritable");
        }
        let executable = std::env::current_exe().expect("test executable");
        let mut line: Vec<u16> = format!(
            "\"{}\" --exact {} --nocapture",
            executable.display(),
            test_name()
        )
        .encode_utf16()
        .chain([0])
        .collect();
        let mut environment: Vec<u16> = Vec::new();
        for (name, value) in std::env::vars_os().filter(|(name, _)| name != ROLE) {
            environment.extend(name.encode_wide());
            environment.push(u16::from(b'='));
            environment.extend(value.encode_wide());
            environment.push(0);
        }
        environment.extend(format!("{ROLE}=wait").encode_utf16());
        environment.extend([0, 0]);
        let startup = STARTUPINFOW {
            cb: std::mem::size_of::<STARTUPINFOW>() as u32,
            dwFlags: STARTF_USESTDHANDLES | STARTF_USESHOWWINDOW,
            wShowWindow: SW_HIDE.0 as u16,
            hStdInput: streams[0],
            hStdOutput: streams[1],
            hStdError: streams[2],
            ..Default::default()
        };
        let mut information = PROCESS_INFORMATION::default();
        // SAFETY: the command line, the environment block and the startup information live during the call, which writes the
        // information of the new process.
        unsafe {
            CreateProcessW(
                PCWSTR::null(),
                Some(PWSTR(line.as_mut_ptr())),
                None,
                None,
                true,
                CREATE_NEW_CONSOLE | CREATE_NEW_PROCESS_GROUP | CREATE_UNICODE_ENVIRONMENT,
                Some(environment.as_ptr().cast::<c_void>()),
                PCWSTR::null(),
                &startup,
                &mut information,
            )
        }
        .expect("start the waiting child");
        // SAFETY: CreateProcessW returned the handles of the new process and thread, which this process owns from here.
        let (process, thread) = unsafe {
            (
                OwnedHandle::from_raw_handle(information.hProcess.0),
                OwnedHandle::from_raw_handle(information.hThread.0),
            )
        };
        drop(thread);
        // The child holds the write ends, so the reads end at its end.
        drop((input, stdout_write, stderr_write));
        let mut stderr_read = stderr_read;
        let stderr = std::thread::spawn(move || {
            let mut text = String::new();
            stderr_read
                .read_to_string(&mut text)
                .expect("read the standard error of the child");
            text
        });
        WaitingChild {
            process,
            pid: information.dwProcessId,
            stdout: BufReader::new(stdout_read),
            stderr: Some(stderr),
            ended: false,
        }
    }

    /// Reads the standard output of the child up to the line `WAIT_BEGAN`; the lines of the test harness come before it.
    fn read_until_the_wait_began(&mut self) {
        let mut line = String::new();
        loop {
            line.clear();
            let read = self
                .stdout
                .read_line(&mut line)
                .expect("read the standard output of the child");
            assert!(read != 0, "the child ended before its wait began");
            if line.trim_end() == WAIT_BEGAN {
                return;
            }
        }
    }

    /// Reads the rest of the standard output and waits for the end of the child: the answer of the wait, the exit code of the
    /// child and its standard error.
    fn finish(&mut self) -> (Option<serde_json::Value>, u32, String) {
        let mut rest = String::new();
        self.stdout
            .read_to_string(&mut rest)
            .expect("read the standard output of the child");
        let process = HANDLE(self.process.as_raw_handle());
        // SAFETY: the handle is the open handle of the child.
        let waited = unsafe { WaitForSingleObject(process, INFINITE) };
        assert_eq!(waited.0, 0, "wait for the end of the child");
        self.ended = true;
        let mut exit_code = 0u32;
        // SAFETY: the child ended, and the call writes its exit code.
        unsafe { GetExitCodeProcess(process, &mut exit_code) }.expect("the exit code of the child");
        let stderr = self
            .stderr
            .take()
            .expect("the reader of the standard error")
            .join()
            .expect("the standard error of the child");
        let answer = rest
            .lines()
            .find_map(|line| line.strip_prefix(ANSWER))
            .map(|json| serde_json::from_str(json).expect("the answer is JSON"));
        (answer, exit_code, stderr)
    }
}

impl Drop for WaitingChild {
    fn drop(&mut self) {
        if !self.ended {
            // A test that failed before the end of the child leaves no waiting process; the failure is that of the test.
            // SAFETY: the handle is the open handle of the child.
            if let Err(error) = unsafe { TerminateProcess(HANDLE(self.process.as_raw_handle()), 1) }
            {
                eprintln!("cannot terminate the waiting child {}: {error}", self.pid);
            }
        }
    }
}

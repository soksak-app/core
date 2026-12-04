//! The named pipe of the endpoint, the process of a connection and the entry of a process in the process table
//! (docs/spec/endpoint.md#transport, docs/spec/sidecars.md#process-identity), read from a real pipe and a real child process.

use std::io::{Read, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use soksak_sok::platform::pipe::PipeConnection;
use windows::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::{GetSecurityInfo, SE_KERNEL_OBJECT};
use windows::Win32::Security::{
    ACCESS_ALLOWED_ACE, ACL, DACL_SECURITY_INFORMATION, EqualSid, GetAce,
    GetSecurityDescriptorControl, GetTokenInformation, PSECURITY_DESCRIPTOR, PSID,
    SE_DACL_PROTECTED, TOKEN_QUERY, TOKEN_USER, TokenUser,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

use super::super::super::{Connection, Listener, Platform};
use super::super::Windows;

/// The type of an ACCESS_ALLOWED_ACE in its header (`ACCESS_ALLOWED_ACE_TYPE` of winnt.h).
const ACCESS_ALLOWED_ACE_TYPE: u8 = 0;

/// Opens the pipe address as a client, as the sok opens the endpoint.
fn connect(address: &str) -> PipeConnection {
    PipeConnection::open(address).unwrap()
}

/// The TOKEN_USER of the token of this process, in a buffer of u64 that aligns it, read here so the test does not take the user
/// from the code that it checks.
fn token_user() -> Vec<u64> {
    let mut token = HANDLE::default();
    // SAFETY: GetCurrentProcess returns a pseudo handle; token receives a new handle that is owned below.
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) }.unwrap();
    // SAFETY: token is the handle that OpenProcessToken opened, and nothing else owns it.
    let token = unsafe { OwnedHandle::from_raw_handle(token.0) };
    let mut length = 0u32;
    // SAFETY: a call without a buffer only writes length; it answers ERROR_INSUFFICIENT_BUFFER.
    let first = unsafe {
        GetTokenInformation(
            HANDLE(token.as_raw_handle()),
            TokenUser,
            None,
            0,
            &mut length,
        )
    };
    assert_eq!(
        first.map_err(|error| error.code()),
        Err(ERROR_INSUFFICIENT_BUFFER.to_hresult())
    );
    let mut buffer = vec![0u64; (length as usize).div_ceil(8)];
    // SAFETY: buffer holds length bytes, aligned for TOKEN_USER.
    unsafe {
        GetTokenInformation(
            HANDLE(token.as_raw_handle()),
            TokenUser,
            Some(buffer.as_mut_ptr().cast()),
            length,
            &mut length,
        )
    }
    .unwrap();
    buffer
}

/// Opens the endpoint pipe of an application name of this test and its connection from a client of this process.
fn listen_for_test(application: &str) -> (Box<dyn Listener>, PipeConnection, Box<dyn Connection>) {
    let folder = crate::test_folder::Folder::new();
    let listener = Windows.endpoint_listen(folder.path(), application).unwrap();
    assert_eq!(listener.transport(), "pipe");
    assert_eq!(
        listener.address(),
        format!(r"\\.\pipe\soksak-{application}-{}", std::process::id())
    );
    let client = connect(&listener.address());
    let connection = listener.accept().unwrap();
    (listener, client, connection)
}

/// FRAME_COUNT and FRAME_SIZE make each direction carry 4 MiB, far over the buffer of the pipe, so a write that waits for a
/// read of the other direction never ends.
const FRAME_COUNT: usize = 64;
const FRAME_SIZE: usize = 64 << 10;

/// Writes FRAME_COUNT frames of the endpoint framing whose bytes are mark.
fn send_frames(mut writer: Box<dyn Write + Send>, mark: u8) -> Result<(), String> {
    let mut frame = (FRAME_SIZE as u32).to_be_bytes().to_vec();
    frame.extend(std::iter::repeat_n(mark, FRAME_SIZE));
    for _ in 0..FRAME_COUNT {
        writer
            .write_all(&frame)
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

/// Reads FRAME_COUNT frames and checks that each holds FRAME_SIZE bytes of mark.
fn receive_frames(mut reader: Box<dyn Read + Send>, mark: u8) -> Result<(), String> {
    for index in 0..FRAME_COUNT {
        let mut length = [0u8; 4];
        reader
            .read_exact(&mut length)
            .map_err(|error| error.to_string())?;
        let mut body = vec![0u8; u32::from_be_bytes(length) as usize];
        reader
            .read_exact(&mut body)
            .map_err(|error| error.to_string())?;
        if body.len() != FRAME_SIZE || body.iter().any(|byte| *byte != mark) {
            return Err(format!(
                "frame {index} holds {} bytes that are not all {mark}",
                body.len()
            ));
        }
    }
    Ok(())
}

/// A connection as a writer or a reader of a thread.
struct End(Box<dyn Connection>);

impl Read for End {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        self.0.read(buffer)
    }
}

impl Write for End {
    fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
        self.0.write(buffer)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.0.flush()
    }
}

// contract: platform.windows.endpoint.pipe-carries-frames-both-ways
#[test]
fn the_endpoint_pipe_carries_frames_both_ways_at_once() {
    let (listener, client, connection) = listen_for_test("test-frames");
    let (sent, results) = mpsc::channel();
    let ends = [
        (End(client.try_clone().unwrap()), b'c', true),
        (End(connection.try_clone().unwrap()), b'h', true),
        (End(connection.try_clone().unwrap()), b'c', false),
        (End(client.try_clone().unwrap()), b'h', false),
    ];
    for (end, mark, writes) in ends {
        let sent = sent.clone();
        std::thread::spawn(move || {
            let result = if writes {
                send_frames(Box::new(end), mark)
            } else {
                receive_frames(Box::new(end), mark)
            };
            sent.send(result).unwrap();
        });
    }
    for _ in 0..4 {
        let result = results
            .recv_timeout(Duration::from_secs(30))
            .expect("the frames of the two directions did not pass within 30 s");
        assert_eq!(result, Ok(()));
    }
    listener.remove();
}

// contract: platform.windows.endpoint.pipe-allows-only-the-current-user
#[test]
fn the_endpoint_pipe_allows_only_the_current_user() {
    let (listener, client, _connection) = listen_for_test("test-access");
    let mut dacl: *mut ACL = std::ptr::null_mut();
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    // SAFETY: the client handle is open; dacl points into descriptor, which LocalFree releases below.
    let read = unsafe {
        GetSecurityInfo(
            HANDLE(client.as_raw_handle()),
            SE_KERNEL_OBJECT,
            DACL_SECURITY_INFORMATION,
            None,
            None,
            Some(&mut dacl),
            None,
            Some(&mut descriptor),
        )
    };
    assert!(read.is_ok(), "GetSecurityInfo: {read:?}");
    let mut control = 0u16;
    let mut revision = 0u32;
    // SAFETY: descriptor is the descriptor that GetSecurityInfo returned.
    unsafe { GetSecurityDescriptorControl(descriptor, &mut control, &mut revision) }.unwrap();
    assert_ne!(
        control & SE_DACL_PROTECTED.0,
        0,
        "the DACL is not protected"
    );
    assert!(!dacl.is_null(), "the pipe has no DACL");
    // SAFETY: dacl points to the DACL of descriptor.
    assert_eq!(
        unsafe { (*dacl).AceCount },
        1,
        "the DACL has another number of entries than one"
    );
    let mut ace: *mut core::ffi::c_void = std::ptr::null_mut();
    // SAFETY: the DACL has the entry 0.
    unsafe { GetAce(dacl, 0, &mut ace) }.unwrap();
    let ace = ace.cast::<ACCESS_ALLOWED_ACE>();
    // SAFETY: ace points to the entry 0 of the DACL, whose SID starts at SidStart.
    let (kind, sid) = unsafe {
        (
            (*ace).Header.AceType,
            PSID((&raw mut (*ace).SidStart).cast()),
        )
    };
    assert_eq!(kind, ACCESS_ALLOWED_ACE_TYPE, "the entry does not allow");
    let user = token_user();
    // SAFETY: the buffer starts with the TOKEN_USER that GetTokenInformation wrote, whose SID lies in the buffer.
    let user_sid = unsafe { (*user.as_ptr().cast::<TOKEN_USER>()).User.Sid };
    // SAFETY: both SIDs are valid.
    assert!(
        unsafe { EqualSid(sid, user_sid) }.is_ok(),
        "the entry is for another SID than the user"
    );
    // SAFETY: descriptor was allocated by GetSecurityInfo with LocalAlloc.
    unsafe { LocalFree(Some(HLOCAL(descriptor.0))) };
    listener.remove();
}

// contract: platform.windows.endpoint.pipe-allows-only-the-current-user
#[test]
fn a_second_endpoint_of_the_same_name_is_refused() {
    let (listener, _client, _connection) = listen_for_test("test-twice");
    let folder = crate::test_folder::Folder::new();
    assert!(
        Windows
            .endpoint_listen(folder.path(), "test-twice")
            .is_err(),
        "a second listener of the same pipe name was created"
    );
    listener.remove();
}

// contract: platform.windows.endpoint.pipe-carries-frames-both-ways
#[test]
fn closing_ends_the_read_and_keeps_the_written_bytes() {
    let (listener, mut client, connection) = listen_for_test("test-close");
    let mut reader = connection.try_clone().unwrap();
    let (sent, read) = mpsc::channel();
    std::thread::spawn(move || {
        let mut buffer = [0u8; 16];
        sent.send(reader.read(&mut buffer).map_err(|error| error.to_string()))
            .unwrap();
    });
    let mut writer = connection.try_clone().unwrap();
    writer.write_all(b"last").unwrap();
    assert_eq!(connection.close(), Ok(()));
    assert_eq!(
        read.recv_timeout(Duration::from_secs(5))
            .expect("the close did not end the read"),
        Ok(0)
    );
    // Closing a closed connection again is not a failure.
    assert_eq!(connection.close(), Ok(()));
    drop((writer, connection));
    // The client reads the bytes that the host wrote before the close, then the end of the stream.
    let mut received = Vec::new();
    client.read_to_end(&mut received).unwrap();
    assert_eq!(received, b"last");
    listener.remove();
}

// contract: platform.windows.endpoint.pipe-carries-frames-both-ways
#[test]
fn removing_the_listener_ends_the_accept() {
    let folder = crate::test_folder::Folder::new();
    let listener: std::sync::Arc<dyn Listener> = Windows
        .endpoint_listen(folder.path(), "test-remove")
        .unwrap()
        .into();
    let accepting = std::sync::Arc::clone(&listener);
    let (sent, accepted) = mpsc::channel();
    std::thread::spawn(move || sent.send(accepting.accept().map(|_| ())).unwrap());
    listener.remove();
    let result = accepted
        .recv_timeout(Duration::from_secs(5))
        .expect("the remove did not end the accept");
    assert!(
        result.is_err(),
        "the accept after the remove returned a connection"
    );
}

// contract: sidecars.process-identity.reads-the-peer-process-from-the-socket
#[test]
fn the_peer_process_is_the_process_that_connected() {
    let (listener, _client, connection) = listen_for_test("test-peer");
    assert_eq!(connection.peer_process(), Ok(std::process::id()));
    listener.remove();
}

// contract: sidecars.process-identity.reads-the-parent-and-the-start-time
#[test]
fn the_process_entry_holds_the_parent_and_the_start_time() {
    let now = || {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
    };
    let before = now();
    let shell = std::env::var("ComSpec").unwrap();
    let mut child = Command::new(shell)
        .args(["/c", "pause"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let entry = Windows.process_entry(child.id());
    let after = now();
    drop(child.stdin.take());
    child.wait().unwrap();
    let entry = entry.unwrap().expect("the child is in the process table");
    assert_eq!(entry.parent, std::process::id());
    // The creation time is a reading of the system time, which can advance in steps of 15.6 ms, the default interval of the
    // timer interrupt, so it can be up to one step before the earlier reading of the test.
    assert!(
        (before - 16..=after).contains(&entry.started),
        "started {} is not between {before} and {after}",
        entry.started
    );
    assert_eq!(Windows.process_entry(0), Ok(None));
}

/// The process number of the System process of Windows, which runs as the account SYSTEM on every Windows.
const SYSTEM_PROCESS: u32 = 4;

// contract: sidecars.process-identity.reads-the-parent-and-the-start-time
#[test]
fn the_process_entry_reads_a_process_of_another_user() {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;
    let entry = Windows
        .process_entry(SYSTEM_PROCESS)
        .unwrap()
        .expect("the System process is in the process table");
    assert_eq!(entry.parent, 0);
    assert!(
        (1..=now).contains(&entry.started),
        "started {} is not before {now}",
        entry.started
    );
}

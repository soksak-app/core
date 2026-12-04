#![cfg(windows)]

#[path = "../../support/folder.rs"]
mod folder;

use std::io::Write;
use std::time::Duration;

use folder::Folder;
use soksak_sok::platform;

// contract: platform.private.answers-by-its-implementation
#[test]
fn the_key_names_windows_and_the_architecture() {
    let key = platform::current()
        .expect("select platform")
        .key()
        .expect("key");
    let want = match std::env::consts::ARCH {
        "x86_64" => "windows-x64",
        "aarch64" => "windows-arm64",
        other => panic!("no key for {other}"),
    };
    assert_eq!(key, want);
}

// contract: platform.private.answers-by-its-implementation
#[test]
fn the_monotonic_clock_advances() {
    let platform = platform::current().expect("select platform");
    let first = platform.monotonic_nanos().expect("first read");
    std::thread::sleep(Duration::from_millis(20));
    let second = platform.monotonic_nanos().expect("second read");
    assert!(
        first > 0 && second >= first + 10_000_000,
        "the clock read {first} and then {second} after 20 ms"
    );
}

// contract: endpoint.process.lock-mode-0600
#[test]
fn a_lock_excludes_another_open_file_until_its_close() {
    let folder = Folder::new("lock");
    let path = folder.path().join("sok.jsonl.idx");
    let platform = platform::current().expect("select platform");
    let holder = platform.open_index(&path).expect("open holder");
    platform.lock_file(&holder).expect("lock holder");
    let other = platform.open_index(&path).expect("open other");
    assert!(
        other.try_lock().is_err(),
        "a second open file took the held lock"
    );
    assert!(
        platform.same_file(&other, &path).expect("same file"),
        "the open index is not the file at its path"
    );
    let (sender, waited) = std::sync::mpsc::channel();
    let waiter = std::thread::spawn(move || {
        let result = platform::current()
            .expect("select platform")
            .lock_file(&other);
        sender.send(result).expect("send the result");
        other
    });
    assert!(
        waited.recv_timeout(Duration::from_millis(100)).is_err(),
        "the wait for the held lock ended before its release"
    );
    platform.close_file(holder, &path).expect("close holder");
    waited
        .recv()
        .expect("the wait answers")
        .expect("lock after the release");
    let other = waiter.join().expect("waiter");
    let renamed = folder.path().join("renamed.idx");
    std::fs::rename(&path, &renamed).expect("rename the open index");
    assert!(
        !platform.same_file(&other, &path).expect("same file"),
        "a missing path names the open file"
    );
    std::fs::write(&path, "").expect("create another file at the path");
    assert!(
        !platform.same_file(&other, &path).expect("same file"),
        "another file at the path names the open file"
    );
    assert!(
        platform.same_file(&other, &renamed).expect("same file"),
        "the renamed path does not name the open file"
    );
}

// contract: endpoint.process.lock-mode-0600
#[test]
fn a_held_process_lock_keeps_its_owner_readable() {
    let folder = Folder::new("process-lock");
    let path = folder.path().join("process.lock");
    let platform = platform::current().expect("select platform");
    let holder = platform.open_process_lock_file(&path).expect("open holder");
    assert!(
        platform.try_lock_file(&holder, &path).expect("first lock"),
        "the first open file did not take the free process lock"
    );
    (&holder)
        .write_all(br#"{"pid":1}"#)
        .expect("write the owner");
    let other = platform.open_process_lock_file(&path).expect("open other");
    assert!(
        !platform.try_lock_file(&other, &path).expect("second lock"),
        "a second open file took the held process lock"
    );
    assert_eq!(
        std::fs::read(&path).expect("read the owner of the held lock"),
        br#"{"pid":1}"#
    );
}

// contract: cli.plugin.writing-commands-own-the-configuration
#[test]
fn a_writing_command_beside_a_held_process_lock_names_its_owner() {
    let config = Folder::new("process-lock-held");
    let path = config.path().join("process.lock");
    let platform = platform::current().expect("select platform");
    let holder = platform.open_process_lock_file(&path).expect("open holder");
    assert!(
        platform.try_lock_file(&holder, &path).expect("lock"),
        "the holder did not take the free process lock"
    );
    let owner = format!(r#"{{"pid":{},"boot":"1-1"}}"#, std::process::id());
    (&holder)
        .write_all(owner.as_bytes())
        .expect("write the owner");
    let args: Vec<String> = ["plugin", "disable", "probe", "--config-dir", config.text()]
        .iter()
        .map(|arg| arg.to_string())
        .collect();
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    let options = soksak_sok::Options {
        identifier: "com.soksak.test",
        core_version: "0.0.2",
        config_dir_variable: None,
    };
    let code = soksak_sok::run(&args, &mut stdout, &mut stderr, &options);
    let stderr = String::from_utf8(stderr).expect("stderr is UTF-8");
    assert_eq!(code, 1, "{stderr}");
    assert_eq!(
        stderr,
        format!(
            "sok: configuration directory {} is already owned by process {}\n",
            config.text(),
            std::process::id()
        )
    );
}

// contract: platform.private.answers-by-its-implementation
#[test]
fn the_temporary_folder_is_on_a_writable_volume_and_the_configuration_is_in_app_data() {
    let folder = Folder::new("volume");
    let platform = platform::current().expect("select platform");
    assert!(
        !platform
            .read_only_volume(folder.path())
            .expect("read the volume"),
        "the temporary folder is on a read-only volume"
    );
    let app_data = std::env::var_os("AppData").expect("AppData is set");
    assert_eq!(
        platform.config_dir().expect("configuration folder"),
        std::path::PathBuf::from(app_data)
    );
}

// contract: platform.private.answers-by-its-implementation
#[test]
fn set_executable_clears_the_read_only_attribute() {
    let folder = Folder::new("modes");
    let path = folder.path().join("program.exe");
    std::fs::write(&path, "").expect("create");
    let mut permissions = std::fs::metadata(&path).expect("metadata").permissions();
    permissions.set_readonly(true);
    std::fs::set_permissions(&path, permissions).expect("read-only");
    let platform = platform::current().expect("select platform");
    platform.set_executable(&path, true).expect("set");
    let metadata = std::fs::metadata(&path).expect("metadata");
    assert!(
        !metadata.permissions().readonly(),
        "the file stayed read-only"
    );
    assert!(
        platform.executable(&path, &metadata).expect("PATHEXT"),
        "a regular file with the extension .exe is no program"
    );
}

// contract: platform.windows.file-mode.program-extensions
#[test]
fn a_program_is_a_regular_file_with_an_extension_of_pathext() {
    let folder = Folder::new("programs");
    let platform = platform::current().expect("select platform");
    // The program extensions of every Windows system hold .EXE and .CMD and no .TXT, also when PATHEXT is not set.
    for (name, want) in [
        ("sok.exe", true),
        ("run.CMD", true),
        ("sok", false),
        ("notes.txt", false),
    ] {
        let path = folder.path().join(name);
        std::fs::write(&path, "").expect("create");
        let metadata = std::fs::metadata(&path).expect("metadata");
        assert_eq!(
            platform.executable(&path, &metadata).expect("PATHEXT"),
            want,
            "{name}"
        );
    }
    let directory = folder.path().join("bin.exe");
    std::fs::create_dir(&directory).expect("directory");
    let metadata = std::fs::metadata(&directory).expect("metadata");
    assert!(
        !platform.executable(&directory, &metadata).expect("PATHEXT"),
        "a directory is a program"
    );
}

// contract: platform.windows.file-mode.program-extensions
#[test]
fn the_program_name_drops_a_program_extension() {
    let platform = platform::current().expect("select platform");
    // The program extensions of every Windows system hold .EXE and no .TXT, also when PATHEXT is not set.
    for (path, want) in [
        (r"C:\bin\sok.exe", "sok"),
        (r"C:\bin\sok.EXE", "sok"),
        (r"C:\bin\sok", "sok"),
        (r"C:\bin\sok.txt", "sok.txt"),
    ] {
        assert_eq!(
            platform
                .program_name(std::path::Path::new(path))
                .expect("PATHEXT")
                .as_deref(),
            Some(want),
            "{path}"
        );
    }
}

// contract: platform.windows.file-mode.program-extensions
#[test]
fn the_program_file_names_follow_pathext() {
    let platform = platform::current().expect("select platform");
    // The program extensions of every Windows system begin with .COM and .EXE, also when PATHEXT is not set.
    let names = platform.program_file_names("sok").expect("PATHEXT");
    assert_eq!(
        names.get(..2),
        Some(&["sok.com".to_string(), "sok.exe".to_string()][..]),
        "{names:?}"
    );
    assert_eq!(
        platform.program_file_names("sok.exe"),
        Ok(vec!["sok.exe".to_string()])
    );
}

/// A pipe name of this test process that no other test takes.
fn test_pipe_name(test: &str) -> String {
    format!(r"\\.\pipe\soksak-sok-test-{test}-{}", std::process::id())
}

// The sok connects to the named pipe of the endpoint: endpoint.json of Windows has the transport pipe, the connection carries
// the bytes of both ends, and the closer of a clone ends a read that waits on another thread.
// contract: platform.private.answers-by-its-implementation
#[test]
fn the_endpoint_connection_is_the_named_pipe() {
    use std::io::Read;
    let platform = platform::current().expect("select platform");
    assert_eq!(platform.endpoint_transport(), ("pipe", "named pipes"));
    let name = test_pipe_name("connection");
    let listener = platform::pipe::PipeListener::create(&name).expect("create the pipe");
    let server = std::thread::spawn(move || {
        let mut connection = listener.accept().expect("accept");
        let mut request = [0u8; 4];
        connection
            .read_exact(&mut request)
            .expect("read the request");
        connection.write_all(b"pong").expect("write the answer");
        request
    });
    let mut client = platform.connect(&name).expect("connect to the pipe");
    client.write_all(b"ping").expect("write the request");
    let mut answer = [0u8; 4];
    client.read_exact(&mut answer).expect("read the answer");
    assert_eq!(&answer, b"pong");
    assert_eq!(&server.join().expect("the server"), b"ping");
    // The server end is gone, so the client reads the end of the stream.
    assert_eq!(client.read(&mut answer).expect("read the end"), 0);
    client.close().expect("close the connection");
}

// The closer of the connection ends a read that waits on another thread with the end of the stream.
// contract: platform.private.answers-by-its-implementation
#[test]
fn the_closer_ends_a_waiting_read_of_the_endpoint_connection() {
    use std::io::Read;
    let platform = platform::current().expect("select platform");
    let name = test_pipe_name("closer");
    let listener = platform::pipe::PipeListener::create(&name).expect("create the pipe");
    let (held, hold) = std::sync::mpsc::channel::<()>();
    let server = std::thread::spawn(move || {
        let connection = listener.accept().expect("accept");
        // The server keeps its end open and writes nothing until the test ends.
        hold.recv().expect("the end of the test");
        drop(connection);
    });
    let client = platform.connect(&name).expect("connect to the pipe");
    let mut reader = client.try_clone().expect("clone the connection");
    let reading = std::thread::spawn(move || {
        let mut buffer = [0u8; 1];
        reader.read(&mut buffer)
    });
    // A read that starts after the close also reads the end of the stream, so the order of the two threads does not matter.
    client.closer().expect("the closer")().expect("close");
    assert_eq!(
        reading.join().expect("the reader").expect("the read"),
        0,
        "the closed connection reads the end of the stream"
    );
    held.send(()).expect("end the server");
    server.join().expect("the server");
}

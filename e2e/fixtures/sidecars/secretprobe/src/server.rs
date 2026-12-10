// The process of the service (docs/spec/persistent-services.md#service-transport): it takes the exclusive lock of its service
// folder, listens on a socket in a private short temporary folder, publishes endpoint.json `{protocol, pid, socket, token}` with
// mode 0600 and prints the same line when the listener is ready. It exits after a shutdown once no client remains, on SIGTERM or
// SIGINT, and when its service folder or endpoint.json is removed or names another service; each exit closes the sessions and
// removes the endpoint (while it names this process) and the socket folder.
use std::ffi::CString;
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde_json::{Value, json};

use crate::platform::{Change, Watch, random_bytes};
use crate::record;
use crate::service::{Conn, Service};

struct Shared {
    service: Mutex<Service>,
    endpoint: PathBuf,
    socket_dir: PathBuf,
    pid: u32,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    // default: a lock that a panicking thread poisoned still holds whole state, and the panic ends the process anyway.
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn random_hex(bytes: usize) -> Result<String, String> {
    let mut buffer = vec![0u8; bytes];
    random_bytes(&mut buffer)?;
    Ok(buffer.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Whether endpoint.json names this process.
fn names_self(endpoint: &Path, pid: u32) -> bool {
    std::fs::read(endpoint)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .and_then(|value| value.get("pid").and_then(Value::as_u64))
        == Some(u64::from(pid))
}

/// Ends the service: closes every session, removes the endpoint and the socket folder, and records the exit.
fn exit(shared: &Shared, cause: &str) -> ! {
    let failures = lock(&shared.service).close_all();
    for failure in &failures {
        record("error", "exit", failure);
    }
    if names_self(&shared.endpoint, shared.pid)
        && let Err(error) = std::fs::remove_file(&shared.endpoint)
    {
        record(
            "error",
            "exit",
            &format!("{}: {error}", shared.endpoint.display()),
        );
    }
    if let Err(error) = std::fs::remove_dir_all(&shared.socket_dir) {
        record(
            "error",
            "exit",
            &format!("{}: {error}", shared.socket_dir.display()),
        );
    }
    record("info", "exit", cause);
    std::process::exit(if failures.is_empty() { 0 } else { 1 });
}

/// Writes the lines of a handled message in order. A connection that cannot be written ends, and its reader sees the end.
fn deliver(writer: &mut UnixStream, conn: Conn, lines: &[Value]) {
    for line in lines {
        let mut text = line.to_string();
        text.push('\n');
        if let Err(error) = writer.write_all(text.as_bytes()) {
            record("error", "write", &format!("connection {conn}: {error}"));
            return;
        }
    }
}

fn serve(shared: Arc<Shared>, conn: Conn, stream: UnixStream) {
    let mut writer = match stream.try_clone() {
        Ok(writer) => writer,
        Err(error) => {
            record("error", "accept", &format!("connection {conn}: {error}"));
            return;
        }
    };
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) if !line.ends_with('\n') => break,
            Ok(_) => {
                // The lines are written under the service lock, so the replies of one connection keep the order of its requests.
                let mut service = lock(&shared.service);
                let handled = service.line(conn, line.trim_end_matches('\n'));
                deliver(&mut writer, conn, &handled.lines);
                drop(service);
                if handled.close {
                    // default: a connection that already ended needs no shutdown.
                    let _ = writer.shutdown(std::net::Shutdown::Both);
                    break;
                }
            }
            Err(error) => {
                record("error", "read", &format!("connection {conn}: {error}"));
                break;
            }
        }
    }
    let exit_due = lock(&shared.service).connection_closed(conn);
    if exit_due {
        exit(&shared, "shutdown");
    }
}

/// Waits for SIGTERM, SIGINT and changes of the service folder, and ends the service when one ends its run.
fn watch(shared: Arc<Shared>, dir: PathBuf, mut watch: Watch) {
    loop {
        match watch.next() {
            Ok(Change::Signal(name)) => exit(&shared, name),
            Ok(Change::Folder) => {
                if !dir.is_dir() {
                    exit(&shared, "the service folder was removed");
                }
                if !names_self(&shared.endpoint, shared.pid) {
                    exit(
                        &shared,
                        "endpoint.json was removed or names another service",
                    );
                }
            }
            Err(error) => exit(&shared, &error),
        }
    }
}

pub fn run(service_dir: &Path) -> Result<(), String> {
    let pid = std::process::id();
    let lock_path = service_dir.join("lock");
    let lock_file: File = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(0o600)
        .open(&lock_path)
        .map_err(|error| format!("{}: {error}", lock_path.display()))?;
    // SAFETY: the descriptor is open for the life of the process, which keeps the lock.
    if unsafe { libc::flock(lock_file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Err(format!(
            "{}: another service holds the lock",
            service_dir.display()
        ));
    }
    // The lock lives as long as the process.
    std::mem::forget(lock_file);
    // The watch takes the signals before any thread starts (platform/<os>/watch.rs).
    let watched = Watch::open(service_dir)?;

    // The socket folder lies in the temporary folder that TMPDIR names, so the folder of a test run holds it and removes it with
    // that run also when the sidecar is killed.
    let template = CString::new(
        std::env::temp_dir()
            .join("secretprobe.XXXXXX")
            .into_os_string()
            .into_vec(),
    )
    .map_err(|error| format!("the socket folder template: {error}"))?;
    let mut template = template.into_bytes_with_nul();
    // SAFETY: the template is a writable NUL-terminated buffer that mkdtemp fills in place.
    if unsafe { libc::mkdtemp(template.as_mut_ptr().cast()) }.is_null() {
        return Err(format!("mkdtemp: {}", std::io::Error::last_os_error()));
    }
    template.pop();
    let socket_dir = PathBuf::from(String::from_utf8(template).map_err(|error| error.to_string())?);
    std::fs::set_permissions(&socket_dir, std::fs::Permissions::from_mode(0o700))
        .map_err(|error| format!("{}: {error}", socket_dir.display()))?;
    let socket = socket_dir.join("s");
    let listener =
        UnixListener::bind(&socket).map_err(|error| format!("{}: {error}", socket.display()))?;
    std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(0o600))
        .map_err(|error| format!("{}: {error}", socket.display()))?;

    let token = random_hex(32)?;
    let executable =
        std::env::current_exe().map_err(|error| format!("current executable: {error}"))?;
    let service = Service::new(crate::VERSION.to_string(), token.clone(), pid, executable);
    let endpoint = service_dir.join("endpoint.json");
    let shared = Arc::new(Shared {
        service: Mutex::new(service),
        endpoint: endpoint.clone(),
        socket_dir,
        pid,
    });

    let line =
        json!({"protocol": 1, "pid": pid, "socket": socket.display().to_string(), "token": token})
            .to_string();
    let next = service_dir.join("endpoint.json.next");
    let mut file = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .mode(0o600)
        .open(&next)
        .map_err(|error| format!("{}: {error}", next.display()))?;
    file.write_all(line.as_bytes())
        .map_err(|error| format!("{}: {error}", next.display()))?;
    drop(file);
    std::fs::rename(&next, &endpoint)
        .map_err(|error| format!("{}: {error}", endpoint.display()))?;
    let mut stdout = std::io::stdout();
    stdout
        .write_all(format!("{line}\n").as_bytes())
        .map_err(|error| format!("ready line: {error}"))?;
    stdout
        .flush()
        .map_err(|error| format!("ready line: {error}"))?;
    // The host reads only the ready line, and the service outlives the host that started it, so later output goes nowhere.
    let null = OpenOptions::new()
        .write(true)
        .open("/dev/null")
        .map_err(|error| format!("/dev/null: {error}"))?;
    // SAFETY: both descriptors are open; dup2 replaces the standard output.
    if unsafe { libc::dup2(null.as_raw_fd(), libc::STDOUT_FILENO) } < 0 {
        return Err(format!(
            "standard output to /dev/null: {}",
            std::io::Error::last_os_error()
        ));
    }
    record(
        "info",
        "start",
        &format!(
            "version {} pid {pid} endpoint {}",
            crate::VERSION,
            endpoint.display()
        ),
    );

    let shared_watch = Arc::clone(&shared);
    let dir = service_dir.to_path_buf();
    std::thread::spawn(move || watch(shared_watch, dir, watched));
    let next_conn = AtomicU64::new(0);
    for stream in listener.incoming() {
        let stream = match stream {
            Ok(stream) => stream,
            Err(error) => {
                record("error", "accept", &error.to_string());
                continue;
            }
        };
        let conn = next_conn.fetch_add(1, Ordering::Relaxed) + 1;
        let served = Arc::clone(&shared);
        std::thread::spawn(move || serve(served, conn, stream));
    }
    Ok(())
}

//! The local socket of the integration tests on Windows: the named pipe, the transport of the endpoint and of the persistent
//! services on Windows (docs/spec/endpoint.md#transport, docs/spec/persistent-services.md). A test listens and connects at the
//! address of a path, so one test names its socket on every system.

use std::io::{ErrorKind, Read, Write};
use std::net::Shutdown;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use soksak_sok::platform::pipe::{PipeConnection, PipeListener};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SEM_TIMEOUT};
use windows::Win32::System::Pipes::WaitNamedPipeW;
use windows::core::PCWSTR;

/// The address that a test listens on at path and writes in `endpoint.json`: a pipe name is no path of the file system, so the
/// name is the path under `\\.\pipe\` with each backslash written as a slash, the one character that a pipe name cannot hold.
pub fn endpoint_address(path: &Path) -> String {
    format!(
        r"\\.\pipe\{}",
        path.display().to_string().replace('\\', "/")
    )
}

/// The transport of the endpoint in `endpoint.json` (docs/spec/endpoint.md#transport).
pub const ENDPOINT_TRANSPORT: &str = "pipe";

/// Whether the pipe of an endpoint exists at address. WaitNamedPipe answers at once for a pipe that has no instance free and
/// fails with ERROR_FILE_NOT_FOUND for a name that no pipe holds, and it connects no client, so the endpoint serves no
/// connection of the check.
pub fn endpoint_address_exists(address: &str) -> bool {
    let wide: Vec<u16> = address.encode_utf16().chain(Some(0)).collect();
    // SAFETY: wide is a NUL-terminated name that lives for the call.
    if unsafe { WaitNamedPipeW(PCWSTR(wide.as_ptr()), 1) }.as_bool() {
        return true;
    }
    let error = std::io::Error::last_os_error();
    match error.raw_os_error().map(|code| code as u32) {
        Some(code) if code == ERROR_FILE_NOT_FOUND.0 => false,
        Some(code) if code == ERROR_SEM_TIMEOUT.0 => true,
        _ => panic!("cannot wait for the pipe {address}: {error}"),
    }
}

/// The local socket listener of the tests.
pub type Listener = LocalListener;

/// Binds a listener at the address of path.
pub fn bind_listener(path: &Path) -> std::io::Result<Listener> {
    LocalListener::bind(path)
}

/// Connects to the local socket at address, the name of its pipe.
pub fn connect_local(address: &str) -> std::io::Result<LocalStream> {
    LocalStream::connect(address)
}

/// The pipe of a listener and the connections that its accept thread took. A client connects to a Unix socket before the
/// listener accepts it, because the system queues the connection; the accept thread gives a pipe that queue, so a test that
/// accepts after its client connected sees the same order on every system. The last clone of the listener stops the pipe,
/// which ends the accept thread.
struct Accepted {
    pipe: Arc<PipeListener>,
    connections: Mutex<Receiver<Result<PipeConnection, String>>>,
    nonblocking: AtomicBool,
}

impl Drop for Accepted {
    fn drop(&mut self) {
        // A drop cannot fail its test, so the failed stop is written to the error output of the test.
        if let Err(error) = self.pipe.stop() {
            eprintln!("cannot stop the local socket listener: {error}");
        }
    }
}

/// The listener of a test at the named pipe of `endpoint_address` of its path, which the clones share.
pub struct LocalListener(Arc<Accepted>);

impl LocalListener {
    /// Creates the pipe at the address of path and starts the thread that accepts its clients.
    pub fn bind(path: impl AsRef<Path>) -> std::io::Result<Self> {
        let pipe = Arc::new(
            PipeListener::create(&endpoint_address(path.as_ref()))
                .map_err(std::io::Error::other)?,
        );
        let (sender, connections) = std::sync::mpsc::channel();
        let accepting = Arc::clone(&pipe);
        std::thread::Builder::new()
            .name("local-socket-accept".into())
            .spawn(move || {
                loop {
                    let accepted = accepting.accept();
                    let failed = accepted.is_err();
                    if sender.send(accepted).is_err() || failed {
                        return;
                    }
                }
            })?;
        Ok(Self(Arc::new(Accepted {
            pipe,
            connections: Mutex::new(connections),
            nonblocking: AtomicBool::new(false),
        })))
    }

    /// The next connection. A nonblocking listener without a waiting connection answers `WouldBlock`.
    pub fn accept(&self) -> std::io::Result<(LocalStream, ())> {
        let connections = self
            .0
            .connections
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let accepted = if self.0.nonblocking.load(Ordering::SeqCst) {
            match connections.try_recv() {
                Ok(accepted) => accepted,
                Err(TryRecvError::Empty) => return Err(ErrorKind::WouldBlock.into()),
                Err(TryRecvError::Disconnected) => {
                    return Err(std::io::Error::other("the listener has stopped"));
                }
            }
        } else {
            connections
                .recv()
                .map_err(|_| std::io::Error::other("the listener has stopped"))?
        };
        let connection = accepted.map_err(std::io::Error::other)?;
        Ok((LocalStream::new(connection), ()))
    }

    /// The connections in the order of `accept`.
    pub fn incoming(&self) -> impl Iterator<Item = std::io::Result<LocalStream>> + '_ {
        std::iter::from_fn(|| Some(self.accept().map(|(stream, ())| stream)))
    }

    /// Whether `accept` answers `WouldBlock` instead of waiting for a connection.
    pub fn set_nonblocking(&self, nonblocking: bool) -> std::io::Result<()> {
        self.0.nonblocking.store(nonblocking, Ordering::SeqCst);
        Ok(())
    }

    pub fn try_clone(&self) -> std::io::Result<Self> {
        Ok(Self(Arc::clone(&self.0)))
    }
}

/// A connection of a test, one end of a named pipe. The read limit is shared by the clones, as the receive timeout of a socket
/// is.
pub struct LocalStream {
    connection: PipeConnection,
    read_limit: Arc<Mutex<Option<Duration>>>,
}

impl LocalStream {
    fn new(connection: PipeConnection) -> Self {
        Self {
            connection,
            read_limit: Arc::new(Mutex::new(None)),
        }
    }

    /// Connects to the pipe at address, the name of its pipe.
    pub fn connect(address: &str) -> std::io::Result<Self> {
        PipeConnection::open(address)
            .map(Self::new)
            .map_err(std::io::Error::other)
    }

    pub fn try_clone(&self) -> std::io::Result<Self> {
        Ok(Self {
            connection: self.connection.duplicate().map_err(std::io::Error::other)?,
            read_limit: Arc::clone(&self.read_limit),
        })
    }

    /// Sets the time that a read waits for bytes. A read that reaches the limit ends the connection and answers `TimedOut`: a pipe
    /// read cannot stop without its cancel, and the cancel ends the connection.
    pub fn set_read_timeout(&self, limit: Option<Duration>) -> std::io::Result<()> {
        if limit == Some(Duration::ZERO) {
            return Err(std::io::Error::new(
                ErrorKind::InvalidInput,
                "a read limit of zero is not a limit",
            ));
        }
        *self
            .read_limit
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = limit;
        Ok(())
    }

    /// Ends the reads and the writes of every clone of the connection; a pipe has no half of a connection to end.
    pub fn shutdown(&self, how: Shutdown) -> std::io::Result<()> {
        if how != Shutdown::Both {
            return Err(std::io::Error::new(
                ErrorKind::Unsupported,
                "a named pipe ends both directions at once",
            ));
        }
        self.connection.end().map_err(std::io::Error::other)
    }
}

impl Read for LocalStream {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let limit = *self
            .read_limit
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let Some(limit) = limit else {
            return self.connection.read(buffer);
        };
        let watched = self.connection.duplicate().map_err(std::io::Error::other)?;
        let expired = Arc::new(AtomicBool::new(false));
        let (done, finished) = std::sync::mpsc::channel::<()>();
        let watch = {
            let expired = Arc::clone(&expired);
            std::thread::spawn(move || {
                if finished.recv_timeout(limit) == Err(RecvTimeoutError::Timeout) {
                    expired.store(true, Ordering::SeqCst);
                    watched.end()
                } else {
                    Ok(())
                }
            })
        };
        let result = self.connection.read(buffer);
        drop(done);
        watch
            .join()
            .map_err(|_| std::io::Error::other("the read limit thread panicked"))?
            .map_err(std::io::Error::other)?;
        if expired.load(Ordering::SeqCst) {
            return Err(std::io::Error::new(
                ErrorKind::TimedOut,
                format!("the read waited longer than {limit:?}, and the connection ended"),
            ));
        }
        result
    }
}

impl Write for LocalStream {
    fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
        self.connection.write(buffer)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.connection.flush()
    }
}

//! The FIFO of the integration tests on Windows. Windows has no FIFO in a folder, so the FIFO is a named pipe whose one instance
//! this process holds as its server: a reader or a writer opens the path as a client. A read ends with the end of the file when
//! the server closes or disconnects the pipe (ERROR_BROKEN_PIPE, which the standard libraries of Rust and Go read as the end of
//! the file). A client that opens the path while the instance serves another client answers ERROR_PIPE_BUSY and waits with
//! WaitNamedPipe, as the open of a FIFO waits for its other end. The Go test platform has the same FIFO (fifo_windows.go).

use std::fs::File;
use std::io::{Read, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};

use windows::Win32::Foundation::{ERROR_PIPE_CONNECTED, HANDLE, INVALID_HANDLE_VALUE};
use windows::Win32::Storage::FileSystem::{
    FILE_FLAG_FIRST_PIPE_INSTANCE, FlushFileBuffers, PIPE_ACCESS_DUPLEX,
};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_REJECT_REMOTE_CLIENTS,
    PIPE_TYPE_BYTE, PIPE_WAIT,
};
use windows::core::PCWSTR;

/// The size in bytes of the output and the input buffer of the pipe of a FIFO.
const FIFO_BUFFER: u32 = 4096;

/// The number of the next FIFO of this process, which makes the name of its pipe unique.
static NEXT_FIFO: AtomicU64 = AtomicU64::new(0);

/// The state of the writer that `hold` keeps.
#[derive(Default)]
struct Held {
    /// Whether `hold` started the writer.
    held: bool,
    /// The text that `write` left for the next reader.
    queued: Vec<u8>,
    /// Whether the writer waits for a reader.
    listening: bool,
    /// Whether `close` ran.
    closed: bool,
}

struct Shared {
    path: PathBuf,
    pipe: OwnedHandle,
    state: Mutex<Held>,
    changed: Condvar,
}

impl Shared {
    fn handle(&self) -> HANDLE {
        HANDLE(self.pipe.as_raw_handle())
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Held> {
        // default: a lock that a panicking thread poisoned still holds a valid state.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits for a client of the pipe; a client that opened the pipe before the wait answers ERROR_PIPE_CONNECTED.
    fn connect(&self) -> std::io::Result<()> {
        // SAFETY: the handle is the open pipe instance; the call without an OVERLAPPED waits for the client.
        match unsafe { ConnectNamedPipe(self.handle(), None) } {
            Ok(()) => Ok(()),
            Err(error) if error.code() == ERROR_PIPE_CONNECTED.to_hresult() => Ok(()),
            Err(error) => Err(std::io::Error::other(format!(
                "{}: {error}",
                self.path.display()
            ))),
        }
    }

    fn disconnect(&self) -> std::io::Result<()> {
        // SAFETY: the handle is the open pipe instance.
        unsafe { DisconnectNamedPipe(self.handle()) }
            .map_err(|error| std::io::Error::other(format!("{}: {error}", self.path.display())))
    }

    /// A file of the pipe handle that does not own it, for the reads and writes of the standard library.
    fn file(&self) -> std::mem::ManuallyDrop<File> {
        // SAFETY: the handle stays open while self lives, and ManuallyDrop never closes it.
        std::mem::ManuallyDrop::new(unsafe { File::from_raw_handle(self.pipe.as_raw_handle()) })
    }

    /// The writer that `hold` starts: it serves one reader after another and writes the queued text to the reader that it
    /// serves. A reader that has closed answers the write with an error, and the text goes to the next reader.
    fn serve(&self) {
        loop {
            let mut state = self.lock();
            if state.closed {
                return;
            }
            state.listening = true;
            drop(state);
            let connected = self.connect();
            let mut state = self.lock();
            state.listening = false;
            if let Err(error) = connected {
                eprintln!("the held writer of a FIFO ends: {error}");
                return;
            }
            if state.closed {
                return;
            }
            loop {
                while state.queued.is_empty() && !state.closed {
                    // default: a lock that a panicking thread poisoned still holds a valid state.
                    state = self
                        .changed
                        .wait(state)
                        .unwrap_or_else(PoisonError::into_inner);
                }
                if state.closed {
                    return;
                }
                let text = std::mem::take(&mut state.queued);
                drop(state);
                let written = self.file().write(&text);
                state = self.lock();
                match written {
                    Ok(count) if count == text.len() => {}
                    Ok(count) => {
                        let mut rest = text[count..].to_vec();
                        rest.append(&mut state.queued);
                        state.queued = rest;
                    }
                    // The reader has closed; the text waits for the next reader.
                    Err(_) => {
                        let mut rest = text;
                        rest.append(&mut state.queued);
                        state.queued = rest;
                        break;
                    }
                }
            }
            drop(state);
            if let Err(error) = self.disconnect() {
                eprintln!("{error}");
            }
        }
    }
}

/// A FIFO of the tests: a reader that opens its path is held until the writer that `open_writer` gives closes it, `hold` keeps a
/// writer until `close`, `write` writes text to the readers and `read_all` reads what one writer wrote.
pub struct Fifo {
    shared: Arc<Shared>,
    served: Option<std::thread::JoinHandle<()>>,
}

impl Fifo {
    /// The path that a reader opens.
    pub fn path(&self) -> &Path {
        &self.shared.path
    }

    /// Opens the writer of the FIFO. The open returns once a reader opened the path. The file holds its own handle of the pipe,
    /// so the pipe stays open after the FIFO is dropped.
    pub fn open_writer(self) -> std::io::Result<File> {
        self.shared.connect()?;
        Ok(File::from(self.shared.pipe.try_clone()?))
    }

    /// Starts a writer that the FIFO keeps until `close`: from then on a reader waits for a line or for `close`, and `write`
    /// leaves its text for the next reader without waiting for one.
    pub fn hold(&mut self) -> std::io::Result<()> {
        let mut state = self.shared.lock();
        if state.held {
            return Err(std::io::Error::other(format!(
                "{}: the FIFO is held",
                self.shared.path.display()
            )));
        }
        state.held = true;
        drop(state);
        let shared = Arc::clone(&self.shared);
        self.served = Some(
            std::thread::Builder::new()
                .name("fifo-writer".into())
                .spawn(move || shared.serve())?,
        );
        Ok(())
    }

    /// Writes text to the readers of the FIFO. A FIFO that `hold` holds takes the text at once; any other waits for a reader,
    /// writes the text, waits until the reader has read it and disconnects, as one writer that comes and goes.
    pub fn write(&self, text: &str) -> std::io::Result<()> {
        let mut state = self.shared.lock();
        if state.held {
            state.queued.extend_from_slice(text.as_bytes());
            self.shared.changed.notify_all();
            return Ok(());
        }
        drop(state);
        self.shared.connect()?;
        let mut file = self.shared.file();
        // FlushFileBuffers waits until the reader has read the text, so the disconnect discards nothing.
        let written = file.write_all(text.as_bytes()).and_then(|()| {
            // SAFETY: the handle is the open pipe instance.
            unsafe { FlushFileBuffers(self.shared.handle()) }.map_err(std::io::Error::other)
        });
        let disconnected = self.shared.disconnect();
        written.and(disconnected)
    }

    /// Waits for a writer of the FIFO, reads until that writer closes and disconnects it.
    pub fn read_all(&self) -> std::io::Result<Vec<u8>> {
        self.shared.connect()?;
        let mut data = Vec::new();
        let read = self.shared.file().read_to_end(&mut data);
        let disconnected = self.shared.disconnect();
        read.and(disconnected).map(|_| data)
    }

    /// Ends the FIFO: the readers read the end of the file, and a later open of its path fails. A writer that `hold` started and
    /// that waits for a reader is woken by an open of the path of its own.
    pub fn close(mut self) -> std::io::Result<()> {
        self.end()
    }

    fn end(&mut self) -> std::io::Result<()> {
        let mut state = self.shared.lock();
        state.closed = true;
        self.shared.changed.notify_all();
        let listening = state.listening;
        drop(state);
        let Some(served) = self.served.take() else {
            return Ok(());
        };
        // The open connects the writer that waits for a reader, which then sees the close.
        let wake = if listening {
            Some(File::open(&self.shared.path))
        } else {
            None
        };
        served
            .join()
            .map_err(|_| std::io::Error::other("the held writer of the FIFO panicked"))?;
        drop(wake);
        Ok(())
    }
}

impl Drop for Fifo {
    /// Ends the FIFO when the check ends, also while a failed assertion unwinds, so a fixture process that reads it ends.
    fn drop(&mut self) {
        if let Err(error) = self.end() {
            eprintln!(
                "cannot end the FIFO {}: {error}",
                self.shared.path.display()
            );
        }
    }
}

/// Makes the FIFO name: the named pipe `\\.\pipe\soksak-test-<pid>-<number>-<name>` with one instance, which refuses the clients
/// of other computers. A named pipe lives in the pipe file system and not in a folder, so folder names no part of the path.
pub fn fifo(_folder: &Path, name: &str) -> std::io::Result<Fifo> {
    let path = PathBuf::from(format!(
        r"\\.\pipe\soksak-test-{}-{}-{name}",
        std::process::id(),
        NEXT_FIFO.fetch_add(1, Ordering::Relaxed)
    ));
    let wide: Vec<u16> = path
        .to_str()
        .ok_or_else(|| std::io::Error::other(format!("{} is no pipe name", path.display())))?
        .encode_utf16()
        .chain([0])
        .collect();
    // SAFETY: wide is a NUL-terminated name that lives for the call.
    let pipe = unsafe {
        CreateNamedPipeW(
            PCWSTR(wide.as_ptr()),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            FIFO_BUFFER,
            FIFO_BUFFER,
            0,
            None,
        )
    };
    if pipe == INVALID_HANDLE_VALUE {
        return Err(std::io::Error::other(format!(
            "{}: {}",
            path.display(),
            std::io::Error::last_os_error()
        )));
    }
    // SAFETY: pipe is a new pipe instance that nothing else owns.
    let pipe = unsafe { OwnedHandle::from_raw_handle(pipe.0) };
    Ok(Fifo {
        shared: Arc::new(Shared {
            path,
            pipe,
            state: Mutex::default(),
            changed: Condvar::new(),
        }),
        served: None,
    })
}

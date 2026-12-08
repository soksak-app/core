//! The FIFO of the integration tests on Linux: a FIFO in a folder, which mkfifo makes. The Go test platform has the same FIFO
//! (fifo_unix.go).

use std::ffi::CString;
use std::path::{Path, PathBuf};

/// Makes the FIFO path with the Unix mode mode.
pub fn make_fifo(path: &Path, mode: u32) -> std::io::Result<()> {
    let name = CString::new(path.to_str().unwrap()).unwrap();
    if unsafe { libc::mkfifo(name.as_ptr(), mode as libc::mode_t) } == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

/// A FIFO of the tests: a reader that opens its path is held until the writer that `open_writer` gives closes it, `hold` keeps a
/// writer until `close`, `write` writes text to the readers and `read_all` reads what one writer wrote. The Go test platform has
/// the same FIFO (fifo_unix.go).
pub struct Fifo {
    path: PathBuf,
    /// The writer that `hold` opened, which the FIFO keeps until `close`.
    held: Option<std::fs::File>,
}

impl Fifo {
    /// The path that a reader opens.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Opens the writer of the FIFO. The open returns once a reader opened the path.
    pub fn open_writer(self) -> std::io::Result<std::fs::File> {
        std::fs::OpenOptions::new().write(true).open(&self.path)
    }

    /// Opens a writer that the FIFO keeps until `close`: from then on a reader waits for a line or for `close`, and `write`
    /// leaves its text in the FIFO without waiting for a reader. A read-write open does not wait for a reader.
    pub fn hold(&mut self) -> std::io::Result<()> {
        if self.held.is_some() {
            return Err(std::io::Error::other(format!(
                "{}: the FIFO is held",
                self.path.display()
            )));
        }
        self.held = Some(
            std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(&self.path)?,
        );
        Ok(())
    }

    /// Writes text to the readers of the FIFO. A FIFO that `hold` holds takes the text at once; any other opens a writer, which
    /// waits for a reader, writes the text and closes, as one writer that comes and goes.
    pub fn write(&self, text: &str) -> std::io::Result<()> {
        use std::io::Write;
        match &self.held {
            Some(held) => {
                let mut held: &std::fs::File = held;
                held.write_all(text.as_bytes())
            }
            None => std::fs::OpenOptions::new()
                .write(true)
                .open(&self.path)?
                .write_all(text.as_bytes()),
        }
    }

    /// Opens a reader of the FIFO, which waits for a writer, and reads until that writer closes.
    pub fn read_all(&self) -> std::io::Result<Vec<u8>> {
        std::fs::read(&self.path)
    }

    /// Closes the writer that `hold` opened, which ends the reads of the readers.
    pub fn close(mut self) -> std::io::Result<()> {
        self.held.take();
        Ok(())
    }
}

/// Makes the FIFO name in folder, which only the owner reads and writes.
pub fn fifo(folder: &Path, name: &str) -> std::io::Result<Fifo> {
    let path = folder.join(name);
    make_fifo(&path, 0o600)?;
    Ok(Fifo { path, held: None })
}

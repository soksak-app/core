//! The temporary folder of one test: removed when the value is dropped, also while a failed assertion unwinds, and a removal
//! that fails is reported.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// A unique empty folder that is removed when the value is dropped.
pub struct Folder(PathBuf);

impl Default for Folder {
    fn default() -> Folder {
        Folder::new()
    }
}

impl Folder {
    /// Creates `h<process>-<n>` in the temporary directory of the system. The name is short because tests place unix sockets
    /// inside the folder, and a socket address holds at most 103 bytes.
    pub fn new() -> Folder {
        let path = std::env::temp_dir().join(format!(
            "h{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir(&path)
            .unwrap_or_else(|error| panic!("cannot create {}: {error}", path.display()));
        Folder(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn text(&self) -> &str {
        self.0.to_str().expect("UTF-8 path")
    }

    /// Installs the sidecar fixture program (docs/spec/cases/sidecars/fixture.sh) in this folder as the executable named
    /// `executable`: a symbolic link of that name points to the program, and the file `control` of the folder holds the control
    /// text that the program reads beside its link. It panics on any error.
    pub fn fixture(&self, executable: &str, control: &str) {
        install_fixture(&self.0, executable, control);
    }
}

/// Installs the sidecar fixture program (docs/spec/cases/sidecars/fixture.sh) in `directory` as the executable named
/// `executable`, with the control text `control` in the file `control` of the directory. It panics on any error.
pub fn install_fixture(directory: &Path, executable: &str, control: &str) {
    // The program is found from the manifest folder of the crate that compiles this file, walking up to the repository root.
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let program = manifest
        .ancestors()
        .map(|dir| dir.join("docs/spec/cases/sidecars/fixture.sh"))
        .find(|candidate| candidate.is_file())
        .unwrap_or_else(|| {
            panic!(
                "no docs/spec/cases/sidecars/fixture.sh above {}",
                manifest.display()
            )
        });
    let program = program
        .canonicalize()
        .unwrap_or_else(|error| panic!("cannot find {}: {error}", program.display()));
    std::os::unix::fs::symlink(&program, directory.join(executable))
        .unwrap_or_else(|error| panic!("cannot link {executable}: {error}"));
    std::fs::write(directory.join("control"), control)
        .unwrap_or_else(|error| panic!("cannot write the control file: {error}"));
}

impl std::ops::Deref for Folder {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl AsRef<Path> for Folder {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_dir_all(&self.0) {
            let message = format!("cannot remove {}: {error}", self.0.display());
            // A panic during the unwinding of a failed assertion aborts the process, so that case reports on stderr.
            if std::thread::panicking() {
                eprintln!("{message}");
            } else {
                panic!("{message}");
            }
        }
    }
}

//! The temporary folder of one test: removed when the value is dropped, also while a failed assertion unwinds, and a removal
//! that fails is reported.

#![allow(dead_code)]

use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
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

    /// Installs the sidecar fixture program (`fixture_program`) in this folder as the executable named `executable`: a hard link
    /// of the program file of that name (`program_file` of the platform of sok) points to the program, and the file `control` of
    /// the folder holds the control text that the program reads beside its link. It panics on any error.
    pub fn fixture(&self, executable: &str, control: &str) {
        install_fixture(&self.0, executable, control);
    }
}

/// The source folder of the sidecar fixture program, found from the manifest folder of the crate that compiles this file,
/// walking up to the repository root.
fn fixture_source() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest
        .ancestors()
        .map(|dir| dir.join("docs/spec/cases/sidecars"))
        .find(|candidate| candidate.join("fixture.go").is_file())
        .unwrap_or_else(|| {
            panic!(
                "no docs/spec/cases/sidecars/fixture.go above {}",
                manifest.display()
            )
        })
}

/// The sidecar fixture program (docs/spec/cases/sidecars/fixture.go), built with `go build` once for each content of its
/// source. The program is a module of its own outside the workspace of the repository, so the build runs with `GOWORK=off`.
/// The program goes to `soksak-sidecar-fixture-<digest>` of the temporary folder of the system, named by the digest of its
/// Go files and go.mod: a test process that finds the program of its source uses it, and one that builds it renames its
/// build into place, so test processes that run at once share one program and a changed source gets a program of its own.
pub fn fixture_program() -> PathBuf {
    static PROGRAM: OnceLock<Result<PathBuf, String>> = OnceLock::new();
    PROGRAM
        .get_or_init(build_fixture_program)
        .clone()
        .unwrap_or_else(|error| panic!("{error}"))
}

fn build_fixture_program() -> Result<PathBuf, String> {
    let source = fixture_source();
    let mut names = Vec::new();
    for entry in
        std::fs::read_dir(&source).map_err(|error| format!("{}: {error}", source.display()))?
    {
        let name = entry
            .map_err(|error| format!("{}: {error}", source.display()))?
            .file_name()
            .into_string()
            .map_err(|name| format!("{}: {name:?} is no Unicode name", source.display()))?;
        if name.ends_with(".go") || name == "go.mod" || name == "go.sum" {
            names.push(name);
        }
    }
    names.sort();
    let mut digest = std::collections::hash_map::DefaultHasher::new();
    for name in &names {
        let path = source.join(name);
        name.hash(&mut digest);
        std::fs::read(&path)
            .map_err(|error| format!("{}: {error}", path.display()))?
            .hash(&mut digest);
    }
    let platform = soksak_sok::platform::current()?;
    let folder =
        std::env::temp_dir().join(format!("soksak-sidecar-fixture-{:016x}", digest.finish()));
    let program = platform.program_file(&folder.join("fixture"));
    if program.is_file() {
        return Ok(program);
    }
    std::fs::create_dir_all(&folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    let build = platform.program_file(&folder.join(format!("fixture-{}", std::process::id())));
    let output = std::process::Command::new("go")
        .args(["build", "-o"])
        .arg(&build)
        .arg(".")
        .current_dir(&source)
        .env("GOWORK", "off")
        .output()
        .map_err(|error| {
            format!("cannot start go to build the sidecar fixture program: {error}")
        })?;
    if !output.status.success() {
        return Err(format!(
            "build the sidecar fixture program: {}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    match std::fs::rename(&build, &program) {
        Ok(()) => Ok(program),
        // Another test process renamed its build into place first; this build is the same program.
        Err(_) if program.is_file() => std::fs::remove_file(&build)
            .map(|()| program)
            .map_err(|error| format!("{}: {error}", build.display())),
        Err(error) => Err(format!("{}: {error}", program.display())),
    }
}

/// Installs the sidecar fixture program (`fixture_program`) in `directory` as the executable named `executable`, with the
/// control text `control` in the file `control` of the directory. It panics on any error.
pub fn install_fixture(directory: &Path, executable: &str, control: &str) {
    let program = fixture_program();
    let platform = soksak_sok::platform::current().unwrap_or_else(|error| panic!("{error}"));
    let link = platform.program_file(&directory.join(executable));
    std::fs::hard_link(&program, &link)
        .unwrap_or_else(|error| panic!("cannot link {}: {error}", link.display()));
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

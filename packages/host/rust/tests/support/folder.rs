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

    /// Installs the sidecar fixture program (`fixture_program`) in this folder as the executable named `executable`: a copy of
    /// the program as the program file of that name (`program_file` of the platform of sok), and the file `control` of the
    /// folder holds the control text that the program reads beside it. It panics on any error.
    pub fn fixture(&self, executable: &str, control: &str) {
        install_fixture(&self.0, executable, control);
    }
}

/// The source folder of the fixture program of the case folder `case` (docs/spec/cases/<case>/fixture.go), found from the
/// manifest folder of the crate that compiles this file, walking up to the repository root.
fn fixture_source(case: &str) -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest
        .ancestors()
        .map(|dir| dir.join("docs/spec/cases").join(case))
        .find(|candidate| candidate.join("fixture.go").is_file())
        .unwrap_or_else(|| {
            panic!(
                "no docs/spec/cases/{case}/fixture.go above {}",
                manifest.display()
            )
        })
}

/// The sidecar fixture program (docs/spec/cases/sidecars/fixture.go), built with `go build` once for each content of its
/// source. The program is a module of its own outside the workspace of the repository, so the build runs with `GOWORK=off`.
/// The program goes to `fixtures/sidecar-<digest>` of the cache root of cargo (`cache_root`), named by the digest of its Go
/// files and go.mod, and stays there as a build product that the test processes share, as the other outputs of cargo do. A test
/// process that finds the program of its source uses it; one that builds it builds under a name of its own in that folder and
/// renames the build into place, and one whose rename fails uses the program that another process renamed there first. The
/// temporary folder of the system is not used: the test runner gives each test process a folder of its own there and fails a
/// test that leaves an entry in it, and a Rust test binary has no step after its tests that could remove the program, as the
/// TestMain of a Go test package removes the program of the Go fixture (tests/support/sidecars.go of the Go host).
pub fn fixture_program() -> PathBuf {
    static PROGRAM: OnceLock<Result<PathBuf, String>> = OnceLock::new();
    PROGRAM
        .get_or_init(|| build_fixture_program("sidecars", "sidecar"))
        .clone()
        .unwrap_or_else(|error| panic!("{error}"))
}

/// The fixture program of the external commands of the setup operations (docs/spec/cases/setup/fixture.go), built as
/// `fixture_program` builds the sidecar fixture program.
pub fn setup_fixture_program() -> PathBuf {
    static PROGRAM: OnceLock<Result<PathBuf, String>> = OnceLock::new();
    PROGRAM
        .get_or_init(|| build_fixture_program("setup", "setup"))
        .clone()
        .unwrap_or_else(|error| panic!("{error}"))
}

/// Builds the fixture program of the case folder `case` into `fixtures/<kind>-<digest>` of the cache root of cargo.
fn build_fixture_program(case: &str, kind: &str) -> Result<PathBuf, String> {
    let source = fixture_source(case);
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
    let folder = cache_root()?
        .join("fixtures")
        .join(format!("{kind}-{:016x}", digest.finish()));
    let program = platform.program_file(&folder.join("fixture"));
    if program.is_file() {
        return Ok(program);
    }
    std::fs::create_dir_all(&folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    let build = platform.program_file(&folder.join(format!("fixture-{}", unique_suffix())));
    let output = std::process::Command::new("go")
        .args(["build", "-o"])
        .arg(&build)
        .arg(".")
        .current_dir(&source)
        .env("GOWORK", "off")
        .output()
        .map_err(|error| format!("cannot start go to build the {kind} fixture program: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "build the {kind} fixture program: {}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    // The program that exists is used before the rename, because Windows refuses a rename over a program that runs.
    if program.is_file() {
        return std::fs::remove_file(&build)
            .map(|()| program)
            .map_err(|error| format!("{}: {error}", build.display()));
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

/// The cache root of cargo for the test executable that runs: the first folder above the executable that holds `CACHEDIR.TAG`,
/// which cargo writes in the root of its target folder and of its build folder. The executable lies at `<root>/<profile>/deps/`
/// in one layout of cargo and at `<root>/<profile>/build/<crate>/<hash>/out/` in another, and CARGO_TARGET_DIR can put the root
/// anywhere, so no fixed number of folders above the executable is the root. An executable with no such folder above it is an
/// error that names it.
pub(crate) fn cache_root() -> Result<PathBuf, String> {
    let executable =
        std::env::current_exe().map_err(|error| format!("the test executable: {error}"))?;
    executable
        .ancestors()
        .skip(1)
        .find(|folder| folder.join("CACHEDIR.TAG").is_file())
        .map(Path::to_path_buf)
        .ok_or_else(|| {
            format!(
                "no folder above the test executable {} holds the CACHEDIR.TAG of cargo",
                executable.display()
            )
        })
}

/// A suffix that no other build or copy uses while this process runs: the process identifier and a count of the process.
fn unique_suffix() -> String {
    format!(
        "{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::SeqCst)
    )
}

/// Installs the sidecar fixture program (`fixture_program`) in `directory` as the executable named `executable`, with the
/// control text `control` in the file `control` of the directory. It panics on any error.
/// The program is copied, not linked: the cache root of cargo and the temporary folder of a test can lie on different volumes,
/// where no hard link reaches. The copy goes to a name of its own in `directory` and is renamed to the executable after the copy
/// closed its file, so no process starts the executable while a descriptor that writes it is open (ETXTBSY on Linux).
pub fn install_fixture(directory: &Path, executable: &str, control: &str) {
    let program = fixture_program();
    let platform = soksak_sok::platform::current().unwrap_or_else(|error| panic!("{error}"));
    let link = platform.program_file(&directory.join(executable));
    let copy = directory.join(format!(".{executable}-{}", unique_suffix()));
    std::fs::copy(&program, &copy).unwrap_or_else(|error| {
        panic!(
            "cannot copy {} to {}: {error}",
            program.display(),
            copy.display()
        )
    });
    std::fs::rename(&copy, &link).unwrap_or_else(|error| {
        panic!(
            "cannot rename {} to {}: {error}",
            copy.display(),
            link.display()
        )
    });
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

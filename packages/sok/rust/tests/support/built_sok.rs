//! The built sok placed at a path of its own, as the sok of an application bundle is.

#![allow(dead_code)]

use std::path::{Path, PathBuf};

/// Copies the built sok into the folder, under the program file name of the system, and returns the path of the copy. The copy is a
/// file of its own (a clone on APFS), not a hard link: Gatekeeper looks an executable up by a path of its inode at each start, and a
/// hard link whose other path another check removed is ended by SIGKILL before its first instruction (F1774-108); a hard link also
/// needs the folder on the volume of the build, and the temporary directory of the tests can be on another volume.
pub fn place_built_sok(folder: &Path) -> PathBuf {
    std::fs::create_dir_all(folder).expect("sok folder");
    let sok = folder.join(format!("sok{}", std::env::consts::EXE_SUFFIX));
    std::fs::copy(env!("CARGO_BIN_EXE_sok"), &sok)
        .unwrap_or_else(|error| panic!("cannot copy the built sok to {}: {error}", sok.display()));
    sok
}

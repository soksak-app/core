// Checks the link to the sok of the application bundle that the start writes into the configuration directory, which the hook of a
// session in a tab runs (docs/spec/sidecars.md#processes-of-a-surface). The test is the only test of its binary, so no other test of
// the process starts a sidecar channel while it reads the directory. The Windows host writes no link
// (sidecars.environment.windows-writes-no-sok-link), so the test runs in the targets of Linux and macOS, this one on Linux.
#![cfg(target_os = "linux")]
use soksak_host_test_support::folder;

use soksak_host::installed;
use soksak_host::sidecars::{Failure, Message, Owner};

#[derive(Clone)]
struct Window;

impl Owner for Window {
    fn key(&self) -> String {
        "a".into()
    }
    fn root(&self) -> Result<String, String> {
        Ok("/projects/a".into())
    }
    fn deliver(&self, _message: Message) {}
    fn deliver_failure(&self, failure: Failure) {
        panic!("unexpected sidecar failure: {failure:?}");
    }
}

// contract: sidecars.environment.start-links-the-sok
#[test]
fn the_start_links_the_sok_of_the_bundle_in_the_configuration_directory() {
    let executable = std::env::current_exe().unwrap();
    let want = executable.parent().unwrap().join("sok");
    let config = folder::Folder::new();
    let link = config.path().join("sok");
    // A link that an earlier host of the directory left names a sok that no longer exists.
    std::os::unix::fs::symlink("/missing/soksak.app/Contents/MacOS/sok", &link).unwrap();
    let sidecars = installed::new_installed_sidecars::<Window>(config.path().to_path_buf())
        .unwrap_or_else(|error| panic!("the start failed: {error}"));
    sidecars.stop();
    assert_eq!(std::fs::read_link(&link).ok(), Some(want));
    let left: Vec<String> = std::fs::read_dir(config.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with(".sok"))
        .collect();
    assert!(
        left.is_empty(),
        "the start left {left:?} in the configuration directory"
    );
}

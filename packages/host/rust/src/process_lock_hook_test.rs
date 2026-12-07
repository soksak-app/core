use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use super::{observe_stale_lock, set_process_lock_hook};

/// Serializes the tests that declare the hook, which is one per process.
pub(super) static DECLARATIONS: Mutex<()> = Mutex::new(());

// The declared function receives the configuration directory of each lock that the acquisition finds left by an earlier owner,
// and None removes it, so the acquisition calls no function (docs/spec/endpoint.md#discovery).
// contract: endpoint.lock.declared-hook-receives-the-directory
#[test]
fn the_declared_hook_receives_the_directory_until_it_is_removed() {
    let _declarations = DECLARATIONS.lock().unwrap_or_else(PoisonError::into_inner);
    let called = Arc::new(Mutex::new(Vec::<PathBuf>::new()));
    let calls = Arc::clone(&called);
    set_process_lock_hook(Some(Arc::new(move |directory: &Path| {
        calls.lock().unwrap().push(directory.to_path_buf())
    })));
    observe_stale_lock(Path::new("/config"));
    set_process_lock_hook(None);
    observe_stale_lock(Path::new("/config-after-removal"));
    assert_eq!(
        *called.lock().unwrap(),
        [Path::new("/config")],
        "the hook received another directory than that of the lock while it was declared"
    );
}

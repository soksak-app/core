use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use super::{observe, set_log_policy_watch_hook};

/// Serializes the tests that declare the hook, which is one per process.
pub(super) static DECLARATIONS: Mutex<()> = Mutex::new(());

// The declared function receives the paths that the watch holds with each notification, and None removes it, so the watch calls
// no function (docs/spec/logging.md#classes-and-policy).
// contract: log.policy.declared-watch-hook-receives-the-watched-paths
#[test]
fn the_declared_hook_receives_the_watched_paths_until_it_is_removed() {
    let _declarations = DECLARATIONS.lock().unwrap_or_else(PoisonError::into_inner);
    let called = Arc::new(Mutex::new(Vec::<PathBuf>::new()));
    let calls = Arc::clone(&called);
    set_log_policy_watch_hook(Some(Box::new(move |watched: &[PathBuf]| {
        calls.lock().unwrap().extend(watched.iter().cloned())
    })));
    observe(&[PathBuf::from("/config/log-policy.json")]);
    set_log_policy_watch_hook(None);
    observe(&[PathBuf::from("/config/after-removal.json")]);
    assert_eq!(
        *called.lock().unwrap(),
        [Path::new("/config/log-policy.json")],
        "the hook received other paths than those of the watch while it was declared"
    );
}

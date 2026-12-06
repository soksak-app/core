//! The Rust crate runs the contract cases of the file watch library against its real backend (docs/spec/file-watch.md#cases).

use soksak_watch::cases::{self, Backend, Changed};
use soksak_watch::{Watch, Watcher};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

struct Library {
    watcher: Watcher,
}

impl Backend for Library {
    fn watch(&self, paths: &[PathBuf], recursive: bool) -> Result<String, String> {
        self.watcher
            .watch(paths, recursive)
            .map(|watch| watch.0.to_string())
    }

    fn unwatch(&self, watch: &str) -> Result<(), String> {
        let id = watch
            .parse::<u64>()
            .map_err(|error| format!("{watch}: {error}"))?;
        self.watcher.unwatch(Watch(id))
    }

    fn held(&self) -> Result<Vec<PathBuf>, String> {
        self.watcher.held()
    }

    fn close(self: Box<Self>) -> Result<(), String> {
        self.watcher.close()
    }
}

// contract: file-watch.library.passes-the-cases
#[test]
fn the_file_watch_library_passes_the_contract_cases() {
    let errors = Arc::new(Mutex::new(Vec::new()));
    let failed = errors.clone();
    let results = cases::run_cases(&move |changed: Changed| {
        let failed = failed.clone();
        let watcher = Watcher::new(
            move |watch: Watch| changed(&watch.0.to_string()),
            move |error| failed.lock().unwrap().push(error),
        )?;
        Ok(Box::new(Library { watcher }) as Box<dyn Backend>)
    });
    cases::assert_cases(&results);
    let errors = errors.lock().unwrap();
    assert!(errors.is_empty(), "the watcher reported errors: {errors:?}");
}

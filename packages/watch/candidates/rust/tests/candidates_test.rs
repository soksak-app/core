//! The candidates of the Rust file watch, each judged as the library alone by the runner of the cases of the Rust file watch crate
//! (docs/spec/file-watch.md#backends): each path of a watch is one watch of the candidate, an unwatch is one unwatch per path, and an
//! event names each watch whose path is the event path, its folder, or an ancestor of it for a recursive watch. Each line that the
//! test prints is `<candidate>\t<case>\tpass` or `<candidate>\t<case>\tfail: <reason>`; the candidates of the platform are in
//! `platform/<os>/`.

#[path = "platform/platform.rs"]
mod platform;

use soksak_watch::cases::{self, Backend, Changed, NewBackend};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

type Table = Arc<Mutex<HashMap<String, (Vec<PathBuf>, bool)>>>;

fn key(paths: &[PathBuf], recursive: bool) -> String {
    let mut sorted = paths.to_vec();
    sorted.sort();
    format!("{sorted:?} {recursive}")
}

fn matching(table: &Table, name: &Path) -> Vec<String> {
    table
        .lock()
        .unwrap()
        .iter()
        .filter(|(_, (paths, recursive))| {
            paths.iter().any(|path| {
                name == path
                    || name.parent() == Some(path)
                    || (*recursive && name.starts_with(path))
            })
        })
        .map(|(key, _)| key.clone())
        .collect()
}

/// A backend of a version of notify: each path of a watch is one watch of notify, and an unwatch one unwatch per path.
macro_rules! notify_backend {
    ($module:ident, $notify:ident) => {
        pub mod $module {
            use super::*;
            use $notify::event::{AccessKind, AccessMode, EventKind};
            use $notify::{RecursiveMode, Watcher};

            /// An access that writes nothing: an open, or the close of a file that was not open for writing.
            fn is_read(kind: &EventKind) -> bool {
                matches!(kind, EventKind::Access(access) if *access != AccessKind::Close(AccessMode::Write))
            }

            pub struct NotifyBackend<W: Watcher> {
                watcher: Mutex<Option<W>>,
                table: Table,
            }

            pub fn make<W: Watcher + 'static>(
                changed: Changed,
            ) -> Result<Box<dyn Backend>, String> {
                let table: Table = Arc::default();
                let events = table.clone();
                let watcher = W::new(
                    move |result: $notify::Result<$notify::Event>| match result {
                        // An open or a read close is no change, as the library reads it: the INotifyWatcher reports each open of a
                        // file, and the read of the case folder at each event would report itself again without end.
                        Ok(event) if is_read(&event.kind) => {}
                        Ok(event) => {
                            for path in &event.paths {
                                for key in matching(&events, path) {
                                    changed(&key);
                                }
                            }
                        }
                        Err(error) => eprintln!("notify: {error}"),
                    },
                    $notify::Config::default(),
                )
                .map_err(|error| error.to_string())?;
                Ok(Box::new(NotifyBackend {
                    watcher: Mutex::new(Some(watcher)),
                    table,
                }))
            }

            impl<W: Watcher> Backend for NotifyBackend<W> {
                fn watch(&self, paths: &[PathBuf], recursive: bool) -> Result<String, String> {
                    let mode = if recursive {
                        RecursiveMode::Recursive
                    } else {
                        RecursiveMode::NonRecursive
                    };
                    let mut watcher = self.watcher.lock().unwrap();
                    for path in paths {
                        watcher
                            .as_mut()
                            .unwrap()
                            .watch(path, mode)
                            .map_err(|error| error.to_string())?;
                    }
                    let key = key(paths, recursive);
                    self.table
                        .lock()
                        .unwrap()
                        .insert(key.clone(), (paths.to_vec(), recursive));
                    Ok(key)
                }

                fn unwatch(&self, key: &str) -> Result<(), String> {
                    let (paths, _) = self.table.lock().unwrap().remove(key).ok_or("no watch")?;
                    let mut watcher = self.watcher.lock().unwrap();
                    for path in paths {
                        watcher
                            .as_mut()
                            .unwrap()
                            .unwatch(&path)
                            .map_err(|error| error.to_string())?;
                    }
                    Ok(())
                }

                /// The candidate has no read of the paths whose system watch it holds.
                fn held(&self) -> Result<Vec<PathBuf>, String> {
                    Err("the candidate has no read of the paths it holds".into())
                }

                fn close(self: Box<Self>) -> Result<(), String> {
                    drop(self.watcher.lock().unwrap().take());
                    Ok(())
                }
            }
        }
    };
}

notify_backend!(notify9, notify);
notify_backend!(notify8_2, notify8);

/// A candidate: its name in the table and the function that makes its backend.
pub struct Candidate {
    pub name: &'static str,
    pub make: NewBackend<'static>,
}

#[test]
fn the_candidates_of_the_platform_run_the_cases() {
    let candidates = platform::candidates();
    assert!(!candidates.is_empty(), "no candidate runs on this platform");
    for candidate in candidates {
        eprintln!("candidate {}", candidate.name);
        for (id, result) in cases::run_cases(candidate.make) {
            let result = match result {
                Ok(()) => "pass".to_string(),
                Err(error) => format!("fail: {error}"),
            };
            println!("{}\t{id}\t{result}", candidate.name);
        }
    }
}

//! The candidates of the Rust file watch on macOS: the FSEvents watcher of notify 9.0.0 and 8.2.1 in the default build, their kqueue
//! watcher in the build with the feature `kqueue`, and the kqueue watch of one file of the Rust host.

use crate::{Candidate, notify8_2, notify9};

#[cfg(not(feature = "kqueue"))]
pub fn candidates() -> Vec<Candidate> {
    vec![
        Candidate {
            name: "Rust host kqueue file_watch",
            make: &host::make,
        },
        Candidate {
            name: "Rust notify 8.2.1 FsEventWatcher",
            make: &notify8_2::make::<notify8::FsEventWatcher>,
        },
        Candidate {
            name: "Rust notify 9.0.0 FsEventWatcher",
            make: &notify9::make::<notify::FsEventWatcher>,
        },
    ]
}

#[cfg(feature = "kqueue")]
pub fn candidates() -> Vec<Candidate> {
    vec![
        Candidate {
            name: "Rust notify 8.2.1 KqueueWatcher",
            make: &notify8_2::make::<notify8::KqueueWatcher>,
        },
        Candidate {
            name: "Rust notify 9.0.0 KqueueWatcher",
            make: &notify9::make::<notify::KqueueWatcher>,
        },
    ]
}

/// A copy of the kqueue watch of one file of the Rust host.
#[cfg(not(feature = "kqueue"))]
#[path = "host_file_watch.rs"]
mod host_file_watch;

/// The kqueue watch of one file of the Rust host as a backend, judged in the default build.
#[cfg(not(feature = "kqueue"))]
mod host {
    use super::host_file_watch;
    use crate::{Backend, Changed, key};
    use std::collections::HashMap;
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};

    /// The stops of the watches of one key of the kqueue watcher of the Rust host.
    type Stops = Mutex<HashMap<String, Vec<Box<dyn FnOnce() + Send>>>>;

    /// The kqueue watcher of the Rust host: one watch of the folder of a path and of the path itself per call.
    struct HostBackend {
        changed: Changed,
        stops: Stops,
    }

    pub fn make(changed: Changed) -> Result<Box<dyn Backend>, String> {
        Ok(Box::new(HostBackend {
            changed,
            stops: Mutex::default(),
        }))
    }

    impl Backend for HostBackend {
        fn watch(&self, paths: &[PathBuf], recursive: bool) -> Result<String, String> {
            let key = key(paths, recursive);
            let mut stops = Vec::new();
            for path in paths {
                let changed = self.changed.clone();
                let named = key.clone();
                stops.push(host_file_watch::watch_file(
                    path,
                    Arc::new(move || changed(&named)),
                )?);
            }
            self.stops
                .lock()
                .unwrap()
                .entry(key.clone())
                .or_default()
                .extend(stops);
            Ok(key)
        }

        fn unwatch(&self, key: &str) -> Result<(), String> {
            let stops = self.stops.lock().unwrap().remove(key).ok_or("no watch")?;
            for stop in stops {
                stop();
            }
            Ok(())
        }

        /// The candidate has no read of the paths whose system watch it holds.
        fn held(&self) -> Result<Vec<PathBuf>, String> {
            Err("the candidate has no read of the paths it holds".into())
        }

        fn close(self: Box<Self>) -> Result<(), String> {
            for (_, stops) in self.stops.lock().unwrap().drain() {
                for stop in stops {
                    stop();
                }
            }
            Ok(())
        }
    }
}

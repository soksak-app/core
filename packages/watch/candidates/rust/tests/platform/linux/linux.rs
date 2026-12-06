//! The candidates of the Rust file watch on Linux: the inotify watcher of notify 9.0.0 and 8.2.1.

use crate::{Candidate, notify8_2, notify9};

pub fn candidates() -> Vec<Candidate> {
    vec![
        Candidate {
            name: "Rust notify 8.2.1 INotifyWatcher",
            make: &notify8_2::make::<notify8::INotifyWatcher>,
        },
        Candidate {
            name: "Rust notify 9.0.0 INotifyWatcher",
            make: &notify9::make::<notify::INotifyWatcher>,
        },
    ]
}

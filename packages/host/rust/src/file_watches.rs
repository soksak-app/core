//! The file watches of the views of a window (docs/spec/native-surfaces.md#file-watches): each view document watches through a
//! watcher of the file watch library of its own, created at its first watch and closed at the end of the document, the close of its
//! surface or the end of the window.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use soksak_watch::{Watch, Watcher};

/// One view document: its surface and its view source generation.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct View {
    pub surface: String,
    pub generation: u64,
}

/// Delivers the event of a change of a watch to the view document of the watcher, and runs the function that it is given before it
/// reads the view. It must not wait for the main thread, because a close on the main thread waits for the call that runs it.
pub type Post = Arc<dyn Fn(u64, Box<dyn FnOnce() + Send>) + Send + Sync>;

/// Receives each error of a watcher that no call returns.
pub type Failed = Arc<dyn Fn(&View, String) + Send + Sync>;

/// The watcher of each view document of a window that watches files.
pub struct FileWatches {
    inner: Arc<Inner>,
}

struct Inner {
    failed: Failed,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    watchers: HashMap<View, Arc<Watcher>>,
    /// The last ended generation of each surface: a watch of a generation at or below it is refused, so a watch call that raced with
    /// the end of its document creates no watcher that nothing closes.
    ended: HashMap<String, u64>,
    /// The changes whose post has not run, so the changes that arrive meanwhile give no second post: the post that waits runs after
    /// them, and a read at it sees them.
    pending: HashSet<(View, u64)>,
    closed: bool,
}

impl Inner {
    fn state(&self) -> MutexGuard<'_, State> {
        // default: every change of the state completes under the lock, so a panic of another holder leaves a state that is whole.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Default for FileWatches {
    /// The file watches of a window, which write each error of a watcher to the application log.
    fn default() -> FileWatches {
        FileWatches::new(Arc::new(|view: &View, error: String| {
            crate::application_log::log_error("file watch", format!("{}: {error}", view.surface));
        }))
    }
}

impl FileWatches {
    pub fn new(failed: Failed) -> FileWatches {
        FileWatches {
            inner: Arc::new(Inner {
                failed,
                state: Mutex::new(State::default()),
            }),
        }
    }

    /// Answers the watch of `paths` for the view document after the system holds every path. The same paths and recursion in one
    /// document answer the same watch, as the library does. The library refuses a list without a path and a path that is not
    /// absolute and clean, and a refusal of the system, with the texts of docs/spec/file-watch.md. `post` makes the delivery of
    /// the events of the document at its first watch.
    pub fn watch(
        &self,
        view: &View,
        paths: &[PathBuf],
        recursive: bool,
        post: impl FnOnce() -> Post,
    ) -> Result<u64, String> {
        let watcher = self.watcher_of(view, post)?;
        watcher.watch(paths, recursive).map(|watch| watch.0)
    }

    /// Returns the watcher of the view document and creates it at the first watch.
    fn watcher_of(&self, view: &View, post: impl FnOnce() -> Post) -> Result<Arc<Watcher>, String> {
        let mut state = self.inner.state();
        // default: a surface whose documents have not ended has ended no generation.
        let ended = state.ended.get(&view.surface).copied().unwrap_or(0);
        if state.closed || view.generation <= ended {
            return Err(no_view(view));
        }
        if let Some(watcher) = state.watchers.get(view) {
            return Ok(watcher.clone());
        }
        let post = post();
        let changed_view = view.clone();
        let failed_view = view.clone();
        let changed: Weak<Inner> = Arc::downgrade(&self.inner);
        let failed: Weak<Inner> = Arc::downgrade(&self.inner);
        let watcher = Arc::new(Watcher::new(
            move |watch: Watch| {
                if let Some(inner) = changed.upgrade() {
                    inner.changed(&changed_view, watch.0, &post);
                }
            },
            move |error: String| {
                if let Some(inner) = failed.upgrade() {
                    (inner.failed)(&failed_view, error);
                }
            },
        )?);
        state.watchers.insert(view.clone(), watcher.clone());
        Ok(watcher)
    }

    /// Releases one reference of a watch of the view document. A watch that the document does not hold is refused with the text of
    /// the library, also for a document that watches nothing.
    pub fn unwatch(&self, view: &View, watch: u64) -> Result<(), String> {
        let watcher = self.inner.state().watchers.get(view).cloned();
        match watcher {
            Some(watcher) => watcher.unwatch(Watch(watch)),
            None => Err(format!("file watch: no watch {watch}")),
        }
    }

    /// Closes the watcher of one view document, at the end of the document.
    pub fn end_view(&self, view: &View) {
        self.close_where(|each| each == view, Some((&view.surface, view.generation)));
    }

    /// Closes the watchers of every document of a surface, at the close of the surface.
    pub fn end_surface(&self, surface: &str) {
        self.close_where(|each| each.surface == surface, Some((surface, 0)));
    }

    /// Closes the watchers of the surfaces that `surfaces` does not list, at a placement that leaves them out.
    pub fn retain(&self, surfaces: &[&str]) {
        let stale: HashSet<String> = self
            .inner
            .state()
            .watchers
            .keys()
            .filter(|view| !surfaces.contains(&view.surface.as_str()))
            .map(|view| view.surface.clone())
            .collect();
        for surface in stale {
            self.end_surface(&surface);
        }
    }

    /// Closes every watcher of the window and refuses each later watch, at the end of the window.
    pub fn end_window(&self) {
        self.inner.state().closed = true;
        self.close_where(|_| true, None);
    }

    /// Closes the watchers of the documents that match, and records the generation through which the documents of a surface ended:
    /// the generation given, or the newest generation closed when it is 0.
    fn close_where(&self, matches: impl Fn(&View) -> bool, surface: Option<(&str, u64)>) {
        let closing: Vec<Arc<Watcher>> = {
            let mut state = self.inner.state();
            let views: Vec<View> = state
                .watchers
                .keys()
                .filter(|view| matches(view))
                .cloned()
                .collect();
            let mut closing = Vec::new();
            for view in views {
                if let Some(watcher) = state.watchers.remove(&view) {
                    closing.push(watcher);
                }
                let ended = state.ended.entry(view.surface.clone()).or_insert(0);
                if surface.is_some_and(|(_, generation)| generation == 0)
                    && view.generation > *ended
                {
                    *ended = view.generation;
                }
            }
            if let Some((surface, generation)) = surface {
                let ended = state.ended.entry(surface.to_string()).or_insert(0);
                if generation > *ended {
                    *ended = generation;
                }
            }
            state.pending.retain(|(view, _)| !matches(view));
            closing
        };
        // Close returns after the last call of changed, which posts without waiting for the main thread, so a close on the main thread
        // does not wait for it. A watch call that holds the watcher still closes it when it returns, through the drop of the last
        // reference.
        for watcher in closing {
            if let Ok(watcher) = Arc::try_unwrap(watcher)
                && let Err(error) = watcher.close()
            {
                crate::application_log::log_error("file watch", error);
            }
        }
    }
}

impl Inner {
    /// Posts the event of a change of a watch, unless a post of it waits already.
    fn changed(self: &Arc<Self>, view: &View, watch: u64, post: &Post) {
        let key = (view.clone(), watch);
        if !self.state().pending.insert(key.clone()) {
            return;
        }
        // The post clears the pending change before it reads the view, so a change after that point gives a post of its own.
        let inner = Arc::downgrade(self);
        post(
            watch,
            Box::new(move || {
                if let Some(inner) = inner.upgrade() {
                    inner.state().pending.remove(&key);
                }
            }),
        );
    }
}

/// The refusal of a watch for a view document that is not current or has ended.
pub fn no_view(view: &View) -> String {
    format!(
        "file watch: surface {} has no view of generation {}",
        view.surface, view.generation
    )
}

/// The event of a change of a watch, which names the watch and nothing else: {"sok", "event": "files.changed", "data": {watch}}.
pub fn change_message(watch: u64) -> Value {
    json!({"sok": 1, "event": "files.changed", "data": {"watch": watch}})
}

/// The argument of filesWatch: the view surface, the view source generation of the call, the paths and the recursion.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WatchCall {
    pub surface: String,
    pub generation: u64,
    pub paths: Vec<PathBuf>,
    pub recursive: bool,
}

/// The argument of filesUnwatch: the view surface, the view source generation of the call and the watch.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnwatchCall {
    pub surface: String,
    pub generation: u64,
    pub watch: u64,
}

/// The answer of filesWatch.
#[derive(Serialize)]
pub struct WatchReply {
    pub watch: u64,
}

#[cfg(test)]
#[path = "file_watches_test.rs"]
mod file_watches_test;

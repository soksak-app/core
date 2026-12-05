# File watch

[한국어](file-watch.ko.md)

This contract defines the file watch library of core: one Go package (`packages/watch/go`) and one Rust crate (`packages/watch/rust`) that a process uses to learn that files changed, held to one set of contract cases. Each process that watches files watches the system itself through its language library, so no process waits for another to learn of a change. No part of either library uses C. Implementation and verification are tracked in [features](../features.md); approval of this contract does not establish implementation.

## Watches

- A watch holds a set of absolute paths and a recursion flag. A path that is not absolute, or not clean (a `.` or `..` element, a repeated or a trailing separator), is refused with an error that names the path, and a watch of no path is refused.
- The answer of a watch comes after the system holds every path of it, so a reader that reads once after the answer misses no change after it.
- The same set of paths with the same recursion gives the same watch. Each answer counts one reference of the watch, and each unwatch releases one; the last unwatch releases the watch and the system watches that only it held.
- The system watch of a path is shared by every watch that needs it, counted by reference, so two watches that share a path hold one system watch of it, and the unwatch of one leaves the other watching.
- A watch of a folder covers its entries and the content of the files directly in it; a recursive watch of a folder covers every folder and file below it, including a folder that is created or moved into it later. A watch of a file covers the file: its content and its creation, removal and replacement.

## Events

- An event names the watch whose paths changed and says nothing else. The reader reads what changed. Several changes can give one event, and a change can give more than one event.
- Each change of a watched path gives an event after the change, so a read at the event sees the change.
- No event names a watch after its last unwatch returned.

## Missing and replaced paths

- A path that does not exist is watched through its nearest existing ancestor, and the watch takes it over when it appears, at any depth below that ancestor; its appearance is a change.
- A path that is removed is watched again through its nearest existing ancestor, and a file or folder that is created again at the path is watched again. A file replaced by a rename over it (an atomic replace) is watched as the new file.

## Resources

- A watcher holds the system watches of its watches only. Close releases every system watch and ends the delivery of events.
- A backend that holds a descriptor for each watched folder and file raises the soft limit of open descriptors of the process to its hard limit when the watcher starts, as the Go runtime does at the start of a process; an application on macOS starts with a soft limit of 256.

## Backends

The contract cases choose the backend of each language on each platform. Each candidate, a library such as fsnotify or the current `notify`, a fork that core uses, or code of core, runs the same cases with real file operations, and the result of each case is recorded. A library is used for what it passes, and code of core covers only the cases that no candidate passes, each named by the case that the libraries failed. A fork stays only with the defect of its upstream that a case shows. No code assumes the semantics of one backend: a case states the event that the contract promises, and each backend meets it or is not chosen. No backend polls, and no backend uses C.

## Cases

The cases are in `docs/spec/cases/file-watch/cases.json`. The Go package runs them in `packages/watch/go/tests` and the Rust crate in `packages/watch/rust/tests`, through a runner of each language with the same rules (`runner_test.go`, `runner_test.rs`), against the real backend of the platform. A candidate backend is judged by the same runner through the same backend interface: `watch(paths, recursive)`, `unwatch(watch)`, `close()`, and a function that receives the watch of each event.

- Each case runs in a new folder of its own, named by its real path, against a new backend.
- An operation step changes the files directly (create a folder, write a file, open a file and append to it without closing it, rename, remove) or the watches (watch, unwatch). The runner performs it itself; no other process writes.
- An expectation `changed` passes when an event that names the watch arrives after the operations since the previous expectation began, within the bound of the case file, and a read of the case folder at that event sees what those operations made. After it, the runner takes the events that arrive until none arrives for the settle time of the case file, so the next change is judged by its own events. Both times are bounds of a wait for an event.
- An expectation `quiet` passes when no event names the watch within the bound after the operations. An expectation `same` passes when two answers are one watch. An expectation `released` passes when the process holds as many descriptors as before the first watch of the case, besides the files that the case keeps open.
- A case sets the soft limit of open descriptors of the process to `descriptorLimit` when it names one, and restores the limit after it.

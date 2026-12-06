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
- The watcher answers the paths whose system watch it holds (`Held` in Go, `held` in Rust), each once however many watches share it, in order: the folder of a folder watch and each folder below a recursive one, the folder of a watched file, and the nearest existing folder of a missing path. A reader that needs to know what the system holds, such as a diagnostic record, reads it there.
- A backend that holds a descriptor for each watched folder and file raises the soft limit of open descriptors of the process to its hard limit when the watcher starts, as the Go runtime does at the start of a process; an application on macOS starts with a soft limit of 256.
- The Go package starts its goroutine through the function that the process passes to `New`, the goroutine entrance of the process, so a panic of the watcher is recovered and recorded as a panic of any goroutine of the process ([logging](logging.md)); the Rust crate starts a named thread, whose panic the panic hook of the process records.

## Backends

The contract cases choose the backend of each language on each platform. Each candidate, a library such as fsnotify or the current `notify`, a fork that core uses, or code of core, runs the same cases with real file operations, and the result of each case is recorded. A library is used for what it passes, and code of core covers only the cases that no candidate passes, each named by the case that the libraries failed. A fork stays only with the defect of its upstream that a case shows. No code assumes the semantics of one backend: a case states the event that the contract promises, and each backend meets it or is not chosen. No backend polls, and no backend uses C.

| Language | macOS |
| --- | --- |
| Go | fsnotify of the fork `github.com/min-0-max/fsnotify` v1.10.1-soksak.1, kqueue |
| Rust | kqueue code of core (`src/platform/darwin/kqueue.rs`) |

The candidate runs on Linux choose the Linux backends; no case has chosen them yet. Candidates: fsnotify upstream and the fork (Go), the INotifyWatcher of `notify` 9.0.0 and inotify code of core (Rust), and the inotify watcher of the files sidecar. Until then the Go package runs fsnotify and the Rust crate the INotifyWatcher of `notify` 9.0.0 on Linux, which no case has chosen.

The cases chose them as follows on macOS:

- FSEvents is no backend: the FsEventWatcher of `notify` 9.0.0 and 8.2.1 delivers no event for the second append to a file that its writer keeps open (`append-to-an-open-file-in-a-subfolder`, `append-to-an-open-file-of-a-watched-file`), and loses the events of a watch while the watch of another path restarts its stream (`a-new-watch-keeps-the-events-of-a-watch-that-exists`). The kqueue of the kernel reports each write of a held file, so both languages watch through kqueue.
- Go: fsnotify passes the cases of a folder watched alone, an append to an open file and an atomic replace. fsnotify 1.10.1 loses the name of a file that is removed right after its folder reported it, so a file of that name created later gives no event (`a-file-created-and-removed-at-once-many-times` and `delete-and-create-again-in-a-watched-folder` failed in every run, through the library and alone); the fork serializes the registration and releases a file whose link count is zero at its registration, and passes them. The fork stays until an fsnotify release carries the change.
- Rust: no Rust library passes the kqueue cases. The KqueueWatcher of `notify` 9.0.0 and 8.2.1 delivers no event for a write to a file of a folder watched alone (`write-to-a-file-of-a-folder-that-is-watched-alone`) and loses the name of a file created and removed at once (`a-file-created-and-removed-at-once-many-times`), and the kqueue watcher of one file of the Rust host watches no folder. The crate holds kqueue code of its own, which registers a held folder with its files as fsnotify does and carries a token of its own in each registration.
- Both libraries hold the rest of the contract above the system watch, because no candidate has it: the recursion over the folders of a recursive watch, the watch of a missing path through its nearest existing folder, the watch of a file through its folder, the same watch for the same paths and recursion, the reference count of a system watch, the refusal of a path that is not absolute and clean, and the raise of the descriptor limit: a kqueue backend holds a descriptor for each watched folder and file, and the KqueueWatcher of `notify` fails `a-recursive-watch-of-a-large-tree` at the limit of an application.

## Cases

The cases are in `docs/spec/cases/file-watch/cases.json`. The Go package runs them in `packages/watch/go/tests` and the Rust crate in `packages/watch/rust/tests`, through a runner of each language with the same rules (the package `packages/watch/go/cases` and the module `cases` of the crate, built with its feature `cases`), against the real backend of the platform. A candidate backend is judged by the same runner through the same backend interface: `watch(paths, recursive)`, `unwatch(watch)`, `held()`, `close()`, and a function that receives the watch of each event.

`make measure-watch-candidates` runs the cases against every candidate of the platform that it runs on, macOS or Linux, and against both libraries, and writes `build/watch-candidates/<platform>/table-<platform>.md`: the result of each case per candidate, the count of passed cases and the reason of each failure, beside the output of each run. The candidates are the projects of `packages/watch/candidates`: a Go module that judges fsnotify upstream (`go.mod`) and the fork (`go.fork.mod`), and a Rust workspace of its own that judges `notify` 9.0.0 and 8.2.1 with each backend of the platform and, on macOS, a copy of the kqueue watcher of one file of the Rust host. `go.sum`, `go.fork.sum` and `Cargo.lock` pin their dependencies. A watcher of a sidecar is judged in its own repository, with the same case file.

- Each case runs in a new folder of its own, named by its real path, against a new backend.
- An operation step changes the files directly (create a folder, write a file, open a file and append to it without closing it, rename, remove) or the watches (watch, unwatch). The runner performs it itself; no other process writes.
- An expectation `changed` passes when an event that names the watch arrives after the operations since the previous expectation began, within the bound of the case file, and a read of the case folder at that event sees what those operations made. After it, the runner takes the events that arrive until none arrives for the settle time of the case file, so the next change is judged by its own events. Both times are bounds of a wait for an event.
- An expectation `quiet` passes when no event names the watch within the bound after the operations. An expectation `same` passes when two answers are one watch. An expectation `held` passes when the paths that the backend answers as held are the paths of the step, each once (`.` names the folder of the case). An expectation `released` passes when the process holds as many descriptors as before the first watch of the case, besides the files that the case keeps open.
- A case sets the soft limit of open descriptors of the process to `descriptorLimit` when it names one, and restores the limit after it.

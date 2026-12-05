# Agent session surfaces plan

Status: accepted direction; the parts below are developed on the main line and land as each is proved. The canonical task checklist is [features](../features.md). This plan describes pending work; incorporated contracts belong in the specifications.

## Why

Agent CLIs (claude, codex) run in terminal tabs, and a tab overlay shows the same session as a GUI over the tab. The GUI reads the session files, reads the live boxes from the screen, and sends every input through the terminal. Its views draw with the components and the theme tokens of core. Every wait of the plugins and sidecars involved is an event or a subscription; time is an input only where nothing else can tell the state, such as elapsed time, a stall heartbeat or a cursor blink.

## Parts

| Item | Contract | State |
| --- | --- | --- |
| F1865 | the view component kit `@soksak/plugin-api/ui` | on main |
| F1867 | every theme token to a view | on main |
| F1870 | signal records hold no command line | on main |
| F1868 | surface presentations `tab` and `modal`, the modal queue, `core.url.open {url, target?}`, `sok open`, the kit `Link` | committed, lands next |
| F1869 | a hidden tab keeps its program state; `core.tab.read {tab}` | proved in an application instance |
| F1876+ | one program state rule for owned sessions and hidden tabs; the activity of a hidden tab | in progress |
| F1873 | screen events of owned sessions: `{operation: "watch", session, enabled}` to the sidecar, `session.screen` to the owner, `runtime.session.watch` in views | contract written, implementation in progress |
| F1872 | the body of an empty card states that it is empty and offers `core.card.empty-add {card}` | proved in an application instance, checks running |
| F1871 | `runtime.files.watch(paths, listener, {recursive})` on one file watch library per language | planned |
| F1874 | every timer of the product code states its reason | committed, lands next |
| F1882 | an activation on Windows waits for `EVENT_SYSTEM_FOREGROUND` | committed, lands next |
| F1875 | test time bounds that match the work they bound | in progress |

## File watching: one library per language

Four places watch files on their own today: the Go host (fsnotify), the Rust host (its own kqueue), sidecar-files (its own kqueue and inotify) and sidecar-vt (notify 8.2, whose FSEvents watcher missed appends in a subfolder and whose kqueue watcher delivered a rename late).

Core provides the watcher as a pair, one Go package and one Rust crate, held to one set of contract cases under the host rules of [hosts](../spec/hosts.md). The Go host and sidecar-files use the Go package; the Rust host and sidecar-vt use the Rust crate. Each process watches the system itself, so no process waits for another to wake it. No part of it uses C.

The contract cases choose the backend, and nothing has a place for being there already:

- Each candidate for each platform, a library such as fsnotify or the current `notify`, the fork that the Go host uses or code of our own, runs the same contract cases with real file operations on macOS and Linux, and the result of each case is recorded.
- A library is used for what it passes, and code of our own covers only the cases that no candidate passes, each named by the case that the libraries failed.
- The code that stands today is a candidate like any other: the fsnotify fork of the Go host, the kqueue watcher of the Rust host, the kqueue and inotify code of sidecar-files and `notify` 8.2 of sidecar-vt are replaced where they fail a case, and a fork stays only with the defect of its upstream that a case shows.
- The measurements recorded for the policy file watch of the hosts (H10 of [hosts](../spec/hosts.md)) are run again as contract cases on the current versions, because they decide nothing for a version that they did not measure.
- No code assumes the semantics of one backend: a case states the event that the contract promises, and each backend meets it or is not chosen.

- A watch holds absolute paths, recursive or not, and answers after the system holds every path, so a reader reads once after the answer and misses nothing after it.
- The same paths and recursion give the same watch; a system watch per path is shared by reference count.
- An event says that something changed and names the watch; the reader reads what changed.
- A missing path is watched through its nearest existing ancestor and taken over when it appears; a file that is removed and created again is watched again.
- No polling backend. The macOS backend for recursive watches is chosen by measurement; the contract cases run on macOS and Linux and perform file operations directly.

`runtime.files.watch` (F1871) is the plugin contract on top: the reply `{watch}` comes after the system holds the paths (`stop.ready`), `files.changed {watch}` invalidates, and a watch ends with `unwatch`, the close of its surface, the end of its view document or the close of its window.

## What a replacing workbench carries

A workbench that replaces the current one carries these contracts and runs their shared cases:

1. Tab overlays (F1844, F1851–F1855): the overlay surface kind `overlay/<tab>/<plugin>.<id>`, the toggle in the card head and the overlay state.
2. The view import map entry `@soksak/plugin-api/ui` (F1865) and every theme token to a view (F1867).
3. Surface presentations and the modal queue (F1868), `core.url.open`.
4. The program state of a hidden tab and `core.tab.read` (F1869), with the one program state rule (F1876+).
5. The empty card body and `core.card.empty-add` (F1872).
6. Owned session screen events (F1873).
7. `runtime.files.watch` (F1871) on the file watch library, with Linux on inotify.

## Acceptance

Each item has a Red test that fails before it and a Green run after it, passes the checks of its repository, and is proved in a disposable application instance with a capture before and after each action. A part proved only by tests says so in its item.

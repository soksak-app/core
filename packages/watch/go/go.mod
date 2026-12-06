module github.com/soksak-app/core/packages/watch/go

go 1.27.3

require github.com/fsnotify/fsnotify v1.10.1

require golang.org/x/sys v0.13.0 // indirect

// The kqueue backend of fsnotify 1.10.1 loses the watch of a file name when the file is removed right after the folder reports
// it: the reader opens the new file, the file is unlinked before its registration, and the table keeps the name, so a file of
// that name created later gets no event (the cases a-file-created-and-removed-at-once-many-times and
// delete-and-create-again-in-a-watched-folder of docs/spec/cases/file-watch/cases.json fail on upstream and pass on the fork).
// The fork release v1.10.1-soksak.1, built on tag v1.10.1, serializes the registration and releases a file whose link count is
// zero at its registration. The backend also sent the Create of a new file before it registered the file, so a write or a removal
// between the two gave no event (F1933); v1.10.1-soksak.2 registers the file first. The replace is removed when an fsnotify release
// carries the changes.
replace github.com/fsnotify/fsnotify => github.com/min-0-max/fsnotify v1.10.1-soksak.2

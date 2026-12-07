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
// between the two gave no event (F1933); v1.10.1-soksak.2 registers the file first. The Windows backend asks ReadDirectoryChangesW
// for names and last write times only, and the system detects a change of the last write time only when the file is written to the
// disk, so an append to an open file gave no event (append-to-an-open-file-of-a-watched-file and
// append-to-an-open-file-in-a-subfolder on Windows), and its
// Remove resolves the path to the folder, so the Remove of a folder that was renamed or deleted failed with the error of
// GetFileAttributes and kept its handle (rename-into-and-out-of-a-watched-folder and delete-and-create-again-of-a-recursive-folder);
// v1.10.1-soksak.3 also asks for size changes and finds the watch of a Remove by its path. The replace is removed when an fsnotify
// release carries the changes.
replace github.com/fsnotify/fsnotify => github.com/min-0-max/fsnotify v1.10.1-soksak.3

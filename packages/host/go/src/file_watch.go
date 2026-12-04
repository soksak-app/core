package host

import (
	"errors"
	"fmt"

	"github.com/fsnotify/fsnotify"
)

// entryWatcher returns a watcher of the entries of folder, which the watch of the policy file and the watch of the plugin folders
// use (docs/spec/logging.md#classes-and-policy). Add of fsnotify registers the creation, the writes, the removal, the rename and the
// attribute changes of the entries only (fsnotify.Create, Write, Remove, Rename and Chmod; on Linux the inotify mask without
// IN_OPEN, IN_ACCESS and IN_CLOSE_NOWRITE), so an opening, a read, a listing and a close of an entry are no change, and a reader
// that reads a file after each notification does not notify itself again. A failed Add closes the watcher, and an error of that
// close joins the error of the Add.
func entryWatcher(folder string) (*fsnotify.Watcher, error) {
	watcher, err := fsnotify.NewWatcher()
	if err != nil {
		return nil, err
	}
	if err := watcher.Add(folder); err != nil {
		if closeErr := watcher.Close(); closeErr != nil {
			return nil, errors.Join(err, fmt.Errorf("close: %w", closeErr))
		}
		return nil, err
	}
	return watcher, nil
}

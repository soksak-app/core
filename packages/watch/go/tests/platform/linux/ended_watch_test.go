//go:build linux

package linux

// Checks the unwatch of a folder that the system already stopped watching on Linux (src/platform/linux/ended.go).

import (
	"os"
	"path/filepath"
	"testing"

	watch "github.com/soksak-app/core/packages/watch/go/src"
	// The layer of the system registers itself in the init of its package.
	_ "github.com/soksak-app/core/packages/watch/go/src/platform/linux"
)

// The kernel ends the watch of a folder when the folder is removed, before the reader of the events reads that end; the unwatch
// that releases the folder in that time is no error. The test holds the goroutine of the watcher, so the reader of fsnotify stops
// at its first event, the creation of a file, and has not read the end of the watch of the removed folder when the unwatch runs.
// contract: platform.linux.watch.unwatch-of-an-ended-watch-is-no-error
func TestTheUnwatchOfAFolderThatTheSystemStoppedWatchingIsNoError(t *testing.T) {
	root := t.TempDir()
	folder := filepath.Join(root, "b")
	if err := os.Mkdir(folder, 0o700); err != nil {
		t.Fatal(err)
	}
	var run func()
	watcher, err := watch.New(func(_ string, fn func()) { run = fn }, func(watch.Watch) {}, func(err error) {
		t.Errorf("watch: %v", err)
	})
	if err != nil {
		t.Fatal(err)
	}
	defer func() {
		go run()
		if err := watcher.Close(); err != nil {
			t.Error(err)
		}
	}()
	id, err := watcher.Watch([]string{root}, true)
	if err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(root, "a"), nil, 0o600); err != nil {
		t.Fatal(err)
	}
	if err := os.Remove(folder); err != nil {
		t.Fatal(err)
	}
	if err := watcher.Unwatch(id); err != nil {
		t.Fatalf("the unwatch after the removal of %s answered %v, want no error", folder, err)
	}
}

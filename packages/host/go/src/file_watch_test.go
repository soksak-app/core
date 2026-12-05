package host

// The watcher of the file watches reports the changes of the entries and no access to them (docs/spec/logging.md#classes-and-policy):
// a read of the watched file or a listing of the watched folder is no change. The checks read and list the entries with the real
// watcher of the platform, then create a marker entry in the watched folder; inotify delivers the events of one watcher in their
// order, so every event of the reads arrives before the creation of the marker.

import (
	"os"
	"path/filepath"
	"testing"
	"time"

	"github.com/fsnotify/fsnotify"
)

// eventsBefore returns the events that watcher delivered before the creation of marker; the bound of the wait only ends a check
// that hangs.
func eventsBefore(t *testing.T, watcher *fsnotify.Watcher, marker string) []fsnotify.Event {
	t.Helper()
	var before []fsnotify.Event
	hang := time.After(10 * time.Second)
	for {
		select {
		case event := <-watcher.Events:
			if event.Name == marker {
				return before
			}
			before = append(before, event)
		case err := <-watcher.Errors:
			t.Fatalf("watch: %v", err)
		case <-hang:
			t.Fatalf("no event of the creation of %s within 10 s", marker)
		}
	}
}

// closeWatcher closes watcher at the end of the check and fails the check on an error of the close.
func closeWatcher(t *testing.T, watcher *fsnotify.Watcher) {
	t.Cleanup(func() {
		if err := watcher.Close(); err != nil {
			t.Errorf("close the watcher: %v", err)
		}
	})
}

// contract: log.policy.watch-takes-no-access-as-a-change
func TestAReadOfTheWatchedFileIsNoChange(t *testing.T) {
	folder := t.TempDir()
	file := filepath.Join(folder, "log-policy.json")
	if err := os.WriteFile(file, []byte("{}\n"), 0o600); err != nil {
		t.Fatal(err)
	}
	watcher, err := entryWatcher(folder)
	if err != nil {
		t.Fatal(err)
	}
	closeWatcher(t, watcher)
	// The policy watch also watches the file itself after its first event.
	if err := watcher.Add(file); err != nil {
		t.Fatal(err)
	}
	for range 3 {
		data, err := os.ReadFile(file)
		if err != nil || string(data) != "{}\n" {
			t.Fatalf("read %s: %q, %v", file, data, err)
		}
	}
	marker := filepath.Join(folder, "marker")
	if err := os.WriteFile(marker, nil, 0o600); err != nil {
		t.Fatal(err)
	}
	if before := eventsBefore(t, watcher, marker); len(before) != 0 {
		t.Fatalf("the reads of the watched file were reported as %v", before)
	}
}

// contract: log.policy.watch-takes-no-access-as-a-change
func TestAListingOfTheWatchedFolderIsNoChange(t *testing.T) {
	folder := t.TempDir()
	plugins := filepath.Join(folder, "plugins")
	if err := os.MkdirAll(filepath.Join(plugins, "probe"), 0o755); err != nil {
		t.Fatal(err)
	}
	watcher, err := entryWatcher(plugins)
	if err != nil {
		t.Fatal(err)
	}
	closeWatcher(t, watcher)
	for range 3 {
		entries, err := os.ReadDir(plugins)
		if err != nil || len(entries) != 1 {
			t.Fatalf("list %s: %v, %v", plugins, entries, err)
		}
	}
	marker := filepath.Join(plugins, "marker")
	if err := os.WriteFile(marker, nil, 0o600); err != nil {
		t.Fatal(err)
	}
	if before := eventsBefore(t, watcher, marker); len(before) != 0 {
		t.Fatalf("the listings of the watched folder were reported as %v", before)
	}
}

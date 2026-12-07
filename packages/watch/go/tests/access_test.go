package tests

// An access to a watched path is no change (docs/spec/file-watch.md): a read of a watched file and a listing of a watched folder call
// no function of the watch, so a reader that reads a file after each change does not notify itself again. The check reads and lists
// the watched paths, then creates a file in a folder of another watch; the watcher delivers the events of its system watcher in their
// order, so a change that a read gave arrives before the change of the other watch.

import (
	"os"
	"path/filepath"
	"testing"
	"time"

	watch "github.com/soksak-app/core/packages/watch/go/src"
)

// contract: file-watch.library.an-access-is-no-change
func TestAReadOfAWatchedFileAndAListingOfAWatchedFolderAreNoChange(t *testing.T) {
	root, err := filepath.EvalSymlinks(t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	watched := filepath.Join(root, "watched")
	file := filepath.Join(watched, "policy.json")
	marker := filepath.Join(root, "marker")
	for _, folder := range []string{watched, marker} {
		if err := os.Mkdir(folder, 0o700); err != nil {
			t.Fatal(err)
		}
	}
	if err := os.WriteFile(file, []byte("{}\n"), 0o600); err != nil {
		t.Fatal(err)
	}
	changes := make(chan watch.Watch, 64)
	watcher, err := watch.New(func(_ string, fn func()) { go fn() }, func(id watch.Watch) { changes <- id },
		func(err error) { t.Errorf("watcher error: %v", err) })
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() {
		if err := watcher.Close(); err != nil {
			t.Errorf("close the watcher: %v", err)
		}
	})
	// The log policy watches its file; the plugins watch watches its folder.
	ofFile, err := watcher.Watch([]string{file}, false)
	if err != nil {
		t.Fatal(err)
	}
	ofFolder, err := watcher.Watch([]string{watched}, false)
	if err != nil {
		t.Fatal(err)
	}
	ofMarker, err := watcher.Watch([]string{marker}, false)
	if err != nil {
		t.Fatal(err)
	}
	for range 3 {
		data, err := os.ReadFile(file)
		if err != nil || string(data) != "{}\n" {
			t.Fatalf("read %s: %q, %v", file, data, err)
		}
		entries, err := os.ReadDir(watched)
		if err != nil || len(entries) != 1 {
			t.Fatalf("list %s: %v, %v", watched, entries, err)
		}
	}
	if err := os.WriteFile(filepath.Join(marker, "created"), nil, 0o600); err != nil {
		t.Fatal(err)
	}
	// The bound only ends a check that hangs: the creation gives a change within the bound of the contract cases.
	deadline := time.After(eventBound)
	for {
		select {
		case id := <-changes:
			switch id {
			case ofMarker:
				return
			case ofFile:
				t.Fatal("the reads of the watched file were reported as a change of its watch")
			case ofFolder:
				t.Fatal("the listings of the watched folder were reported as a change of its watch")
			default:
				t.Fatalf("a change of the unknown watch %d", id)
			}
		case <-deadline:
			t.Fatalf("no change of the marker folder within %s after the creation of a file in it", eventBound)
		}
	}
}

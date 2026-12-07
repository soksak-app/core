package tests

// A file that appears in a watched folder is held by the system before its event is delivered, so a write that the reader makes or
// sees right after that event gives an event of its own (F1933).

import (
	"os"
	"path/filepath"
	"testing"
	"time"

	watch "github.com/soksak-app/core/packages/watch/go/src"
)

// The bound of an event of the contract cases (eventBoundMs of docs/spec/cases/file-watch/cases.json): a change that gives no event
// within it gives none, so the test fails with the change instead of waiting for the limit of the runner.
const eventBound = 2000 * time.Millisecond

// contract: file-watch.library.a-write-at-the-event-of-a-created-file-gives-an-event
func TestAWriteAtTheEventOfACreatedFileGivesAnEvent(t *testing.T) {
	for round := range 50 {
		folder, err := filepath.EvalSymlinks(t.TempDir())
		if err != nil {
			t.Fatal(err)
		}
		file := filepath.Join(folder, "file")
		// reads holds the content of the file that each event of the watch reads; the first event reads the file and then writes it,
		// as a writer that writes a file right after creating it does while its reader reads the creation, so the write lands right
		// after the event of the creation.
		reads := make(chan string, 64)
		wrote := false
		watcher, err := watch.New(func(_ string, fn func()) { go fn() }, func(watch.Watch) {
			content, _ := os.ReadFile(file)
			reads <- string(content)
			if !wrote {
				wrote = true
				if err := os.WriteFile(file, []byte("written at the event"), 0o600); err != nil {
					t.Errorf("round %d: write at the event: %v", round, err)
				}
			}
		}, func(err error) { t.Errorf("round %d: watcher error: %v", round, err) })
		if err != nil {
			t.Fatal(err)
		}
		if _, err := watcher.Watch([]string{folder}, false); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(file, nil, 0o600); err != nil {
			t.Fatal(err)
		}
		// The first event reads the file before its write; an event after the write reads it.
		first := <-reads
		deadline := time.After(eventBound)
		for read := first; read != "written at the event"; {
			select {
			case read = <-reads:
			case <-deadline:
				t.Fatalf("round %d: no event within %s after a write at the event of the created file (the first event read %q)", round, eventBound, first)
			}
		}
		if err := watcher.Close(); err != nil {
			t.Fatal(err)
		}
	}
}

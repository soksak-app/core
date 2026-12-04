//go:build windows

package system_test

import (
	"os"
	"path/filepath"
	"testing"
	"time"

	"github.com/fsnotify/fsnotify"
)

// The Go host watches the log policy and the plugin folders with fsnotify, which watches a folder on Windows through
// ReadDirectoryChangesW: the watch of the folder of a file, with the file added after each event of its name, as watchPolicyFile does.

// nextEvent returns the next event of the name, or fails after 10 s, which only ends a check that hangs.
func nextEvent(t *testing.T, watcher *fsnotify.Watcher, name, what string) fsnotify.Event {
	t.Helper()
	deadline := time.After(10 * time.Second)
	for {
		select {
		case event := <-watcher.Events:
			if filepath.Base(event.Name) == name {
				if err := watcher.Add(filepath.Join(filepath.Dir(event.Name), name)); err != nil && !os.IsNotExist(err) {
					t.Fatalf("renew the watch after %s: %v", what, err)
				}
				return event
			}
		case err := <-watcher.Errors:
			t.Fatalf("watch error after %s: %v", what, err)
		case <-deadline:
			t.Fatalf("no event of %s after %s within 10 s", name, what)
		}
	}
}

// drain takes the events that one change sends more than once.
func drain(watcher *fsnotify.Watcher) {
	for {
		select {
		case <-watcher.Events:
		case <-time.After(200 * time.Millisecond):
			return
		}
	}
}

// contract: platform.windows.watch.change-creation-removal-is-delivered
func TestAWriteACreationAReplacementAndARemovalOfTheWatchedFileAreDelivered(t *testing.T) {
	folder := t.TempDir()
	file := filepath.Join(folder, "log-policy.json")
	watcher, err := fsnotify.NewWatcher()
	if err != nil {
		t.Fatal(err)
	}
	defer func() {
		if err := watcher.Close(); err != nil {
			t.Errorf("close the watch: %v", err)
		}
	}()
	if err := watcher.Add(folder); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(file, []byte("{}\n"), 0o600); err != nil {
		t.Fatal(err)
	}
	nextEvent(t, watcher, "log-policy.json", "its creation")
	drain(watcher)
	appended, err := os.OpenFile(file, os.O_APPEND|os.O_WRONLY, 0)
	if err != nil {
		t.Fatal(err)
	}
	if _, err := appended.WriteString("{}\n"); err != nil {
		t.Fatal(err)
	}
	if err := appended.Close(); err != nil {
		t.Fatal(err)
	}
	nextEvent(t, watcher, "log-policy.json", "a write in place")
	drain(watcher)
	replacement := file + ".new"
	if err := os.WriteFile(replacement, []byte("{\"a\":1}\n"), 0o600); err != nil {
		t.Fatal(err)
	}
	if err := os.Rename(replacement, file); err != nil {
		t.Fatal(err)
	}
	nextEvent(t, watcher, "log-policy.json", "its replacement")
	drain(watcher)
	if err := os.Remove(file); err != nil {
		t.Fatal(err)
	}
	nextEvent(t, watcher, "log-policy.json", "its removal")
}

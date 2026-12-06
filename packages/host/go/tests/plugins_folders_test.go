package host_test

// Checks the count of the plugin folders that the host watches (docs/spec/installation.md#plugin-operations-in-the-application).

import (
	"context"
	"os"
	"path/filepath"
	"testing"

	"github.com/soksak-app/core/packages/host/go/tests/support"
)

// contract: plugins.folders.count-follows-a-folder-added-or-removed
func TestPluginFolderCountFollowsAFolderAddedOrRemoved(t *testing.T) {
	config := t.TempDir()
	if err := os.Mkdir(filepath.Join(config, "plugins"), 0o755); err != nil {
		t.Fatal(err)
	}
	plugins, _ := support.NewPlugins(t, config)
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	counts := newFolderCounts()
	if err := plugins.WatchFolders(ctx, counts.changed); err != nil {
		t.Fatal(err)
	}
	folder := filepath.Join(config, "plugins", "probe")
	if err := os.Mkdir(folder, 0o755); err != nil {
		t.Fatal(err)
	}
	counts.await(t, 1)
	if err := os.Remove(folder); err != nil {
		t.Fatal(err)
	}
	counts.await(t, 0)
}

// contract: plugins.folders.count-follows-a-folder-added-or-removed
func TestPluginFolderCountFollowsThePluginsFolderRemovedAndCreatedAgain(t *testing.T) {
	config := t.TempDir()
	plugins, _ := support.NewPlugins(t, config)
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	counts := newFolderCounts()
	if err := plugins.WatchFolders(ctx, counts.changed); err != nil {
		t.Fatal(err)
	}
	if err := os.Remove(filepath.Join(config, "plugins")); err != nil {
		t.Fatal(err)
	}
	if err := os.MkdirAll(filepath.Join(config, "plugins", "probe"), 0o755); err != nil {
		t.Fatal(err)
	}
	counts.await(t, 1)
}

// folderCounts holds the counts that the watch of the plugin folders delivered. A wait ends at the delivery of the count it waits
// for, which the watch makes at the event of the folder change, and a wait for the count that was delivered last ends at once, so
// a wait is decided by the events alone and can be repeated. It has no time limit of its own: a count that never comes ends the
// test at the limit of the test binary, whose goroutine dump shows the wait.
type folderCounts struct {
	delivered chan int
	last      int
	seen      bool
}

func newFolderCounts() *folderCounts {
	return &folderCounts{delivered: make(chan int, 64)}
}

// changed is the callback of the watch.
func (c *folderCounts) changed(count int) { c.delivered <- count }

// await waits for the delivery of want. Each test changes one folder at a time, so a delivered count other than want fails at once.
func (c *folderCounts) await(t *testing.T, want int) {
	t.Helper()
	if c.seen && c.last == want {
		return
	}
	got := <-c.delivered
	c.last, c.seen = got, true
	if got != want {
		t.Fatalf("folder count %d, want %d", got, want)
	}
}

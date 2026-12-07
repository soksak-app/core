package candidates

// The candidate fsnotify, upstream by go.mod or the fork by go.fork.mod, judged as the library alone by the runner of the file watch
// cases (docs/spec/file-watch.md#backends): each path of a watch is one Add, an unwatch is one Remove per path, and an event names
// each watch whose path is the event path, its folder, or an ancestor of it for a recursive watch. fsnotify has no recursive watch,
// so a recursive watch is the Add of its path.

import (
	"fmt"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"sync"
	"testing"

	"github.com/fsnotify/fsnotify"

	"github.com/soksak-app/core/packages/watch/go/cases"
)

type rawWatch struct {
	paths     []string
	recursive bool
}

type watchTable struct {
	mu      sync.Mutex
	watches map[string]rawWatch
}

func watchKey(paths []string, recursive bool) string {
	sorted := slices.Clone(paths)
	slices.Sort(sorted)
	return fmt.Sprintf("%v %v", sorted, recursive)
}

func (table *watchTable) matching(name string) []string {
	table.mu.Lock()
	defer table.mu.Unlock()
	var names []string
	for key, watch := range table.watches {
		for _, path := range watch.paths {
			if name == path || filepath.Dir(name) == path || (watch.recursive && strings.HasPrefix(name, path+"/")) {
				names = append(names, key)
				break
			}
		}
	}
	return names
}

type fsnotifyBackend struct {
	watchTable
	watcher *fsnotify.Watcher
	done    chan struct{}
}

func newFsnotify(changed func(string)) (cases.Backend, error) {
	watcher, err := fsnotify.NewWatcher()
	if err != nil {
		return nil, err
	}
	backend := &fsnotifyBackend{watchTable: watchTable{watches: map[string]rawWatch{}}, watcher: watcher, done: make(chan struct{})}
	go func() {
		defer close(backend.done)
		for {
			select {
			case event, open := <-watcher.Events:
				if !open {
					return
				}
				for _, key := range backend.matching(event.Name) {
					changed(key)
				}
			case err, open := <-watcher.Errors:
				if !open {
					return
				}
				fmt.Fprintf(os.Stderr, "fsnotify: %v\n", err)
			}
		}
	}()
	return backend, nil
}

func (b *fsnotifyBackend) Watch(paths []string, recursive bool) (string, error) {
	for _, path := range paths {
		if err := b.watcher.Add(path); err != nil {
			return "", err
		}
	}
	key := watchKey(paths, recursive)
	b.mu.Lock()
	b.watches[key] = rawWatch{paths: paths, recursive: recursive}
	b.mu.Unlock()
	return key, nil
}

func (b *fsnotifyBackend) Unwatch(key string) error {
	b.mu.Lock()
	watch := b.watches[key]
	delete(b.watches, key)
	b.mu.Unlock()
	for _, path := range watch.paths {
		if err := b.watcher.Remove(path); err != nil {
			return err
		}
	}
	return nil
}

// Held answers the paths that fsnotify watches, one Add each.
func (b *fsnotifyBackend) Held() ([]string, error) { return b.watcher.WatchList(), nil }

func (b *fsnotifyBackend) Close() error {
	err := b.watcher.Close()
	<-b.done
	return err
}

func TestFsnotifyCandidate(t *testing.T) { cases.RunCases(t, newFsnotify) }

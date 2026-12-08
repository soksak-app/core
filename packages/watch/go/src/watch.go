// Package watch is the file watch library of core in Go (docs/spec/file-watch.md): a watcher holds watches of absolute paths,
// recursive or not, and calls a function with the watch whose paths changed.
//
// fsnotify watches each path: its kqueue backend on macOS passes the cases of a folder that is watched alone, an append to an open
// file and an atomic replace (docs/spec/cases/file-watch/cases.json), and its inotify backend on Linux passes the cases of a folder
// that is watched alone and an append to an open file; the cases chose fsnotify on both (docs/spec/file-watch.md#backends). The fork
// changes only the kqueue backend, so Linux runs the inotify code of fsnotify 1.10.1. fsnotify has no
// recursive watch, no watch of a missing path, no watch that follows a removed and created path, and one watch of a path for every
// caller, so this package holds the rest of the contract, each part named by the cases that fsnotify fails:
//
//   - append-to-an-open-file-in-a-subfolder, rename-into-and-out-of-a-watched-folder, a-recursive-watch-of-a-large-tree and, on
//     Linux, a-write-right-after-the-answer-is-seen: a recursive watch watches every folder below its path, and a folder created or
//     moved into it.
//   - missing-file-appears-several-levels-deep and missing-folder-appears-several-levels-deep: a missing path is watched through its
//     nearest existing folder and taken over when it appears.
//   - delete-and-create-again-of-a-watched-file, delete-and-create-again-of-a-recursive-folder and, on Linux,
//     atomic-replace-of-a-watched-file: a file is watched through its folder, and a removed path is watched again through its nearest
//     existing folder.
//   - two-watches-of-the-same-paths-then-one-unwatch and two-watches-that-share-a-path-then-one-unwatch: the same paths and
//     recursion give one watch, and the system watch of a path is counted by reference.
//   - the-held-paths-are-one-system-watch-per-path: the watcher answers the paths whose system watch it holds, which no backend
//     answers for the watches of the contract.
//   - a-relative-path-is-refused: a path that is not absolute and clean is refused.
package watch

import (
	"errors"
	"fmt"
	"io/fs"
	"maps"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"sync"
	"syscall"

	"github.com/fsnotify/fsnotify"

	"github.com/soksak-app/core/packages/watch/go/src/platform"
	_ "github.com/soksak-app/core/packages/watch/go/src/platform/darwin"
	_ "github.com/soksak-app/core/packages/watch/go/src/platform/linux"
	_ "github.com/soksak-app/core/packages/watch/go/src/platform/windows"
)

// Watch names one watch of a watcher: the same paths and recursion give the same Watch.
type Watch uint64

// Watcher holds the watches of one consumer. Each change of a watched path calls changed with the watch, on the goroutine of the
// watcher, one call at a time; failed receives each error of the system watch that no call returns. changed and failed must not
// call the watcher: Unwatch waits for a call of changed that is running.
type Watcher struct {
	changed  func(Watch)
	failed   func(error)
	platform platform.Platform
	system   *fsnotify.Watcher
	ended    chan struct{}
	// delivery is held during each call of changed, so Unwatch returns after a call that names its watch.
	delivery sync.Mutex

	mu      sync.Mutex
	next    Watch
	byKey   map[string]*watch
	byID    map[Watch]*watch
	held    map[string]int
	closing bool
}

type watch struct {
	id        Watch
	key       string
	roots     []string
	recursive bool
	refs      int
	// holds are the paths whose system watch this watch holds, one reference each.
	holds map[string]bool
	// present records whether each root existed at the last reconcile, so a root that appears or disappears is a change.
	present map[string]bool
}

// New starts a watcher. start runs a function in a goroutine of the given name; the process passes its goroutine entrance, which
// recovers and records a panic of the goroutine of the watcher as it does for its own. start, changed and failed are required.
func New(start func(name string, fn func()), changed func(Watch), failed func(error)) (*Watcher, error) {
	if start == nil || changed == nil || failed == nil {
		return nil, errors.New("file watch: start, changed and failed are required")
	}
	current, err := platform.Current()
	if err != nil {
		return nil, err
	}
	if err := current.RaiseDescriptorLimit(); err != nil {
		return nil, fmt.Errorf("file watch: %w", err)
	}
	system, err := fsnotify.NewWatcher()
	if err != nil {
		return nil, fmt.Errorf("file watch: %w", err)
	}
	w := &Watcher{
		changed:  changed,
		failed:   failed,
		platform: current,
		system:   system,
		ended:    make(chan struct{}),
		byKey:    map[string]*watch{},
		byID:     map[Watch]*watch{},
		held:     map[string]int{},
	}
	start("file-watch", w.run)
	return w, nil
}

// Watch answers the watch of paths after the system holds every path. The same paths and recursion give the same watch, and each
// answer counts one reference of it.
func (w *Watcher) Watch(paths []string, recursive bool) (Watch, error) {
	if len(paths) == 0 {
		return 0, errors.New("file watch: no paths")
	}
	roots := slices.Clone(paths)
	for _, path := range roots {
		if !filepath.IsAbs(path) {
			return 0, fmt.Errorf("file watch: %s is not an absolute path", path)
		}
		if filepath.Clean(path) != path {
			return 0, fmt.Errorf("file watch: %s is not a clean path", path)
		}
	}
	slices.Sort(roots)
	roots = slices.Compact(roots)
	key := fmt.Sprintf("%t\x00%s", recursive, strings.Join(roots, "\x00"))
	w.mu.Lock()
	defer w.mu.Unlock()
	if w.closing {
		return 0, errors.New("file watch: the watcher is closed")
	}
	if existing, ok := w.byKey[key]; ok {
		existing.refs++
		return existing.id, nil
	}
	w.next++
	added := &watch{id: w.next, key: key, roots: roots, recursive: recursive, refs: 1, holds: map[string]bool{}, present: map[string]bool{}}
	if err := w.reconcile(added); err != nil {
		w.releaseAll(added)
		return 0, err
	}
	w.byKey[key] = added
	w.byID[added.id] = added
	return added.id, nil
}

// Unwatch releases one reference of a watch; the last releases the system watches that only it held. No call of changed names
// the watch after the last Unwatch returned.
func (w *Watcher) Unwatch(id Watch) error {
	w.mu.Lock()
	existing, ok := w.byID[id]
	if !ok {
		w.mu.Unlock()
		return fmt.Errorf("file watch: no watch %d", id)
	}
	existing.refs--
	if existing.refs > 0 {
		w.mu.Unlock()
		return nil
	}
	delete(w.byID, id)
	delete(w.byKey, existing.key)
	err := w.releaseAll(existing)
	w.mu.Unlock()
	// A call of changed that began before the watch ended ends before Unwatch returns.
	w.delivery.Lock()
	w.delivery.Unlock()
	return err
}

// Held answers the paths whose system watch the watcher holds, each once and in order, however many watches share it: a folder
// of a watch, each folder below a recursive watch, the folder of a watched file and the nearest existing folder of a missing path.
func (w *Watcher) Held() []string {
	w.mu.Lock()
	defer w.mu.Unlock()
	return slices.Sorted(maps.Keys(w.held))
}

// Close releases every system watch and returns after the last call of changed.
func (w *Watcher) Close() error {
	w.mu.Lock()
	w.closing = true
	w.byID = map[Watch]*watch{}
	w.byKey = map[string]*watch{}
	w.mu.Unlock()
	err := w.system.Close()
	<-w.ended
	return err
}

func (w *Watcher) run() {
	defer close(w.ended)
	for {
		select {
		case event, open := <-w.system.Events:
			if !open {
				return
			}
			w.notify(w.handle(event))
		case err, open := <-w.system.Errors:
			if !open {
				return
			}
			if errors.Is(err, fsnotify.ErrEventOverflow) {
				// The system dropped events, so every watch may have missed a change: each is reconciled and changed.
				w.notify(w.overflow())
				continue
			}
			w.failed(fmt.Errorf("file watch: %w", err))
		}
	}
}

func (w *Watcher) notify(ids []Watch) {
	w.delivery.Lock()
	defer w.delivery.Unlock()
	for _, id := range ids {
		w.mu.Lock()
		_, live := w.byID[id]
		w.mu.Unlock()
		if live {
			w.changed(id)
		}
	}
}

func (w *Watcher) overflow() []Watch {
	w.mu.Lock()
	defer w.mu.Unlock()
	var ids []Watch
	for id, each := range w.byID {
		if err := w.reconcile(each); err != nil {
			w.failed(err)
		}
		ids = append(ids, id)
	}
	return ids
}

// handle applies an event of the system to the holds of the watches and returns the watches that it changed.
func (w *Watcher) handle(event fsnotify.Event) []Watch {
	w.mu.Lock()
	defer w.mu.Unlock()
	name := event.Name
	removed := event.Has(fsnotify.Remove) || event.Has(fsnotify.Rename)
	created := event.Has(fsnotify.Create)
	if removed {
		// The system watch of a removed or renamed folder ends with it, and the folders below it went with it.
		for path := range w.held {
			if path == name || within(path, name) {
				for _, each := range w.byID {
					if err := w.release(each, path); err != nil {
						w.failed(err)
					}
				}
			}
		}
	}
	var ids []Watch
	for id, each := range w.byID {
		related := false
		// chain: the event names a root or a folder above a root, so the root may have appeared or gone.
		chain := false
		below := false
		for _, root := range each.roots {
			if name == root || within(root, name) {
				chain = true
			}
			if each.recursive && within(name, root) {
				below = true
			}
			if name == root || below || filepath.Dir(name) == root {
				related = true
			}
		}
		switch {
		case chain && (created || removed):
			before := maps.Clone(each.present)
			if err := w.reconcile(each); err != nil {
				w.failed(err)
			}
			if !maps.Equal(before, each.present) {
				related = true
			}
		case below && created:
			// A folder created or moved into a recursive watch is held with the folders below it.
			if err := w.holdTree(each, name); err != nil {
				w.failed(err)
			}
		}
		if related {
			ids = append(ids, id)
		}
	}
	return ids
}

// holdTree holds the system watch of each folder at and below path. Each folder is held before it is read, so a folder created in
// it after the read gives an event, and one created before the read is read.
func (w *Watcher) holdTree(each *watch, path string) error {
	err := w.walkFolders(path, func(folder string) error {
		if each.holds[folder] {
			return nil
		}
		if err := w.hold(each, folder); err != nil {
			if errors.Is(err, fs.ErrNotExist) {
				return fs.SkipDir
			}
			return err
		}
		return nil
	})
	if err != nil {
		return fmt.Errorf("file watch: read %s: %w", path, err)
	}
	return nil
}

// reconcile holds the system watches that the roots of a watch need now and releases the others. It reads the folders again after
// each new hold, so a folder created between a read and its hold is held and read too.
func (w *Watcher) reconcile(each *watch) error {
	for {
		want, present, err := w.wanted(each)
		if err != nil {
			return err
		}
		each.present = present
		changed := false
		for path := range want {
			if each.holds[path] {
				continue
			}
			if err := w.hold(each, path); err != nil {
				if errors.Is(err, fs.ErrNotExist) {
					// The folder went away between the read and the hold; the next read finds its nearest existing folder.
					changed = true
					continue
				}
				return err
			}
			changed = true
		}
		for path := range each.holds {
			if !want[path] {
				if err := w.release(each, path); err != nil {
					return err
				}
			}
		}
		if !changed {
			return nil
		}
	}
}

// wanted reads the folders whose system watch the roots of a watch need: a folder root and, for a recursive watch, every folder
// below it; the folder of a file root; the nearest existing folder of a missing root.
func (w *Watcher) wanted(each *watch) (map[string]bool, map[string]bool, error) {
	want := map[string]bool{}
	present := map[string]bool{}
	for _, root := range each.roots {
		info, err := os.Stat(root)
		switch {
		case err == nil && info.IsDir():
			present[root] = true
			want[root] = true
			if each.recursive {
				err := w.walkFolders(root, func(folder string) error {
					want[folder] = true
					return nil
				})
				if err != nil {
					return nil, nil, fmt.Errorf("file watch: read %s: %w", root, err)
				}
			}
		case err == nil:
			present[root] = true
			want[filepath.Dir(root)] = true
		case errors.Is(err, fs.ErrNotExist) || errors.Is(err, syscall.ENOTDIR):
			want[nearestFolder(root)] = true
		default:
			return nil, nil, fmt.Errorf("file watch: read %s: %w", root, err)
		}
	}
	return want, present, nil
}

// walkFolders calls visit with path, when path is a folder and no symbolic link, and with each folder below it, each before its
// entries are read, so a folder that visit holds and that gets an entry after the read reports it. visit returns fs.SkipDir to pass
// over the folders below a folder. The platform reads each folder, so the read keeps no process from removing the folder; a folder
// removed before its read has no folders to read, and its removal is read again at its event.
func (w *Watcher) walkFolders(path string, visit func(folder string) error) error {
	info, err := os.Lstat(path)
	if err != nil {
		if errors.Is(err, fs.ErrNotExist) {
			return nil
		}
		return err
	}
	if !info.IsDir() {
		return nil
	}
	return w.walkFolder(path, visit)
}

func (w *Watcher) walkFolder(folder string, visit func(folder string) error) error {
	if err := visit(folder); err != nil {
		if errors.Is(err, fs.SkipDir) {
			return nil
		}
		return err
	}
	names, err := w.platform.Folders(folder)
	if err != nil {
		if errors.Is(err, fs.ErrNotExist) {
			return nil
		}
		return err
	}
	for _, name := range names {
		if err := w.walkFolder(filepath.Join(folder, name), visit); err != nil {
			return err
		}
	}
	return nil
}

// nearestFolder is the nearest ancestor of path that is an existing folder.
func nearestFolder(path string) string {
	for {
		parent := filepath.Dir(path)
		if parent == path {
			return parent
		}
		path = parent
		if info, err := os.Stat(path); err == nil && info.IsDir() {
			return path
		}
	}
}

func (w *Watcher) hold(each *watch, path string) error {
	if w.held[path] == 0 {
		if err := w.system.Add(path); err != nil {
			return fmt.Errorf("file watch: watch %s: %w", path, err)
		}
	}
	w.held[path]++
	each.holds[path] = true
	return nil
}

func (w *Watcher) release(each *watch, path string) error {
	if !each.holds[path] {
		return nil
	}
	delete(each.holds, path)
	w.held[path]--
	if w.held[path] > 0 {
		return nil
	}
	delete(w.held, path)
	// The system ends the watch of a removed folder by itself; the removal of a watch that the system ended is no error, both when
	// fsnotify already read that end and when the system answers the removal before fsnotify reads it.
	if err := w.system.Remove(path); err != nil && !errors.Is(err, fsnotify.ErrNonExistentWatch) && !w.platform.EndedWatch(err) {
		return fmt.Errorf("file watch: unwatch %s: %w", path, err)
	}
	return nil
}

func (w *Watcher) releaseAll(each *watch) error {
	var errs []error
	for path := range each.holds {
		if err := w.release(each, path); err != nil {
			errs = append(errs, err)
		}
	}
	return errors.Join(errs...)
}

// within reports whether path is below folder.
func within(path, folder string) bool {
	return strings.HasPrefix(path, folder) && len(path) > len(folder) && (folder == "/" || path[len(folder)] == filepath.Separator)
}

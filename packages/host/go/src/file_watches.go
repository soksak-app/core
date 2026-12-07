package host

// The file watches of the views of a window (docs/spec/native-surfaces.md#file-watches): each view document watches through a
// watcher of the file watch library of its own, created at its first watch and closed at the end of the document, the close of its
// surface or the end of the window.

import (
	"context"
	"encoding/json"
	"fmt"
	"sync"

	"github.com/soksak-app/core/packages/host/go/src/routine"
	watch "github.com/soksak-app/core/packages/watch/go/src"
)

// fileWatchView names one view document: its surface and its view source generation.
type fileWatchView struct {
	surface    string
	generation uint64
}

// fileWatchChange names one watch of one view document whose change waits for its post.
type fileWatchChange struct {
	view  fileWatchView
	watch watch.Watch
}

// fileWatches holds the watcher of each view document of a window that watches files. post delivers the event of a change to the
// view document; it must not wait for the main thread, because a close on the main thread waits for the call that runs it. failed
// receives each error of a watcher that no call returns. Its zero value is not ready: newFileWatches makes it.
type fileWatches struct {
	post   func(view fileWatchView, id watch.Watch, delivered func())
	failed func(view fileWatchView, err error)

	mu       sync.Mutex
	watchers map[fileWatchView]*watch.Watcher
	// ended is the last ended generation of each surface: a watch of a generation at or below it is refused, so a watch call that
	// raced with the end of its document creates no watcher that nothing closes.
	ended map[string]uint64
	// pending holds the changes whose post has not run, so the changes that arrive meanwhile give no second post: the post that
	// waits runs after them, and a read at it sees them.
	pending map[fileWatchChange]bool
	closed  bool
}

func newFileWatches(post func(view fileWatchView, id watch.Watch, delivered func()), failed func(view fileWatchView, err error)) *fileWatches {
	return &fileWatches{
		post: post, failed: failed,
		watchers: map[fileWatchView]*watch.Watcher{}, ended: map[string]uint64{}, pending: map[fileWatchChange]bool{},
	}
}

// watch answers the watch of paths for the view document after the system holds every path. The same paths and recursion in one
// document answer the same watch, as the library does. The library refuses a list without a path and a path that is not absolute
// and clean, and a refusal of the system, with the texts of docs/spec/file-watch.md.
func (f *fileWatches) watch(view fileWatchView, paths []string, recursive bool) (watch.Watch, error) {
	watcher, err := f.watcherOf(view)
	if err != nil {
		return 0, err
	}
	return watcher.Watch(paths, recursive)
}

// watcherOf returns the watcher of the view document and creates it at the first watch.
func (f *fileWatches) watcherOf(view fileWatchView) (*watch.Watcher, error) {
	f.mu.Lock()
	defer f.mu.Unlock()
	if f.closed || view.generation <= f.ended[view.surface] {
		return nil, noFileWatchView(view)
	}
	if watcher := f.watchers[view]; watcher != nil {
		return watcher, nil
	}
	watcher, err := watch.New(routine.Go, func(id watch.Watch) { f.changed(view, id) }, func(err error) { f.failed(view, err) })
	if err != nil {
		return nil, err
	}
	f.watchers[view] = watcher
	return watcher, nil
}

// changed posts the event of a change of id, unless a post of it waits already.
func (f *fileWatches) changed(view fileWatchView, id watch.Watch) {
	key := fileWatchChange{view: view, watch: id}
	f.mu.Lock()
	if f.pending[key] {
		f.mu.Unlock()
		return
	}
	f.pending[key] = true
	f.mu.Unlock()
	// The post clears the pending change before it reads the view, so a change after that point gives a post of its own.
	f.post(view, id, func() {
		f.mu.Lock()
		delete(f.pending, key)
		f.mu.Unlock()
	})
}

// unwatch releases one reference of a watch of the view document. A watch that the document does not hold is refused with the
// text of the library, also for a document that watches nothing.
func (f *fileWatches) unwatch(view fileWatchView, id watch.Watch) error {
	f.mu.Lock()
	watcher := f.watchers[view]
	f.mu.Unlock()
	if watcher == nil {
		return fmt.Errorf("file watch: no watch %d", id)
	}
	return watcher.Unwatch(id)
}

// endView closes the watcher of one view document, at the end of the document.
func (f *fileWatches) endView(view fileWatchView) {
	f.closeWhere(func(each fileWatchView) bool { return each == view }, view.surface, view.generation)
}

// endSurface closes the watchers of every document of a surface, at the close of the surface.
func (f *fileWatches) endSurface(surface string) {
	f.closeWhere(func(each fileWatchView) bool { return each.surface == surface }, surface, 0)
}

// endAll closes every watcher of the window and refuses each later watch, at the end of the window.
func (f *fileWatches) endAll() {
	if f == nil {
		return
	}
	f.mu.Lock()
	f.closed = true
	f.mu.Unlock()
	f.closeWhere(func(fileWatchView) bool { return true }, "", 0)
}

// closeWhere closes the watchers of the documents that match, and records the generation through which the documents of surface
// ended: generation itself, or the newest generation closed when it is 0.
// A Surfaces that no constructor made, as a test makes it, has no file watches and closes nothing.
func (f *fileWatches) closeWhere(match func(fileWatchView) bool, surface string, generation uint64) {
	if f == nil {
		return
	}
	f.mu.Lock()
	var closing []*watch.Watcher
	for view, watcher := range f.watchers {
		if !match(view) {
			continue
		}
		closing = append(closing, watcher)
		delete(f.watchers, view)
		if surface != "" && generation == 0 && view.generation > f.ended[view.surface] {
			f.ended[view.surface] = view.generation
		}
	}
	if surface != "" && generation > f.ended[surface] {
		f.ended[surface] = generation
	}
	for key := range f.pending {
		if match(key.view) {
			delete(f.pending, key)
		}
	}
	f.mu.Unlock()
	// Close returns after the last call of changed, which posts without waiting for the main thread, so a close on the main thread
	// does not wait for it.
	for _, watcher := range closing {
		if err := watcher.Close(); err != nil {
			LogError("file watch", err)
		}
	}
}

// noFileWatchView is the refusal of a watch for a view document that is not current or has ended.
func noFileWatchView(view fileWatchView) error {
	return fmt.Errorf("file watch: surface %s has no view of generation %d", view.surface, view.generation)
}

// FilesWatchRequest is the argument of filesWatch: the view surface, the view source generation of the call, the paths and the
// recursion.
type FilesWatchRequest struct {
	Surface    string   `json:"surface"`
	Generation uint64   `json:"generation"`
	Paths      []string `json:"paths"`
	Recursive  bool     `json:"recursive"`
}

// FilesUnwatchRequest is the argument of filesUnwatch: the view surface, the view source generation of the call and the watch.
type FilesUnwatchRequest struct {
	Surface    string      `json:"surface"`
	Generation uint64      `json:"generation"`
	Watch      watch.Watch `json:"watch"`
}

// FilesWatchReply is the answer of filesWatch.
type FilesWatchReply struct {
	Watch watch.Watch `json:"watch"`
}

// FilesWatch watches paths for the view document of the call and answers {watch} after the system holds every path
// (docs/spec/native-surfaces.md#file-watches).
func (h *Host) FilesWatch(ctx context.Context, reqJSON json.RawMessage) (FilesWatchReply, error) {
	req, err := argument[FilesWatchRequest]("request", reqJSON)
	if err != nil {
		return FilesWatchReply{}, err
	}
	s, err := h.surface(ctx)
	if err != nil {
		return FilesWatchReply{}, err
	}
	view := fileWatchView{surface: req.Surface, generation: req.Generation}
	current, err := mainThreadResult(func() (bool, error) { return s.currentViewGeneration(req.Surface, req.Generation), nil })
	if err != nil {
		return FilesWatchReply{}, err
	}
	if !current {
		return FilesWatchReply{}, noFileWatchView(view)
	}
	id, err := s.files.watch(view, req.Paths, req.Recursive)
	if err != nil {
		return FilesWatchReply{}, err
	}
	return FilesWatchReply{Watch: id}, nil
}

// FilesUnwatch releases one reference of a watch of the view document of the call.
func (h *Host) FilesUnwatch(ctx context.Context, reqJSON json.RawMessage) error {
	req, err := argument[FilesUnwatchRequest]("request", reqJSON)
	if err != nil {
		return err
	}
	s, err := h.surface(ctx)
	if err != nil {
		return err
	}
	return s.files.unwatch(fileWatchView{surface: req.Surface, generation: req.Generation}, req.Watch)
}

// fileChangeMessage is the event of a change of a watch, which names the watch and nothing else; the post adds sok.
func fileChangeMessage(id watch.Watch) map[string]any {
	return map[string]any{"event": "files.changed", "data": map[string]any{"watch": id}}
}

// postFileChange posts files.changed {watch} to the view document of a watch, as one task of the main thread that the watcher does
// not wait for. A document that is no longer current receives nothing; its watcher closes with it.
func (s *Surfaces) postFileChange(view fileWatchView, id watch.Watch, delivered func()) {
	mainThreadPost(func() {
		delivered()
		generation := view.generation
		post, ready, _, err := s.planViewPost(view.surface, &generation, fileChangeMessage(id))
		if err != nil {
			LogError("file watch", err)
			return
		}
		if !ready {
			return
		}
		if !system.PostDocument(post.handle, post.text) {
			LogError("file watch", fmt.Errorf("%s: the view document refused the message", view.surface))
		}
	})
}

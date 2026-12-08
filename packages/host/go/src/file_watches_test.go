package host

import (
	"encoding/json"
	"os"
	"path/filepath"
	"testing"
	"time"

	watch "github.com/soksak-app/core/packages/watch/go/src"
)

// fileWatchBound is the wait for the event of a change, and fileWatchQuiet the wait in which no event may arrive.
const (
	fileWatchBound = 10 * time.Second
	fileWatchQuiet = 500 * time.Millisecond
)

// newTestFileWatches returns the file watches of a window whose posts arrive on the returned channel, closed at the end of the test.
func newTestFileWatches(t *testing.T) (*fileWatches, chan fileWatchChange) {
	t.Helper()
	posts := make(chan fileWatchChange, 256)
	files := newFileWatches(func(view fileWatchView, id watch.Watch, delivered func()) {
		delivered()
		posts <- fileWatchChange{view: view, watch: id}
	}, func(fileWatchView, error) {})
	t.Cleanup(files.endAll)
	return files, posts
}

// fileWatchFolder returns a new folder of the test by its real path, which a watch names.
func fileWatchFolder(t *testing.T) string {
	t.Helper()
	folder, err := filepath.EvalSymlinks(t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	return folder
}

func writeWatchedFile(t *testing.T, path, text string) {
	t.Helper()
	if err := os.WriteFile(path, []byte(text), 0o600); err != nil {
		t.Fatal(err)
	}
}

// expectFilePost waits for the post of want, taking the posts of other changes before it.
func expectFilePost(t *testing.T, posts chan fileWatchChange, want fileWatchChange) {
	t.Helper()
	// timer bound file watch post: a change that gives no event fails the test instead of waiting for the limit of the runner.
	deadline := time.After(fileWatchBound)
	for {
		select {
		case got := <-posts:
			if got == want {
				return
			}
		case <-deadline:
			t.Fatalf("no post of %+v", want)
		}
	}
}

// expectNoFilePost fails when a post names view within the quiet time.
func expectNoFilePost(t *testing.T, posts chan fileWatchChange, view fileWatchView) {
	t.Helper()
	// timer bound file watch quiet: the absence of a post is judged within a bound, as the quiet expectation of the cases does.
	deadline := time.After(fileWatchQuiet)
	for {
		select {
		case got := <-posts:
			if got.view == view {
				t.Fatalf("a post named %+v after its end: %+v", view, got)
			}
		case <-deadline:
			return
		}
	}
}

// drainFilePosts takes the posts that wait, so a later expectation is judged by its own change.
func drainFilePosts(posts chan fileWatchChange) {
	for {
		select {
		case <-posts:
		default:
			return
		}
	}
}

// contract: files.watch.answers-after-the-system-holds-the-paths
func TestAFileWatchAnswersAfterTheSystemHoldsThePathsAndPostsEachChange(t *testing.T) {
	files, posts := newTestFileWatches(t)
	folder := fileWatchFolder(t)
	file := filepath.Join(folder, "notes.md")
	writeWatchedFile(t, file, "a")
	view := fileWatchView{surface: "s1", generation: 1}
	id, err := files.watch(view, []string{file}, false)
	if err != nil {
		t.Fatal(err)
	}
	if id == 0 {
		t.Fatal("the watch is not a positive integer")
	}
	writeWatchedFile(t, file, "b")
	expectFilePost(t, posts, fileWatchChange{view: view, watch: id})
}

// contract: files.watch.event-names-only-the-watch
func TestTheFileChangeEventNamesOnlyTheWatch(t *testing.T) {
	text, err := json.Marshal(fileChangeMessage(7))
	if err != nil {
		t.Fatal(err)
	}
	if string(text) != `{"data":{"watch":7},"event":"files.changed"}` {
		t.Fatalf("message %s", text)
	}
}

// contract: files.watch.same-paths-answer-the-same-watch
func TestTheSamePathsOfAViewDocumentAnswerTheSameWatch(t *testing.T) {
	files, posts := newTestFileWatches(t)
	folder := fileWatchFolder(t)
	view := fileWatchView{surface: "s1", generation: 1}
	first, err := files.watch(view, []string{folder}, true)
	if err != nil {
		t.Fatal(err)
	}
	second, err := files.watch(view, []string{folder}, true)
	if err != nil {
		t.Fatal(err)
	}
	if first != second {
		t.Fatalf("watches %d and %d, want one", first, second)
	}
	if err := files.unwatch(view, first); err != nil {
		t.Fatal(err)
	}
	writeWatchedFile(t, filepath.Join(folder, "a.txt"), "a")
	expectFilePost(t, posts, fileWatchChange{view: view, watch: first})
	if err := files.unwatch(view, first); err != nil {
		t.Fatal(err)
	}
	err = files.unwatch(view, first)
	if err == nil || err.Error() != "file watch: no watch "+jsonNumber(first) {
		t.Fatalf("third unwatch: %v", err)
	}
	other := fileWatchView{surface: "s2", generation: 1}
	if err := files.unwatch(other, first); err == nil || err.Error() != "file watch: no watch "+jsonNumber(first) {
		t.Fatalf("unwatch of a document that watches nothing: %v", err)
	}
}

func jsonNumber(id watch.Watch) string {
	text, _ := json.Marshal(id)
	return string(text)
}

// contract: files.watch.refuses-paths-the-library-refuses
func TestAFileWatchRefusesThePathsThatTheLibraryRefuses(t *testing.T) {
	files, _ := newTestFileWatches(t)
	view := fileWatchView{surface: "s1", generation: 1}
	// The paths that are not clean are absolute paths of the system, under a folder of the test, with a .. segment or a final
	// separator of the system.
	notes := filepath.Join(t.TempDir(), "notes")
	separator := string(filepath.Separator)
	dotted := notes + separator + ".." + separator + "a.md"
	for _, each := range []struct {
		paths []string
		want  string
	}{
		{nil, "file watch: no paths"},
		{[]string{"notes/a.md"}, "file watch: notes/a.md is not an absolute path"},
		{[]string{dotted}, "file watch: " + dotted + " is not a clean path"},
		{[]string{notes + separator}, "file watch: " + notes + separator + " is not a clean path"},
	} {
		if _, err := files.watch(view, each.paths, false); err == nil || err.Error() != each.want {
			t.Fatalf("watch of %q: %v, want %s", each.paths, err, each.want)
		}
	}
}

// contract: files.watch.missing-path-is-taken-over
func TestAFileWatchOfAMissingPathPostsItsAppearance(t *testing.T) {
	files, posts := newTestFileWatches(t)
	folder := fileWatchFolder(t)
	missing := filepath.Join(folder, "later", "notes.md")
	view := fileWatchView{surface: "s1", generation: 1}
	id, err := files.watch(view, []string{missing}, false)
	if err != nil {
		t.Fatal(err)
	}
	if err := os.Mkdir(filepath.Join(folder, "later"), 0o700); err != nil {
		t.Fatal(err)
	}
	writeWatchedFile(t, missing, "a")
	expectFilePost(t, posts, fileWatchChange{view: view, watch: id})
}

// contract: files.watch.view-end-closes-the-watcher
func TestTheEndOfAViewDocumentClosesItsWatcher(t *testing.T) {
	files, posts := newTestFileWatches(t)
	folder := fileWatchFolder(t)
	ended := fileWatchView{surface: "s1", generation: 1}
	next := fileWatchView{surface: "s1", generation: 2}
	if _, err := files.watch(ended, []string{folder}, false); err != nil {
		t.Fatal(err)
	}
	files.endView(ended)
	writeWatchedFile(t, filepath.Join(folder, "a.txt"), "a")
	expectNoFilePost(t, posts, ended)
	_, err := files.watch(ended, []string{folder}, false)
	if err == nil || err.Error() != "file watch: surface s1 has no view of generation 1" {
		t.Fatalf("watch of an ended document: %v", err)
	}
	id, err := files.watch(next, []string{folder}, false)
	if err != nil {
		t.Fatal(err)
	}
	drainFilePosts(posts)
	writeWatchedFile(t, filepath.Join(folder, "b.txt"), "b")
	expectFilePost(t, posts, fileWatchChange{view: next, watch: id})
}

// contract: files.watch.surface-close-closes-the-watchers
func TestTheCloseOfASurfaceClosesTheWatchersOfItsDocuments(t *testing.T) {
	files, posts := newTestFileWatches(t)
	folder := fileWatchFolder(t)
	closed := fileWatchView{surface: "s1", generation: 3}
	open := fileWatchView{surface: "s2", generation: 1}
	if _, err := files.watch(closed, []string{folder}, false); err != nil {
		t.Fatal(err)
	}
	id, err := files.watch(open, []string{folder}, false)
	if err != nil {
		t.Fatal(err)
	}
	files.endSurface("s1")
	writeWatchedFile(t, filepath.Join(folder, "a.txt"), "a")
	expectFilePost(t, posts, fileWatchChange{view: open, watch: id})
	expectNoFilePost(t, posts, closed)
	if _, err := files.watch(closed, []string{folder}, false); err == nil || err.Error() != "file watch: surface s1 has no view of generation 3" {
		t.Fatalf("watch of a closed surface: %v", err)
	}
}

// contract: files.watch.window-close-closes-the-watchers
func TestTheEndOfAWindowClosesEveryWatcher(t *testing.T) {
	files, posts := newTestFileWatches(t)
	folder := fileWatchFolder(t)
	view := fileWatchView{surface: "s1", generation: 1}
	if _, err := files.watch(view, []string{folder}, false); err != nil {
		t.Fatal(err)
	}
	files.endAll()
	writeWatchedFile(t, filepath.Join(folder, "a.txt"), "a")
	expectNoFilePost(t, posts, view)
	later := fileWatchView{surface: "s9", generation: 1}
	if _, err := files.watch(later, []string{folder}, false); err == nil || err.Error() != "file watch: surface s9 has no view of generation 1" {
		t.Fatalf("watch after the end of the window: %v", err)
	}
}

// contract: files.watch.each-view-document-has-its-own-watches
func TestEachViewDocumentHasItsOwnWatches(t *testing.T) {
	files, posts := newTestFileWatches(t)
	folder := fileWatchFolder(t)
	first := fileWatchView{surface: "s1", generation: 1}
	second := fileWatchView{surface: "s2", generation: 1}
	firstID, err := files.watch(first, []string{folder}, false)
	if err != nil {
		t.Fatal(err)
	}
	secondID, err := files.watch(second, []string{folder}, false)
	if err != nil {
		t.Fatal(err)
	}
	if err := files.unwatch(first, firstID); err != nil {
		t.Fatal(err)
	}
	writeWatchedFile(t, filepath.Join(folder, "a.txt"), "a")
	expectFilePost(t, posts, fileWatchChange{view: second, watch: secondID})
	expectNoFilePost(t, posts, first)
}

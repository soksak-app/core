// Package cases runs the contract cases of the file watch library (docs/spec/file-watch.md#cases,
// docs/spec/cases/file-watch/cases.json) against a backend: the Go package of this module, or a candidate backend that the same
// runner judges (packages/watch/candidates). The runner performs each operation of a case on the files itself and judges the
// events that the backend delivers. The runner of the Rust crate (packages/watch/rust/cases/runner.rs) has the same rules.
package cases

import (
	"bytes"
	"crypto/sha256"
	"encoding/json"
	"errors"
	"fmt"
	"io/fs"
	"os"
	"path/filepath"
	"runtime"
	"slices"
	"strconv"
	"strings"
	"sync"
	"testing"
	"time"

	"github.com/soksak-app/core/packages/watch/go/cases/platform"
	_ "github.com/soksak-app/core/packages/watch/go/cases/platform/darwin"
	_ "github.com/soksak-app/core/packages/watch/go/cases/platform/linux"
	_ "github.com/soksak-app/core/packages/watch/go/cases/platform/windows"
)

// Backend is the contract of the library that a case judges. Watch answers after the system holds every path; the same paths and
// recursion give the same watch. Held answers the paths whose system watch the backend holds, each once. changed, which the
// constructor receives, names the watch whose paths changed.
type Backend interface {
	Watch(paths []string, recursive bool) (string, error)
	Unwatch(watch string) error
	Held() ([]string, error)
	Close() error
}

// NewBackend makes a backend that calls changed with the watch of each event.
type NewBackend func(changed func(watch string)) (Backend, error)

type caseFile struct {
	EventBoundMs int        `json:"eventBoundMs"`
	SettleMs     int        `json:"settleMs"`
	Cases        []caseSpec `json:"cases"`
}

type caseSpec struct {
	ID              string `json:"id"`
	DescriptorLimit uint64 `json:"descriptorLimit"`
	Steps           []step `json:"steps"`
}

type step struct {
	Op        string   `json:"op"`
	Expect    string   `json:"expect"`
	Repeat    int      `json:"repeat"`
	Steps     []step   `json:"steps"`
	Path      string   `json:"path"`
	Text      string   `json:"text"`
	Handle    string   `json:"handle"`
	From      string   `json:"from"`
	To        string   `json:"to"`
	Count     int      `json:"count"`
	Watch     string   `json:"watch"`
	Watches   []string `json:"watches"`
	Paths     []string `json:"paths"`
	Recursive bool     `json:"recursive"`
	Relative  bool     `json:"relative"`
	Refused   string   `json:"refused"`
}

// caseFilePath returns docs/spec/cases/file-watch/cases.json of the repository that holds this file, or the file that
// SOKSAK_WATCH_CASES names for a candidate that runs outside the repository.
func caseFilePath(t *testing.T) string {
	if path := os.Getenv("SOKSAK_WATCH_CASES"); path != "" {
		return path
	}
	// silent: the runner finds the cases from the path of its own source file; the program counter and the line are not used.
	_, file, _, ok := runtime.Caller(0)
	if !ok {
		t.Fatal("the source file of the case runner is unknown")
	}
	return filepath.Join(filepath.Dir(file), "..", "..", "..", "..", "docs", "spec", "cases", "file-watch", "cases.json")
}

func readCases(t *testing.T) caseFile {
	path := caseFilePath(t)
	data, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	var file caseFile
	decoder := json.NewDecoder(bytes.NewReader(data))
	decoder.DisallowUnknownFields()
	if err := decoder.Decode(&struct {
		Description string `json:"description"`
		*caseFile
	}{caseFile: &file}); err != nil {
		t.Fatalf("%s: %v", path, err)
	}
	if file.EventBoundMs <= 0 || file.SettleMs <= 0 || len(file.Cases) == 0 {
		t.Fatalf("%s: eventBoundMs, settleMs and cases are required", path)
	}
	return file
}

// RunCases runs every case of the case file against a new backend of each case and reports each case as a subtest of its id.
func RunCases(t *testing.T, newBackend NewBackend) {
	file := readCases(t)
	for _, spec := range file.Cases {
		t.Run(spec.ID, func(t *testing.T) {
			// The folder of the case comes before the limit, so that the cleanups of the test, which run in the reverse order, restore
			// the limit before they remove the folder.
			root := realFolder(t)
			if spec.DescriptorLimit > 0 {
				limitDescriptors(t, spec.DescriptorLimit)
			}
			run := &caseRun{t: t, file: file, handles: map[string]*os.File{}, answers: map[string]string{}, signal: make(chan struct{}, 1)}
			run.root = root
			// The runtime opens its own descriptors at the first file that it polls; a file opened and closed here makes them
			// before the count of the descriptors of the case.
			run.warm()
			backend, err := newBackend(run.deliver)
			if err != nil {
				t.Fatalf("make the backend: %v", err)
			}
			run.backend = backend
			run.baseline = descriptorCount(t)
			defer func() {
				for name, handle := range run.handles {
					if err := handle.Close(); err != nil {
						t.Errorf("close the open file %s: %v", name, err)
					}
				}
				if err := backend.Close(); err != nil {
					t.Errorf("close the backend: %v", err)
				}
			}()
			start := time.Now()
			run.steps(spec.Steps, -1)
			t.Logf("file-watch case %s: %d events, longest wait %d ms, %d ms in all", spec.ID, run.eventCount(), run.longest.Milliseconds(), time.Since(start).Milliseconds())
		})
	}
}

// realFolder returns a new folder of the test by its real path, which no symbolic link of the system (/var, /tmp) precedes, so a
// path that a backend reports is the path that the case names.
func realFolder(t *testing.T) string {
	folder, err := filepath.EvalSymlinks(t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	return folder
}

type event struct {
	watch  string
	digest [32]byte
}

type caseRun struct {
	t        *testing.T
	file     caseFile
	root     string
	backend  Backend
	baseline int
	handles  map[string]*os.File
	answers  map[string]string
	longest  time.Duration

	mu     sync.Mutex
	events []event
	signal chan struct{}
	// mark is the number of events that had arrived when the operations since the last expectation began.
	mark    int
	pending bool
	// done names the operations since the last expectation, for the report of a failure.
	done []string
}

// deliver records an event with a read of the case folder at the moment of the event: a reader that reads once after the event
// must see the change that the event reports.
func (r *caseRun) deliver(watch string) {
	digest := r.treeDigest()
	r.mu.Lock()
	r.events = append(r.events, event{watch: watch, digest: digest})
	r.mu.Unlock()
	select {
	case r.signal <- struct{}{}:
	default:
	}
}

func (r *caseRun) eventCount() int {
	r.mu.Lock()
	defer r.mu.Unlock()
	return len(r.events)
}

func (r *caseRun) warm() {
	file, err := os.Create(filepath.Join(r.root, ".warm"))
	if err != nil {
		r.t.Fatal(err)
	}
	if err := file.Close(); err != nil {
		r.t.Fatal(err)
	}
	if err := os.Remove(filepath.Join(r.root, ".warm")); err != nil {
		r.t.Fatal(err)
	}
}

func (r *caseRun) path(relative string, round int) string {
	return filepath.Join(r.root, filepath.FromSlash(r.text(relative, round)))
}

func (r *caseRun) text(value string, round int) string {
	if round < 0 {
		return value
	}
	return strings.ReplaceAll(value, "{i}", strconv.Itoa(round))
}

func (r *caseRun) steps(steps []step, round int) {
	for _, each := range steps {
		switch {
		case each.Repeat > 0:
			for index := range each.Repeat {
				r.steps(each.Steps, index)
			}
		case each.Op != "":
			r.operation(each, round)
		case each.Expect != "":
			r.expectation(each, round)
		default:
			r.t.Fatalf("a step has no op, expect or repeat: %+v", each)
		}
	}
}

func (r *caseRun) beginOperation() {
	if r.pending {
		return
	}
	r.pending = true
	r.mark = r.eventCount()
	r.done = nil
}

func (r *caseRun) operation(s step, round int) {
	t := r.t
	t.Helper()
	r.beginOperation()
	r.done = append(r.done, describe(s, round))
	var err error
	switch s.Op {
	case "mkdir":
		err = os.MkdirAll(r.path(s.Path, round), 0o755)
	case "write":
		err = os.WriteFile(r.path(s.Path, round), []byte(r.text(s.Text, round)), 0o644)
	case "files":
		folder := r.path(s.Path, round)
		if err = os.MkdirAll(folder, 0o755); err == nil {
			for index := range s.Count {
				if err = os.WriteFile(filepath.Join(folder, "file"+strconv.Itoa(index)), []byte(r.text(s.Text, round)), 0o644); err != nil {
					break
				}
			}
		}
	case "open":
		var handle *os.File
		handle, err = os.OpenFile(r.path(s.Path, round), os.O_WRONLY|os.O_APPEND, 0)
		r.handles[s.Handle] = handle
	case "append":
		handle, ok := r.handles[s.Handle]
		if !ok {
			t.Fatalf("no open handle %s", s.Handle)
		}
		_, err = handle.WriteString(r.text(s.Text, round))
	case "close":
		handle, ok := r.handles[s.Handle]
		if !ok {
			t.Fatalf("no open handle %s", s.Handle)
		}
		delete(r.handles, s.Handle)
		err = handle.Close()
	case "rename":
		err = os.Rename(r.path(s.From, round), r.path(s.To, round))
	case "remove":
		err = os.RemoveAll(r.path(s.Path, round))
	case "watch":
		paths := make([]string, len(s.Paths))
		for index, path := range s.Paths {
			if s.Relative {
				paths[index] = r.text(path, round)
			} else {
				paths[index] = r.path(path, round)
			}
		}
		answer, watchErr := r.backend.Watch(paths, s.Recursive)
		if s.Refused != "" {
			if watchErr == nil || !strings.Contains(watchErr.Error(), s.Refused) {
				t.Fatalf("watch %v: want a refusal that holds %q, got %v", paths, s.Refused, watchErr)
			}
			return
		}
		if watchErr != nil {
			t.Fatalf("watch %v recursive %v: %v", paths, s.Recursive, watchErr)
		}
		r.answers[r.text(s.Watch, round)] = answer
	case "unwatch":
		name := r.text(s.Watch, round)
		answer, ok := r.answers[name]
		if !ok {
			t.Fatalf("no watch %s", name)
		}
		err = r.backend.Unwatch(answer)
	default:
		t.Fatalf("unknown op %s", s.Op)
	}
	if err != nil {
		t.Fatalf("%s: %v", s.Op, err)
	}
}

func (r *caseRun) expectation(s step, round int) {
	t := r.t
	t.Helper()
	mark := r.mark
	r.pending = false
	switch s.Expect {
	case "changed":
		name := r.text(s.Watch, round)
		answer, ok := r.answers[name]
		if !ok {
			t.Fatalf("no watch %s", name)
		}
		want := r.treeDigest()
		began := time.Now()
		bound := time.Duration(r.file.EventBoundMs) * time.Millisecond
		// timer bound backend event: a backend that misses the change gives no event, so the case fails at the bound of the case file.
		deadline := time.NewTimer(bound)
		defer deadline.Stop()
		for {
			if r.found(mark, answer, want) {
				break
			}
			select {
			case <-r.signal:
			case <-deadline.C:
				t.Fatalf("no event of watch %s within %d ms after %s, with a read that sees the change", name, r.file.EventBoundMs, strings.Join(r.done, ", "))
			}
		}
		r.longest = max(r.longest, time.Since(began))
		r.settle()
	case "quiet":
		name := r.text(s.Watch, round)
		answer, ok := r.answers[name]
		if !ok {
			t.Fatalf("no watch %s", name)
		}
		// The bound of the wait for an event: an event that arrives within it is an event of the change.
		// timer bound backend event: no event is the result that the case expects, and its absence gives no event of its own.
		bound := time.NewTimer(time.Duration(r.file.EventBoundMs) * time.Millisecond)
		defer bound.Stop()
		for {
			r.mu.Lock()
			for _, each := range r.events[mark:] {
				if each.watch == answer {
					r.mu.Unlock()
					t.Fatalf("watch %s delivered an event after %s", name, strings.Join(r.done, ", "))
				}
			}
			r.mu.Unlock()
			select {
			case <-r.signal:
			case <-bound.C:
				return
			}
		}
	case "same":
		first, ok := r.answers[r.text(s.Watches[0], round)]
		if !ok {
			t.Fatalf("no watch %s", s.Watches[0])
		}
		for _, name := range s.Watches[1:] {
			if answer := r.answers[r.text(name, round)]; answer != first {
				t.Fatalf("watch %s is %q and watch %s is %q, want one watch", s.Watches[0], first, name, answer)
			}
		}
	case "held":
		held, err := r.backend.Held()
		if err != nil {
			t.Fatalf("read the held paths after %s: %v", strings.Join(r.done, ", "), err)
		}
		got := make([]string, 0, len(held))
		for _, path := range held {
			relative, err := filepath.Rel(r.root, path)
			if err != nil || relative == ".." || strings.HasPrefix(relative, ".."+string(filepath.Separator)) {
				relative = path
			}
			got = append(got, filepath.ToSlash(relative))
		}
		slices.Sort(got)
		want := slices.Clone(s.Paths)
		slices.Sort(want)
		if !slices.Equal(got, want) {
			t.Fatalf("the watcher holds %q after %s, want %q", got, strings.Join(r.done, ", "), want)
		}
	case "released":
		r.settle()
		if count := descriptorCount(t) - len(r.handles); count != r.baseline {
			t.Fatalf("the process holds %d descriptors after the unwatch, want %d as before the first watch", count, r.baseline)
		}
	default:
		t.Fatalf("unknown expectation %s", s.Expect)
	}
}

// describe names an operation with its round, such as `round 3: rename a to b`.
func describe(s step, round int) string {
	var text string
	switch s.Op {
	case "rename":
		text = s.Op + " " + s.From + " to " + s.To
	case "watch", "unwatch":
		text = s.Op + " " + s.Watch
	case "append", "close":
		text = s.Op + " " + s.Handle
	default:
		text = s.Op + " " + s.Path
	}
	if round >= 0 {
		return "round " + strconv.Itoa(round) + ": " + strings.ReplaceAll(text, "{i}", strconv.Itoa(round))
	}
	return text
}

func (r *caseRun) found(mark int, answer string, want [32]byte) bool {
	r.mu.Lock()
	defer r.mu.Unlock()
	for _, each := range r.events[mark:] {
		if each.watch == answer && each.digest == want {
			return true
		}
	}
	return false
}

// settle takes the events that arrive until none arrives for settleMs, bounded by eventBoundMs: a backend coalesces the events of
// one change over a window, and the next change is judged by its own events.
func (r *caseRun) settle() {
	quiet := time.Duration(r.file.SettleMs) * time.Millisecond
	// timer bound backend event: a backend that keeps delivering events would hold the case without end.
	bound := time.NewTimer(time.Duration(r.file.EventBoundMs) * time.Millisecond)
	defer bound.Stop()
	for {
		// timer bound backend event: the end of the events of one change gives no event, so a gap of settleMs ends it.
		gap := time.NewTimer(quiet)
		select {
		case <-r.signal:
			gap.Stop()
		case <-gap.C:
			return
		case <-bound.C:
			gap.Stop()
			return
		}
	}
}

// treeDigest reads the case folder: the path, the kind and the bytes of each entry, in the order of the paths. A read that fails
// fails the case. It reads through an os.Root of the case folder, which opens each entry with FILE_SHARE_DELETE on Windows as
// std::fs of Rust does; os.Open and os.ReadFile open without it, so a removal by a step of the case failed with
// ERROR_SHARING_VIOLATION while the read held the entry, and the read of an entry failed with it while a removal held the entry.
func (r *caseRun) treeDigest() [32]byte {
	hash := sha256.New()
	root, err := os.OpenRoot(r.root)
	if err != nil {
		r.t.Errorf("read the case folder: %v", err)
		return [32]byte{}
	}
	defer root.Close()
	var entries []string
	walked := fs.WalkDir(root.FS(), ".", func(path string, entry fs.DirEntry, err error) error {
		if err != nil {
			// An entry that a change removed during the read is read as absent.
			if errors.Is(err, fs.ErrNotExist) {
				return nil
			}
			return err
		}
		entries = append(entries, filepath.FromSlash(path))
		return nil
	})
	if walked != nil {
		r.t.Errorf("read the case folder: %v", walked)
	}
	slices.Sort(entries)
	for _, name := range entries {
		info, err := root.Lstat(name)
		if err != nil {
			continue
		}
		fmt.Fprintf(hash, "%s\x00%v\x00", filepath.Join(r.root, name), info.IsDir())
		if info.Mode().IsRegular() {
			data, err := root.ReadFile(name)
			if err == nil {
				hash.Write(data)
			}
		}
		hash.Write([]byte{0})
	}
	var digest [32]byte
	copy(digest[:], hash.Sum(nil))
	return digest
}

// limitDescriptors sets the soft limit of open descriptors for the case and restores it after the case.
func limitDescriptors(t *testing.T, limit uint64) {
	descriptors, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	restore, err := descriptors.Limit(limit)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() {
		if err := restore(); err != nil {
			t.Errorf("restore the descriptor limit: %v", err)
		}
	})
}

// descriptorCount counts the open descriptors of the process.
func descriptorCount(t *testing.T) int {
	descriptors, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	count, err := descriptors.Count()
	if err != nil {
		t.Fatal(err)
	}
	return count
}

package adapter

import (
	"bufio"
	"encoding/json"
	"errors"
	"os"
	"strings"
	"testing"

	"github.com/egoist/mygo"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	"github.com/soksak-app/core/packages/host/go/tests/support"
)

// A held window that closes is never released, so what waits for its release asks again at the close and hears that the window
// closed: a settled wait that a closing window holds ends, and the views that it keeps go with the window.
// contract: mygo.presentation.notice-answers
func TestAWaitForTheReleaseOfAWindowEndsWhenTheWindowCloses(t *testing.T) {
	f := &Frontend{held: true}
	asked := 0
	f.WhenReleased(func() { asked++ })
	if asked != 0 {
		t.Fatalf("a held window asked again %d times before its release", asked)
	}
	f.windowClosed()
	if asked != 1 {
		t.Fatalf("the wait for the release of a closed window asked again %d times, want 1", asked)
	}
	f.WhenReleased(func() { asked++ })
	if asked != 2 {
		t.Fatalf("a wait for the release of a closed window did not ask again at once")
	}
}

// The view of the workbench reads the scale of its window in each frame on the main-thread worker, whose wait for the window server
// holds every callback of the main thread: the native facts give the scale once, a change of the scale makes the next read read them
// again, a read that a change overtook holds no scale, and a closed window gives its error while a scale is held.
// contract: mygo.framework.window-operations
func TestTheScaleOfAWindowIsReadFromTheNativeFactsOnceUntilItChanges(t *testing.T) {
	var cache scaleCache
	reads := 0
	scale := 2.0
	open := func() error { return nil }
	var change func()
	facts := func() (float64, error) {
		reads++
		if change != nil {
			change()
			change = nil
		}
		return scale, nil
	}
	for range 3 {
		if got, err := cache.read(open, facts); err != nil || got != 2 {
			t.Fatalf("the scale is %v, error %v, want 2", got, err)
		}
	}
	if reads != 1 {
		t.Fatalf("three reads read the native facts %d times, want 1", reads)
	}
	cache.changed()
	scale = 1
	if got, _ := cache.read(open, facts); got != 1 || reads != 2 {
		t.Fatalf("the read after a change gave %v after %d reads of the facts, want 1 after 2", got, reads)
	}
	cache.changed()
	change = cache.changed
	cache.read(open, facts)
	cache.read(open, facts)
	if reads != 4 {
		t.Fatalf("a read that a change overtook held its scale: %d reads of the facts, want 4", reads)
	}
	closed := errors.New("the window closed")
	if _, err := cache.read(func() error { return closed }, facts); !errors.Is(err, closed) {
		t.Fatalf("a closed window with a held scale gave %v", err)
	}
}

// A presentation that the window holds names that hold in its failure and in one warn record of the class lifecycle, which the
// policy of the window checks keeps: the hold of the adapter, the start of the workbench and the open layout transactions with the
// names of their windows at the request and at the answer, the place that took the last hold, and whether that hold was taken
// during the wait, was there at the request, or is no hold of the adapter (docs/spec/hosts.md#native-views).
// contract: mygo.presentation.notice-answers
func TestAHeldPresentationNamesItsHold(t *testing.T) {
	cases := []struct {
		name    string
		prepare func(f *Frontend)
		answer  func(f *Frontend)
		want    string
	}{
		{
			name:    "taken during the wait",
			prepare: func(f *Frontend) {},
			answer: func(f *Frontend) {
				f.framework.transaction = true
				f.framework.open = map[platform.Window]string{platform.Window(1): "project-x"}
				f.took("layoutStarted(project-x)")
			},
			want: "the frame of window main did not present: held; at the request held false, starting false, no layout transaction; " +
				"at the answer held true, starting false, the layout transactions of project-x; last hold layoutStarted(project-x), taken during the wait",
		},
		{
			name: "held at the request",
			prepare: func(f *Frontend) {
				f.took("StartWorkbench")
				f.starting = true
			},
			answer: func(f *Frontend) {},
			want: "the frame of window main did not present: held; at the request held true, starting true, no layout transaction; " +
				"at the answer held true, starting true, no layout transaction; last hold StartWorkbench, taken before the request",
		},
		{
			name: "no hold of the adapter",
			prepare: func(f *Frontend) {
				f.framework.transaction = true
				f.framework.open = map[platform.Window]string{platform.Window(2): "main", platform.Window(1): "an unnamed window"}
			},
			answer: func(f *Frontend) {},
			want: "the frame of window main did not present: held; at the request held false, starting false, the layout transactions of an unnamed window, main; " +
				"at the answer held false, starting false, the layout transactions of an unnamed window, main; last hold none, no hold of the adapter",
		},
	}
	for _, c := range cases {
		t.Run(c.name, func(t *testing.T) {
			log := support.UseEventLog(t)
			f := &Frontend{name: "main", framework: &Framework{}}
			c.prepare(f)
			notice := func(answer func(mygo.Presentation, error)) error {
				c.answer(f)
				answer(mygo.PresentHeld, nil)
				return nil
			}
			var failures []error
			if err := f.awaitNotice(notice, false, func(err error) { failures = append(failures, err) }); err != nil {
				t.Fatal(err)
			}
			if len(failures) != 1 || failures[0] == nil || failures[0].Error() != c.want {
				t.Fatalf("the presentation failed with %v, want\n%s", failures, c.want)
			}
			if err := log.Flush(); err != nil {
				t.Fatal(err)
			}
			var records []string
			file, err := os.Open(log.Path())
			if err != nil {
				t.Fatal(err)
			}
			defer file.Close()
			lines := bufio.NewScanner(file)
			lines.Buffer(nil, 1<<20)
			for lines.Scan() {
				var event struct {
					Level, Class, Event string
					Fields              struct{ Where, Text string }
				}
				if err := json.Unmarshal(lines.Bytes(), &event); err != nil {
					t.Fatal(err)
				}
				if strings.HasPrefix(event.Event, "host.record.") {
					records = append(records, event.Level+" "+event.Class+" "+event.Event+" "+event.Fields.Where+": "+event.Fields.Text)
				}
			}
			want := "warn lifecycle host.record.warn presentation held main: " + c.want
			if len(records) != 1 || records[0] != want {
				t.Fatalf("the records are %q, want\n%s", records, want)
			}
		})
	}
}

// The top layer of a mygo window is the covers of the native view elements of its last frame: null before a frame gives a cover,
// and then the covers of each frame in the order of the elements and of their covers, none included, blended.
// contract: mygo.top-layer.states-its-covers
func TestTheTopLayerOfMygoIsTheCoversOfItsViews(t *testing.T) {
	f := &Frontend{}
	f.noteTopLayer([]mygo.NativePlacement{{View: 1}}, true)
	if layer := f.TopLayer(); layer != nil {
		t.Fatalf("the top layer before a cover = %+v, want null", layer)
	}
	f.noteTopLayer([]mygo.NativePlacement{
		{View: 1, Covers: []mygo.RectF{{X: 1, Y: 2, W: 3, H: 4}, {X: 5, Y: 6, W: 7, H: 8}}},
		{View: 2, Covers: []mygo.RectF{{X: 9, Y: 10, W: 11, H: 12}}},
	}, true)
	text, _ := json.Marshal(f.TopLayer())
	want := `{"items":[{"id":"cover 0.0","rect":{"x":1,"y":2,"w":3,"h":4},"radius":0},` +
		`{"id":"cover 0.1","rect":{"x":5,"y":6,"w":7,"h":8},"radius":0},` +
		`{"id":"cover 1.0","rect":{"x":9,"y":10,"w":11,"h":12},"radius":0}],"blended":true}`
	if string(text) != want {
		t.Fatalf("the top layer = %s, want %s", text, want)
	}
	f.noteTopLayer(nil, false)
	if text, _ := json.Marshal(f.TopLayer()); string(text) != `{"items":[],"blended":false}` {
		t.Fatalf("the top layer of a frame without a cover, unblended = %s, want it empty and unblended", text)
	}
}

// The surface blends what it paints over a native view unless it is a Linux surface whose frames are drawn in memory, which
// shapes the window of its drawing area so the covers show opaque; frames of the GPU renderer in software blend
// (docs/spec/native-surfaces.md#top-layer).
// contract: mygo.top-layer.states-its-covers
func TestTheTopLayerOfMygoBlendsUnlessLinuxDrawsInMemory(t *testing.T) {
	for _, step := range []struct {
		system   string
		shapes   bool
		inMemory bool
		want     bool
	}{
		{"linux", true, true, false},
		{"linux", true, false, true},
		{"darwin", false, true, true},
		{"windows", false, true, true},
		{"windows", false, false, true},
	} {
		if got := topLayerBlended(step.shapes, step.inMemory); got != step.want {
			t.Fatalf("%s, drawn in memory %t: blended %t, want %t", step.system, step.inMemory, got, step.want)
		}
	}
}

// A window shows while it is shown, not minimized and not covered by other windows, which mygo reports only on macOS, as WebKit
// hides the document of a covered window there (docs/spec/exposure.md#workbench-statuses).
// contract: mygo.framework.window-operations
func TestAWindowThatOtherWindowsCoverDoesNotShow(t *testing.T) {
	f := &Frontend{}
	for _, step := range []struct {
		occluded, shown, minimized, want bool
	}{
		{false, true, false, true},
		{false, false, false, false},
		{false, true, true, false},
		{true, true, false, false},
		{false, true, false, true},
	} {
		f.occlusionChanged(step.occluded)
		if got := f.visibleWith(step.shown, step.minimized); got != step.want {
			t.Fatalf("occluded %t, shown %t, minimized %t: visible %t, want %t", step.occluded, step.shown, step.minimized, got, step.want)
		}
	}
}

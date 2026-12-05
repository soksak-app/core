//go:build linux && diagnostics

package linux

import (
	"testing"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// contract: platform.linux.window-object-wait-answers-the-counts-or-its-own-end
func TestAWindowObjectWaitAnswersThroughTheCallbackOfItsHandleAndItsEnd(t *testing.T) {
	savedWait, savedEnd := countWhen, endCountWait
	t.Cleanup(func() { countWhen, endCountWait = savedWait, savedEnd })
	type call struct {
		expected *windowObjectCounts
		handle   uintptr
	}
	var calls []call
	countWhen = func(expected unsafe.Pointer, handle uintptr) {
		var copied *windowObjectCounts
		if expected != nil {
			counts := *(*windowObjectCounts)(expected)
			copied = &counts
		}
		calls = append(calls, call{copied, handle})
	}
	var ended []uintptr
	endCountWait = func(handle uintptr) { ended = append(ended, handle) }
	type answer struct {
		counts  platform.WindowObjects
		reached bool
	}
	var answers []answer
	done := func(counts platform.WindowObjects, reached bool) { answers = append(answers, answer{counts, reached}) }
	(implementation{}).WindowObjectsWhen(nil, done)
	end := (implementation{}).WindowObjectsWhen(&platform.WindowObjects{WindowCompositions: 1, SurfaceHosts: 2, InputRegistrations: 3}, done)
	if len(calls) != 2 || calls[0].expected != nil || calls[1].expected == nil ||
		*calls[1].expected != (windowObjectCounts{1, 2, 3}) || calls[0].handle == calls[1].handle {
		t.Fatalf("the library received %+v, want no counts, then the expected counts, with a handle for each", calls)
	}
	end()
	if len(ended) != 1 || ended[0] != calls[1].handle {
		t.Fatalf("the end reached the library with %v, want [%d]", ended, calls[1].handle)
	}
	counted := diagnosticArrival(t, "window_objects_counted").(func(uintptr, int64, int64, int64, bool))
	counted(calls[1].handle, 0, 1, 0, false)
	counted(calls[0].handle, 4, 5, 6, true)
	want := []answer{{platform.WindowObjects{SurfaceHosts: 1}, false}, {platform.WindowObjects{WindowCompositions: 4, SurfaceHosts: 5, InputRegistrations: 6}, true}}
	if len(answers) != 2 || answers[0] != want[0] || answers[1] != want[1] {
		t.Fatalf("the waits answered %+v, want %+v", answers, want)
	}
}

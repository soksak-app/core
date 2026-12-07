//go:build darwin && diagnostics

package darwin

// The window object counts of the Go module against the answers of the native library. The library answers on the main thread,
// which a test of this package does not run, so the test replaces the bound functions with ones that record their calls and calls
// the answer function of the library itself.

import (
	"testing"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	"github.com/soksak-app/core/packages/host/go/src/platform/darwin/abi"
)

// A wait hands the library its expected counts, or none, with a handle of its own, its end ends the wait of that handle, and each
// answer of the library reaches the done of its handle with the counts and whether they were reached.
// contract: platform.darwin.window-object-wait-answers-the-counts-or-its-own-end
func TestAWindowObjectWaitAnswersThroughTheCallbackOfItsHandleAndItsEnd(t *testing.T) {
	savedWait, savedEnd := diagnosticNative.CountWhen, diagnosticNative.EndCountWait
	t.Cleanup(func() { diagnosticNative.CountWhen, diagnosticNative.EndCountWait = savedWait, savedEnd })
	type call struct {
		expected *platform.WindowObjects
		handle   uintptr
	}
	var calls []call
	diagnosticNative.CountWhen = func(expected *abi.SpWindowObjects, handle uintptr) {
		var copied *platform.WindowObjects
		if expected != nil {
			copied = &platform.WindowObjects{
				WindowCompositions: expected.WindowCompositions,
				SurfaceHosts:       expected.SurfaceHosts,
				InputRegistrations: expected.InputRegistrations,
			}
		}
		calls = append(calls, call{copied, handle})
	}
	var ended []uintptr
	diagnosticNative.EndCountWait = func(handle uintptr) { ended = append(ended, handle) }
	type answer struct {
		counts  platform.WindowObjects
		reached bool
	}
	var answers []answer
	done := func(counts platform.WindowObjects, reached bool) { answers = append(answers, answer{counts, reached}) }
	(implementation{}).WindowObjectsWhen(nil, done)
	end := (implementation{}).WindowObjectsWhen(&platform.WindowObjects{WindowCompositions: 1, SurfaceHosts: 2, InputRegistrations: 3}, done)
	if len(calls) != 2 || calls[0].expected != nil || calls[1].expected == nil ||
		*calls[1].expected != (platform.WindowObjects{WindowCompositions: 1, SurfaceHosts: 2, InputRegistrations: 3}) || calls[0].handle == calls[1].handle {
		t.Fatalf("the library received the calls %+v, want no counts and then 1, 2 and 3 with distinct handles", calls)
	}
	end()
	if len(ended) != 1 || ended[0] != calls[1].handle {
		t.Fatalf("the end reached the library with %v, want [%d]", ended, calls[1].handle)
	}
	goHost_window_objects_counted(calls[1].handle, 1, 0, 0, false)
	goHost_window_objects_counted(calls[0].handle, 4, 5, 6, true)
	want := []answer{{platform.WindowObjects{WindowCompositions: 1}, false}, {platform.WindowObjects{WindowCompositions: 4, SurfaceHosts: 5, InputRegistrations: 6}, true}}
	if len(answers) != 2 || answers[0] != want[0] || answers[1] != want[1] {
		t.Fatalf("the waits answered %+v, want %+v", answers, want)
	}
}

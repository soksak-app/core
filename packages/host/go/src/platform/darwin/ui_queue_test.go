//go:build darwin

package darwin

// The UI queue of the Go module against the answers of the native library. The library runs the queue on
// the main thread, which a test of this package does not run, so the test replaces the bound functions with ones that record their
// calls and calls the run function of the library itself.

import "testing"

// Each enqueued work hands the library a handle of its own, and the run of the library runs the work of its handle once.
// contract: platform.darwin.ui-queue-runs-on-the-main-thread-in-order
func TestEnqueuedWorkRunsThroughTheCallbackOfItsHandle(t *testing.T) {
	saved := native.UiEnqueue
	t.Cleanup(func() { native.UiEnqueue = saved })
	var queued []uintptr
	native.UiEnqueue = func(handle uintptr) { queued = append(queued, handle) }
	var ran []int
	for index := range 3 {
		if err := (implementation{}).EnqueueUI(func() { ran = append(ran, index) }); err != nil {
			t.Fatal(err)
		}
	}
	if len(queued) != 3 || queued[0] == queued[1] || queued[1] == queued[2] || len(ran) != 0 {
		t.Fatalf("the library received the handles %v and %v ran, want three distinct handles and no run", queued, ran)
	}
	for _, handle := range queued {
		goHost_native_ui_run(handle)
	}
	if len(ran) != 3 || ran[0] != 0 || ran[1] != 1 || ran[2] != 2 {
		t.Fatalf("the runs of the library ran %v, want [0 1 2]", ran)
	}
}

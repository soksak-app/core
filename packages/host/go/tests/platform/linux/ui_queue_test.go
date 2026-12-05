//go:build linux

package linux

// The UI queue of the Linux module (src/platform/linux/ui_queue.go) against the UI queue of the native library on the default GLib
// main context, which the main goroutine of the test runs on the main thread.

import (
	"reflect"
	"testing"

	"golang.org/x/sys/unix"
)

// ranWork is one run of an enqueued work: its index and whether it ran on the main thread.
type ranWork struct {
	index  int
	onMain bool
}

// The work that a test goroutine enqueues runs once on the main thread, in the order of the enqueues.
// contract: platform.linux.ui-queue-runs-on-the-main-thread-in-order
func TestEnqueuedWorkRunsOnTheMainThreadInItsOrder(t *testing.T) {
	system := current(t)
	ran := make(chan ranWork, 3)
	for index := range 3 {
		if err := system.EnqueueUI(func() { ran <- ranWork{index, unix.Gettid() == unix.Getpid()} }); err != nil {
			t.Fatal(err)
		}
	}
	var got []ranWork
	for range 3 {
		got = append(got, <-ran)
	}
	want := []ranWork{{0, true}, {1, true}, {2, true}}
	if !reflect.DeepEqual(got, want) {
		t.Fatalf("the work ran as %v, want the three enqueues in order on the main thread", got)
	}
}

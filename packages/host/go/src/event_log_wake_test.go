package host

import (
	"runtime"
	"testing"
	"time"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	testplatform "github.com/soksak-app/core/packages/host/go/tests/platform"
)

type pipeWake struct {
	platform.Platform
	descriptor int
}

func (p pipeWake) NativeEventWake() (int, error) { return p.descriptor, nil }

// libraryWake makes the wake of a native ring as the native layer of the system makes it, a pipe on macOS and Linux and an event
// object on Windows, and releases it at the end of the test. It answers the wake and its set.
func libraryWake(t *testing.T) (pipeWake, func() error) {
	t.Helper()
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	wake, set, release, err := testplatform.LibraryWake()
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() {
		if err := release(); err != nil {
			t.Error(err)
		}
	})
	return pipeWake{Platform: system, descriptor: wake}, set
}

// A set of the wake of the native ring reaches the Wake of the writer, again after the first.
// contract: log.native.wake-stores-a-record-at-once
func TestNativeWakeTurnsThePipeIntoTheWakeOfTheWriter(t *testing.T) {
	library, set := libraryWake(t)
	wake, err := nativeWake(library)
	if err != nil {
		t.Fatal(err)
	}
	for round := range 2 {
		if err := set(); err != nil {
			t.Fatal(err)
		}
		select {
		case <-wake:
		case <-time.After(10 * time.Second):
			t.Fatalf("round %d: the set did not reach the wake of the writer", round)
		}
	}
}

// A second writer of the process takes the wake of the same descriptor of the native library, and the descriptor stays open
// and keeps waking it after the collector ran: the library owns the descriptor for the life of the process (event_ring.h), and
// a pipe without its read end refuses the byte that each record writes.
// contract: log.native.wake-stores-a-record-at-once
func TestNativeWakeKeepsTheDescriptorOfTheLibraryOpenForASecondWriter(t *testing.T) {
	library, set := libraryWake(t)
	if _, err := nativeWake(library); err != nil {
		t.Fatal(err)
	}
	wake, err := nativeWake(library)
	if err != nil {
		t.Fatal(err)
	}
	for round := range 100 {
		runtime.GC()
		if err := set(); err != nil {
			t.Fatalf("round %d: the wake refuses a set: %v", round, err)
		}
		select {
		case <-wake:
		case <-time.After(10 * time.Second):
			t.Fatalf("round %d: the set did not reach the wake of the second writer", round)
		}
	}
	if err := testplatform.WakeOpen(library.descriptor); err != nil {
		t.Fatalf("the wake of the library is closed: %v", err)
	}
}

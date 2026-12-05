package host

import (
	"os"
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

// libraryPipe makes a pipe as the native library makes its wake pipe and closes its write end at the end of the test.
func libraryPipe(t *testing.T) (int, *os.File) {
	t.Helper()
	descriptor, writer, err := testplatform.LibraryWakePipe()
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { writer.Close() })
	return descriptor, writer
}

// A byte in the pipe of the native ring reaches the Wake of the writer, again after the first.
// contract: log.native.wake-stores-a-record-at-once
func TestNativeWakeTurnsThePipeIntoTheWakeOfTheWriter(t *testing.T) {
	descriptor, writer := libraryPipe(t)
	wake, err := nativeWake(pipeWake{descriptor: descriptor})
	if err != nil {
		t.Fatal(err)
	}
	for range 2 {
		if _, err := writer.Write([]byte{0}); err != nil {
			t.Fatal(err)
		}
		<-wake
	}
}

// A second writer of the process takes the wake of the same descriptor of the native library, and the descriptor stays open
// and keeps waking it after the collector ran: the library owns the descriptor for the life of the process (event_ring.h), and
// a pipe without its read end refuses the byte that each record writes.
// contract: log.native.wake-stores-a-record-at-once
func TestNativeWakeKeepsTheDescriptorOfTheLibraryOpenForASecondWriter(t *testing.T) {
	descriptor, writer := libraryPipe(t)
	if _, err := nativeWake(pipeWake{descriptor: descriptor}); err != nil {
		t.Fatal(err)
	}
	wake, err := nativeWake(pipeWake{descriptor: descriptor})
	if err != nil {
		t.Fatal(err)
	}
	for round := range 100 {
		runtime.GC()
		if _, err := writer.Write([]byte{0}); err != nil {
			t.Fatalf("round %d: the wake pipe refuses a byte: %v", round, err)
		}
		select {
		case <-wake:
		case <-time.After(10 * time.Second):
			t.Fatalf("round %d: the byte did not reach the wake of the second writer", round)
		}
	}
	if err := testplatform.DescriptorOpen(descriptor); err != nil {
		t.Fatalf("the descriptor of the library is closed: %v", err)
	}
}

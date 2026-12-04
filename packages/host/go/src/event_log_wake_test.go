package host

import (
	"os"
	"runtime"
	"syscall"
	"testing"
	"time"

	"golang.org/x/sys/unix"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

type pipeWake struct {
	platform.Platform
	descriptor int
}

func (p pipeWake) NativeEventWake() (int, error) { return p.descriptor, nil }

// libraryPipe makes a pipe as the native library makes its wake pipe: both ends do not block and close on exec, and no file of
// the test owns the read end, whose descriptor it returns with a file of the write end.
func libraryPipe(t *testing.T) (int, *os.File) {
	t.Helper()
	ends := make([]int, 2)
	if err := syscall.Pipe(ends); err != nil {
		t.Fatal(err)
	}
	for _, end := range ends {
		if err := syscall.SetNonblock(end, true); err != nil {
			t.Fatal(err)
		}
		syscall.CloseOnExec(end)
	}
	writer := os.NewFile(uintptr(ends[1]), "native event wake writer")
	t.Cleanup(func() { writer.Close() })
	return ends[0], writer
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
	if _, err := unix.FcntlInt(uintptr(descriptor), unix.F_GETFD, 0); err != nil {
		t.Fatalf("the descriptor of the library is closed: %v", err)
	}
}

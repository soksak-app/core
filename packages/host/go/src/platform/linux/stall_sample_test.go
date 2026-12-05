//go:build linux

package linux

import (
	"fmt"
	"os"
	"path/filepath"
	"runtime"
	"strings"
	"syscall"
	"testing"
	"unsafe"
)

// The sample of a stall writes, for one second, the kernel state and the stack of every thread of the process except the thread
// that samples, so a thread that waits is in the file with its name (docs/spec/hosts.md#linux-thread-sample).
// contract: platform.linux.stall-sample-writes-every-thread
func TestTheSampleOfAStallWritesTheStateAndTheStackOfEveryThread(t *testing.T) {
	if err := ensureNative(); err != nil {
		t.Fatal(err)
	}
	release := make(chan struct{})
	ready := make(chan int)
	done := make(chan struct{})
	go func() {
		defer close(done)
		runtime.LockOSThread()
		defer runtime.UnlockOSThread()
		name := []byte("sampled-waits\x00")
		// PR_SET_NAME names the calling thread, which the file names by its comm.
		if _, _, errno := syscall.RawSyscall(syscall.SYS_PRCTL, syscall.PR_SET_NAME, uintptr(unsafe.Pointer(&name[0])), 0); errno != 0 {
			t.Errorf("name the thread: %v", errno)
		}
		ready <- syscall.Gettid()
		<-release
	}()
	tid := <-ready
	path := filepath.Join(t.TempDir(), "stall.txt")
	sampled := (implementation{}).SampleThreads(path)
	close(release)
	<-done
	if sampled != nil {
		t.Fatal(sampled)
	}
	data, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	text := string(data)
	if !strings.HasPrefix(text, fmt.Sprintf("Sample of process %d for ", os.Getpid())) {
		t.Fatalf("the file does not start with the process: %s", text)
	}
	var section string
	for _, part := range strings.Split(text, "\n\n") {
		if strings.HasPrefix(part, fmt.Sprintf("Thread %d ", tid)) {
			section = part
		}
	}
	for _, want := range []string{"sampled-waits", "\n  Kernel: ", "\n  Stack in "} {
		if !strings.Contains(section, want) {
			t.Fatalf("the section of the thread %d has no %q: %s", tid, want, text)
		}
	}
}

// A file that cannot be written fails the sample with an error that names the file.
// contract: platform.linux.stall-sample-to-an-unwritable-file-names-it
func TestAFileThatCannotBeWrittenFailsTheSampleAndNamesTheFile(t *testing.T) {
	if err := ensureNative(); err != nil {
		t.Fatal(err)
	}
	path := "/proc/stall-sample-test/missing.txt"
	if err := (implementation{}).SampleThreads(path); err == nil || !strings.Contains(err.Error(), path) {
		t.Fatalf("the sample of %s ended with %v", path, err)
	}
}

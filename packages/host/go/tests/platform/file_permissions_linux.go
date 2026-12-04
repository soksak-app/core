//go:build linux

package platform

import (
	"errors"
	"fmt"
	"os"
	"os/exec"
	"runtime"
	"testing"

	"golang.org/x/sys/unix"
)

// fileCapabilities are the capabilities by which a process of uid 0 passes the file permission bits: CAP_DAC_OVERRIDE for a
// read, a write and a search, and CAP_DAC_READ_SEARCH for a read and a search.
const fileCapabilities = 1<<unix.CAP_DAC_OVERRIDE | 1<<unix.CAP_DAC_READ_SEARCH

// WithFilePermissions runs action on the calling goroutine while the file permission bits bind its thread as they bind a
// process of an ordinary user, so a mode that refuses a read, a write or a removal also refuses it to a process of uid 0.
// Linux keeps the capability sets for each thread: the function locks the goroutine to its thread, removes the file
// capabilities from the effective set of that thread for the action, and gives the earlier set back after it, also when the
// action ends its goroutine. A goroutine that the action starts runs on any thread of the process and keeps the capabilities
// of that thread. A thread without them keeps its set. When the earlier set cannot be given back, the thread stays locked, so
// it ends with the goroutine.
func WithFilePermissions(action func()) (err error) {
	runtime.LockOSThread()
	header := unix.CapUserHeader{Version: unix.LINUX_CAPABILITY_VERSION_3}
	var held [2]unix.CapUserData
	if err := unix.Capget(&header, &held[0]); err != nil {
		runtime.UnlockOSThread()
		return fmt.Errorf("read the capabilities: %w", err)
	}
	bound := held
	bound[0].Effective &^= fileCapabilities
	if err := unix.Capset(&header, &bound[0]); err != nil {
		runtime.UnlockOSThread()
		return fmt.Errorf("remove the file capabilities: %w", err)
	}
	defer func() {
		if restore := unix.Capset(&header, &held[0]); restore != nil {
			err = errors.Join(err, fmt.Errorf("give the file capabilities back: %w", restore))
			return
		}
		runtime.UnlockOSThread()
	}()
	action()
	return nil
}

// fileBoundVariable marks the test process that RunBoundByFilePermissions started.
const fileBoundVariable = "SOKSAK_TEST_FILE_BOUND"

// RunBoundByFilePermissions makes the test t run in a process that the file permission bits bind, for a test whose file work
// runs on goroutines that it does not start itself, which WithFilePermissions does not bind. A process of another user than
// uid 0 is so bound, and the test runs in it: the function answers false. In a process of uid 0 the function starts the test
// binary again for t alone and answers true once that process passed, so t ends: the bounding set of a thread limits the
// capabilities that a program that the thread starts receives at its execve, so the function removes CAP_DAC_OVERRIDE and
// CAP_DAC_READ_SEARCH from the bounding set of a thread that it locks and then ends, and starts the process from that
// thread. The started process answers false after it checked that its effective set holds neither capability.
func RunBoundByFilePermissions(t *testing.T) bool {
	t.Helper()
	if os.Getenv(fileBoundVariable) != "" {
		header := unix.CapUserHeader{Version: unix.LINUX_CAPABILITY_VERSION_3}
		var held [2]unix.CapUserData
		if err := unix.Capget(&header, &held[0]); err != nil {
			t.Fatalf("read the capabilities: %v", err)
		}
		if held[0].Effective&fileCapabilities != 0 {
			t.Fatalf("the bound test process holds the file capabilities: effective set %#x", held[0].Effective)
		}
		return false
	}
	if os.Geteuid() != 0 {
		return false
	}
	ended := make(chan error, 1)
	go func() {
		// The thread keeps its reduced bounding set, so it stays locked and ends with this goroutine.
		runtime.LockOSThread()
		for _, capability := range []uintptr{unix.CAP_DAC_OVERRIDE, unix.CAP_DAC_READ_SEARCH} {
			if err := unix.Prctl(unix.PR_CAPBSET_DROP, capability, 0, 0, 0); err != nil {
				ended <- fmt.Errorf("remove capability %d from the bounding set: %w", capability, err)
				return
			}
		}
		test := exec.Command(os.Args[0], "-test.run=^"+t.Name()+"$", "-test.count=1", "-test.v")
		test.Env = append(os.Environ(), fileBoundVariable+"=1")
		test.Stdout = os.Stdout
		test.Stderr = os.Stderr
		ended <- test.Run()
	}()
	if err := <-ended; err != nil {
		t.Fatalf("the test process bound by the file permission bits failed: %v", err)
	}
	return true
}

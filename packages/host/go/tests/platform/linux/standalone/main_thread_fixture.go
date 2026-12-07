//go:build linux

// Package standalone gives the tests of the Linux module of the Go host library, which run no framework, the functions of the
// native test interface (packages/native/tests/platform/linux/support/host_test_api.h) that they pass to the start of the
// main-thread protocol, and the worker query of the protocol. It imports no package of the host library, so the tests of the Linux
// module import it without an import cycle.
package standalone

import (
	"fmt"
	"sync"

	"github.com/ebitengine/purego"
)

// testLibrary is the soname of the test library of the native test interface, which the dynamic loader finds through the run path
// of the test executable (`make -C packages/native build-host-test`).
const testLibrary = "libsoksak-linux-host-test.so"

// library is the soname of the shared native library, which the Linux module loads, so a load here finds the same object.
const library = "libsoksak-linux.so"

// Handoffs are the addresses of the call function and the enter function that a test passes to StartMainThread of the Linux
// module in place of syscallX and crosscall2 of the purego fork. The tests install no handoff of purego, so the protocol calls
// neither, and each ends the process with its name.
type Handoffs struct {
	Call, Enter uintptr
}

var handoffs struct {
	once   sync.Once
	values Handoffs
	err    error
}

// TestOnlyHandoffs loads the test library once and returns the addresses of its call function and its enter function; a failure
// of the load is the answer of every later call.
func TestOnlyHandoffs() (Handoffs, error) {
	handoffs.once.Do(func() {
		library, err := purego.Dlopen(testLibrary, purego.RTLD_NOW|purego.RTLD_LOCAL)
		if err != nil {
			handoffs.err = fmt.Errorf("load the native test library %s: %w", testLibrary, err)
			return
		}
		for _, each := range []struct {
			symbol  string
			address *uintptr
		}{
			{"sp_host_test_call_without_handoff", &handoffs.values.Call},
			{"sp_host_test_enter_without_handoff", &handoffs.values.Enter},
		} {
			address, err := purego.Dlsym(library, each.symbol)
			if err != nil {
				handoffs.err = fmt.Errorf("native test symbol %s: %w", each.symbol, err)
				return
			}
			*each.address = address
		}
	})
	return handoffs.values, handoffs.err
}

var worker struct {
	once  sync.Once
	query func() bool
	err   error
}

// IsWorker answers through the worker query of the main-thread protocol (sp_main_thread_is_worker of main_thread_linux.h) whether
// the calling thread is the worker, on which a step of the main thread runs its Go code. A failure of the load is the answer of
// every call.
func IsWorker() (bool, error) {
	worker.once.Do(func() {
		handle, err := purego.Dlopen(library, purego.RTLD_NOW|purego.RTLD_LOCAL)
		if err != nil {
			worker.err = fmt.Errorf("load the native library %s: %w", library, err)
			return
		}
		address, err := purego.Dlsym(handle, "sp_main_thread_is_worker")
		if err != nil {
			worker.err = fmt.Errorf("native symbol sp_main_thread_is_worker: %w", err)
			return
		}
		purego.RegisterFunc(&worker.query, address)
	})
	if worker.err != nil {
		return false, worker.err
	}
	return worker.query(), nil
}

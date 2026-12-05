//go:build linux

// Package standalone gives the tests of the Linux module of the Go host library, which run no framework, the main-thread
// functions of the native test interface (packages/native/tests/platform/linux/support/host_test_api.h). It imports no package of
// the host library, so the tests of the Linux module import it without an import cycle.
package standalone

import (
	"fmt"
	"sync"

	"github.com/ebitengine/purego"
)

// testLibrary is the soname of the test library of the native test interface, which the dynamic loader finds through the run path
// of the test executable (`make -C packages/native build-host-test`).
const testLibrary = "libsoksak-linux-host-test.so"

// MainThreadFunctions are the addresses of the test main-thread functions: Worker runs a task on the calling thread, Main runs a
// call on the main thread, and IsWorker answers whether the calling thread is the main thread, which runs the tasks of a test.
type MainThreadFunctions struct {
	Worker, Main, IsWorker uintptr
}

var functions struct {
	once   sync.Once
	values MainThreadFunctions
	err    error
}

// TestOnlyMainThread loads the test library once and returns the addresses of its main-thread functions; a failure of the load
// is the answer of every later call.
func TestOnlyMainThread() (MainThreadFunctions, error) {
	functions.once.Do(func() {
		library, err := purego.Dlopen(testLibrary, purego.RTLD_NOW|purego.RTLD_LOCAL)
		if err != nil {
			functions.err = fmt.Errorf("load the native test library %s: %w", testLibrary, err)
			return
		}
		for _, each := range []struct {
			symbol  string
			address *uintptr
		}{
			{"sp_host_test_run_directly", &functions.values.Worker},
			{"sp_host_test_run_on_main", &functions.values.Main},
			{"sp_host_test_is_worker", &functions.values.IsWorker},
		} {
			address, err := purego.Dlsym(library, each.symbol)
			if err != nil {
				functions.err = fmt.Errorf("native test symbol %s: %w", each.symbol, err)
				return
			}
			*each.address = address
		}
	})
	return functions.values, functions.err
}

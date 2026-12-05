//go:build linux

package linux

import (
	"os"
	"testing"

	fixture "github.com/soksak-app/core/packages/host/go/tests/platform/linux/standalone"
)

// TestMain installs the test main-thread functions of the native test interface, because the tests of this package run the Linux
// module without a framework adapter and the start of the host requires the functions of the framework (RequireMainThread).
func TestMain(m *testing.M) {
	functions, err := fixture.TestOnlyMainThread()
	if err != nil {
		panic(err)
	}
	InstallMainThread(functions.Worker, functions.Main, functions.IsWorker)
	os.Exit(m.Run())
}

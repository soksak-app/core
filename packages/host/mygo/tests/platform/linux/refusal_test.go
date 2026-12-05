//go:build linux

package linux

import (
	"errors"
	"os"
	"os/exec"
	"strings"
	"testing"

	mygolinux "github.com/soksak-app/core/packages/host/mygo/src/platform/linux"
	"github.com/soksak-app/core/packages/host/mygo/tests/support"
)

// testApplication names the child process that runs the test application of the adapter (support.Main) with the tests of this
// package.
const testApplication = "SOKSAK_MYGO_TEST_APPLICATION"

// TestMain runs the test application of the adapter in the child process of the refusal test, and the tests of this package
// without it otherwise.
func TestMain(m *testing.M) {
	if os.Getenv(testApplication) != "" {
		support.Main(m, nil, func() {})
		return
	}
	os.Exit(m.Run())
}

// The test application of the adapter refuses to run on Linux before it runs a test: mygo runs its GTK handlers as Go code on the
// main thread and has no worker, and a test of a window of mygo on Linux waits for a resize event that GTK does not send to a
// hidden window until the limit of its runner ends the whole run.
// contract: mygo.linux.test-application-is-refused-without-a-worker
func TestTheTestApplicationOnLinuxRefusesToRunWithoutAWorker(t *testing.T) {
	if os.Getenv(testApplication) != "" {
		t.Fatal("the test application ran the tests instead of its refusal")
	}
	executable, err := os.Executable()
	if err != nil {
		t.Fatal(err)
	}
	// A child that does not end leaves the check to the limit of its runner, which ends the processes of the check.
	command := exec.Command(executable, "-test.run=^TestTheTestApplicationOnLinuxRefusesToRunWithoutAWorker$", "-test.v")
	command.Env = append(os.Environ(), testApplication+"=1")
	output, err := command.CombinedOutput()
	var exit *exec.ExitError
	if !errors.As(err, &exit) || exit.ExitCode() != 1 {
		t.Fatalf("the test application ended with %v, want exit status 1:\n%s", err, output)
	}
	if want := mygolinux.ErrNoWorker.Error() + "\n"; string(output) != want {
		t.Fatalf("the test application wrote\n%s\nwant\n%s", output, want)
	}
	if strings.Contains(string(output), "=== RUN") {
		t.Fatalf("the test application ran a test:\n%s", output)
	}
}

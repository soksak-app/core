//go:build darwin

package system_test

import (
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"
)

// The test application owns the same explicit provider startup boundary as the production host. A selected pure framework test must
// not bypass a broken native installation merely because its body does not invoke native code. Only the darwin layer of the adapter
// loads the library that SOKSAK_NATIVE_LIBRARY names; on Linux the Go language host library loads it by its soname through the run
// path of the executable (docs/spec/hosts.md#linux-state).
// contract: mygo.test-application.native-startup-failure-precedes-the-tests
func TestTheTestApplicationReportsNativeStartupFailureBeforeRunningSelectedTests(t *testing.T) {
	executable, err := os.Executable()
	if err != nil {
		t.Fatal(err)
	}
	library := filepath.Join(t.TempDir(), "missing-native-library.dylib")
	if !filepath.IsAbs(library) {
		t.Fatalf("test library path is not absolute: %s", library)
	}
	// A child that does not end leaves the check to the limit of its runner, which ends the processes of the check.
	command := exec.Command(executable, "-test.run=^TestADropOfAPathThatNoLongerResolvesIsRefused$", "-test.v")
	// A startup test must not accidentally enter the helper of its parent.
	for _, entry := range os.Environ() {
		name, _, _ := strings.Cut(entry, "=")
		if name != systemHelper && name != "SOKSAK_NATIVE_LIBRARY" {
			command.Env = append(command.Env, entry)
		}
	}
	command.Env = append(command.Env, "SOKSAK_NATIVE_LIBRARY="+library)
	output, err := command.CombinedOutput()
	if err == nil {
		t.Fatalf("selected framework test bypassed the invalid native provider:\n%s", output)
	}
	text := string(output)
	if !strings.Contains(text, "native library "+library) {
		t.Fatalf("native startup failure did not name its library: %v\n%s", err, output)
	}
	if strings.Contains(text, "panic:") || strings.Contains(text, "PASS: TestADropOfAPathThatNoLongerResolvesIsRefused") {
		t.Fatalf("native startup failure panicked or ran the selected test:\n%s", output)
	}
}

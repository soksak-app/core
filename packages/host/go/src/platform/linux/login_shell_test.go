//go:build linux

package linux

import (
	"os"
	"os/exec"
	"strconv"
	"strings"
	"testing"
)

// The login shell is the one that the user database names for the user of the process (docs/spec/cli.md#agents-in-the-application).
// The read starts the native library through purego, which loads the library, binds its functions and installs the main-thread
// functions and the callback tables.
// contract: setup.host.reads-the-login-shell-environment
func TestTheLoginShellIsTheShellOfTheUserDatabase(t *testing.T) {
	output, err := exec.Command("getent", "passwd", strconv.Itoa(os.Getuid())).Output()
	if err != nil {
		t.Fatalf("getent: %v", err)
	}
	fields := strings.Split(strings.TrimSpace(string(output)), ":")
	if len(fields) != 7 {
		t.Fatalf("getent printed %q", output)
	}
	shell, err := implementation{}.LoginShell()
	if err != nil || shell != fields[6] {
		t.Fatalf("LoginShell answered %q, %v; the user database names %q", shell, err, fields[6])
	}
}

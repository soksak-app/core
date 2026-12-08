package adapter_test

// Checks the temporary folder that a test gives a host that it starts in its own process (docs/operations/examples.md#temporary-folders).

import (
	"os"
	"path/filepath"
	"strings"
	"testing"

	host "github.com/soksak-app/core/packages/host/go/src"
	"github.com/soksak-app/core/packages/host/mygo/tests/support"
)

// The host keeps its socket folder in the temporary folder across its runs, so a host that a test starts in the test process makes
// that folder in a short folder of its own, which ends with the host and leaves the temporary folder of the process as it was. Each
// system reads its own variables of the temporary folder, so the folder of the host is the value of each of them.
// contract: test-support.host-temporary.ends-with-the-host
func TestAHostInTheTestProcessMakesItsSocketFolderInAFolderThatEndsWithIt(t *testing.T) {
	type entry struct {
		value string
		set   bool
	}
	previous := map[string]entry{}
	for _, name := range support.TemporaryVariables {
		value, set := os.LookupEnv(name)
		previous[name] = entry{value, set}
	}
	end, err := support.HostTemporary()
	if err != nil {
		t.Fatal(err)
	}
	folder := os.Getenv(support.TemporaryVariables[0])
	for _, name := range support.TemporaryVariables {
		if value := os.Getenv(name); value != folder {
			t.Errorf("%s is %q, want the folder %q of the host", name, value, folder)
		}
	}
	if !strings.HasPrefix(host.SocketDirectory(), filepath.Clean(folder)+string(filepath.Separator)) {
		t.Fatalf("the socket folder %s is not in the folder %s of the host", host.SocketDirectory(), folder)
	}
	if err := os.MkdirAll(host.SocketDirectory(), 0o700); err != nil {
		t.Fatal(err)
	}
	if err := end(); err != nil {
		t.Fatal(err)
	}
	if _, err := os.Stat(folder); !os.IsNotExist(err) {
		t.Fatalf("the folder %s of the host remains: %v", folder, err)
	}
	for _, name := range support.TemporaryVariables {
		now, nowSet := os.LookupEnv(name)
		if before := previous[name]; now != before.value || nowSet != before.set {
			t.Errorf("%s is %q (set %v) after the end, want %q (set %v)", name, now, nowSet, before.value, before.set)
		}
	}
}

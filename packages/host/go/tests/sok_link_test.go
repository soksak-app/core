//go:build darwin || linux

package host_test

// Checks the link to the sok of the application bundle that the start writes into the configuration directory, which the hook of a
// session in a tab runs (docs/spec/sidecars.md#processes-of-a-surface).

import (
	"os"
	"path/filepath"
	"strings"
	"testing"

	host "github.com/soksak-app/core/packages/host/go/src"
	"github.com/soksak-app/core/packages/host/go/tests/support"
)

// contract: sidecars.environment.start-links-the-sok
func TestTheStartLinksTheSokOfTheBundleInTheConfigurationDirectory(t *testing.T) {
	support.UseEventLog(t)
	executable, err := os.Executable()
	if err != nil {
		t.Fatal(err)
	}
	want := filepath.Join(filepath.Dir(executable), "sok")
	config := installedFixture(t)
	link := filepath.Join(config, "sok")
	// A link that an earlier host of the directory left names a sok that no longer exists.
	if err := os.Symlink("/missing/soksak.app/Contents/MacOS/sok", link); err != nil {
		t.Fatal(err)
	}
	sidecars, err := host.NewInstalledSidecars(config)
	if err != nil {
		t.Fatalf("the start failed: %v", err)
	}
	sidecars.Stop()
	target, err := os.Readlink(link)
	if err != nil || target != want {
		t.Fatalf("the link names %q (%v), not %q", target, err, want)
	}
	entries, err := os.ReadDir(config)
	if err != nil {
		t.Fatal(err)
	}
	for _, entry := range entries {
		if strings.HasPrefix(entry.Name(), ".sok") {
			t.Fatalf("the start left %s in the configuration directory", entry.Name())
		}
	}
}

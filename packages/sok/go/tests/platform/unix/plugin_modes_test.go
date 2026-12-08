//go:build unix

package unix

// The umask of a process and the Unix mode of a file exist only on macOS and Linux, so the install of a plugin under a umask is
// checked there.

import (
	"os"
	"os/exec"
	"path/filepath"
	"testing"

	sok "github.com/soksak-app/core/packages/sok/go/src"
	"github.com/soksak-app/core/packages/sok/go/tests/support"
)

// contract: cli.plugin.install-modes-ignore-the-umask
func TestPluginInstallSetsTheModesWhateverTheUmask(t *testing.T) {
	platform, err := sok.CurrentPlatform()
	if err != nil {
		t.Fatal(err)
	}
	// The built sok chooses plugins with the CoreVersion of this Go package.
	index := support.PluginVersionsFor(t, sok.CoreVersion, "0.2.0")
	config := t.TempDir()
	support.RunJSON(t, "registry", "use", index, "--config-dir", config)
	// The umask belongs to the executable process, so the check builds sok and runs it in a shell with umask 077.
	binary := filepath.Join(t.TempDir(), "sok")
	if output, err := exec.Command("go", "build", "-o", binary, "github.com/soksak-app/core/packages/sok/go/src/cmd/sok").CombinedOutput(); err != nil {
		t.Fatalf("go build: %v\n%s", err, output)
	}
	install := exec.Command("sh", "-c", `umask 077 && exec "$0" "$@"`, binary, "plugin", "install", "probe", "--config-dir", config)
	if output, err := install.CombinedOutput(); err != nil {
		t.Fatalf("plugin install: %v\n%s", err, output)
	}
	for path, want := range map[string]os.FileMode{
		filepath.Join(config, "sidecars/scope-sidecar-worker/0.1.0", platform, "build/worker"): 0o755,
		filepath.Join(config, "plugins/probe/0.2.0/ui/b.js"):                                   0o644,
	} {
		if info, err := os.Stat(path); err != nil || info.Mode().Perm() != want {
			t.Fatalf("%s: mode %v err %v, want %v", path, info.Mode().Perm(), err, want)
		}
	}
}

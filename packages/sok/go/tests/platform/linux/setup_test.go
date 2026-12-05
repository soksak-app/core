//go:build linux

package linux

import (
	"os"
	"path/filepath"
	"runtime"
	"testing"

	sok "github.com/soksak-app/core/packages/sok/go/src"
)

// repositoryFile returns a file of the repository that holds this package, found by walking up from this source file.
func repositoryFile(t *testing.T, relative string) string {
	t.Helper()
	_, here, _, ok := runtime.Caller(0)
	if !ok {
		t.Fatal("the source file of the test is unknown")
	}
	for dir := filepath.Dir(here); ; {
		if _, err := os.Stat(filepath.Join(dir, relative)); err == nil {
			return filepath.Join(dir, relative)
		}
		if filepath.Dir(dir) == dir {
			t.Fatalf("no folder above %s holds %s", here, relative)
		}
		dir = filepath.Dir(dir)
	}
}

// copyExecutable copies the file to the path with mode 0755 and returns the canonical path of the copy.
func copyExecutable(t *testing.T, source, path string) string {
	t.Helper()
	data, err := os.ReadFile(source)
	if err != nil {
		t.Fatal(err)
	}
	if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(path, data, 0o755); err != nil {
		t.Fatal(err)
	}
	canonical, err := filepath.EvalSymlinks(path)
	if err != nil {
		t.Fatal(err)
	}
	return canonical
}

// contract: cli.setup.user-path-registration
func TestTheSetupRecordIsInTheXdgConfigurationFolder(t *testing.T) {
	// Each case is the XDG_CONFIG_HOME of the login shell, absolute when it names a folder of the home, and the folder of the home
	// that holds the record.
	for _, test := range []struct {
		xdg      string
		set      bool
		absolute bool
		folder   string
	}{
		{"", false, false, ".config"},
		{"relative", true, false, ".config"},
		{"xdg", true, true, "xdg"},
	} {
		home, err := filepath.EvalSymlinks(t.TempDir())
		if err != nil {
			t.Fatal(err)
		}
		executable := copyExecutable(t, repositoryFile(t, "docs/spec/cases/setup/fixture.sh"),
			filepath.Join(home, "Applications", "Test.app", "Contents", "MacOS", "sok"))
		paths := "/usr/bin:/bin"
		environment := sok.AgentEnvironment{Home: &home, Path: &paths, Variables: map[string]string{}}
		if test.set {
			value := test.xdg
			if test.absolute {
				value = filepath.Join(home, value)
			}
			environment.Variables["XDG_CONFIG_HOME"] = value
		}
		if changed, err := sok.ConfigureUserPath(environment, "/bin/zsh", executable, nil); err != nil || !changed {
			t.Fatalf("XDG_CONFIG_HOME %q: changed=%v, %v", test.xdg, changed, err)
		}
		record := filepath.Join(home, test.folder, "app.soksak", "agent-setup.json")
		info, err := os.Stat(record)
		if err != nil {
			t.Fatalf("XDG_CONFIG_HOME %q: %v", test.xdg, err)
		}
		if mode := info.Mode().Perm(); mode != 0o600 {
			t.Fatalf("%s: mode %o", record, mode)
		}
		if _, err := os.Stat(filepath.Join(home, "Library")); !os.IsNotExist(err) {
			t.Fatalf("XDG_CONFIG_HOME %q: a Library folder was created: %v", test.xdg, err)
		}
	}
}

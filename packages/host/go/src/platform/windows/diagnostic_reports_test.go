//go:build windows

package windows

import (
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"testing"

	sys "golang.org/x/sys/windows"
	"golang.org/x/sys/windows/registry"
)

// testKey creates a key of the current user for the settings of one test and removes it at the end of the test.
func testKey(t *testing.T) string {
	t.Helper()
	path := fmt.Sprintf(`Software\soksak-test-%d-%s`, os.Getpid(), t.Name())
	t.Cleanup(func() {
		for _, key := range []string{path + `\LocalDumps\host.exe`, path + `\LocalDumps`, path} {
			if err := registry.DeleteKey(registry.CURRENT_USER, key); err != nil && err != registry.ErrNotExist {
				t.Errorf("remove %s: %v", key, err)
			}
		}
	})
	return path
}

// setFolder writes the value DumpFolder of the key path of the current user.
func setFolder(t *testing.T, path, value string, expand bool) {
	t.Helper()
	key, _, err := registry.CreateKey(registry.CURRENT_USER, path, registry.SET_VALUE)
	if err != nil {
		t.Fatal(err)
	}
	defer key.Close()
	if value == "" {
		return
	}
	if expand {
		err = key.SetExpandStringValue("DumpFolder", value)
	} else {
		err = key.SetStringValue("DumpFolder", value)
	}
	if err != nil {
		t.Fatal(err)
	}
}

// contract: platform.windows.crash.folder-is-the-local-dumps-folder
func TestTheCrashFolderIsTheLocalDumpsFolderOfTheApplication(t *testing.T) {
	root := testKey(t)
	dumps := root + `\LocalDumps`
	if _, err := dumpFolder(registry.CURRENT_USER, dumps, "host.exe"); err == nil || !strings.Contains(err.Error(), "writes no local dumps") {
		t.Fatalf("without the key: %v", err)
	}
	setFolder(t, dumps, "", false)
	local, err := sys.KnownFolderPath(sys.FOLDERID_LocalAppData, 0)
	if err != nil {
		t.Fatal(err)
	}
	if folder, err := dumpFolder(registry.CURRENT_USER, dumps, "host.exe"); err != nil || folder != filepath.Join(local, "CrashDumps") {
		t.Fatalf("the default folder: %q, %v", folder, err)
	}
	setFolder(t, dumps, `%LOCALAPPDATA%\Dumps`, true)
	if folder, err := dumpFolder(registry.CURRENT_USER, dumps, "host.exe"); err != nil || folder != filepath.Join(os.Getenv("LOCALAPPDATA"), "Dumps") {
		t.Fatalf("the folder of the key: %q, %v", folder, err)
	}
	setFolder(t, dumps+`\host.exe`, `C:\HostDumps`, false)
	if folder, err := dumpFolder(registry.CURRENT_USER, dumps, "host.exe"); err != nil || folder != `C:\HostDumps` {
		t.Fatalf("the folder of the application: %q, %v", folder, err)
	}
	if folder, err := dumpFolder(registry.CURRENT_USER, dumps, "other.exe"); err != nil || folder != filepath.Join(os.Getenv("LOCALAPPDATA"), "Dumps") {
		t.Fatalf("the folder of another application: %q, %v", folder, err)
	}
	setFolder(t, dumps+`\host.exe`, `Dumps`, false)
	if _, err := dumpFolder(registry.CURRENT_USER, dumps, "host.exe"); err == nil || !strings.Contains(err.Error(), "not an absolute path") {
		t.Fatalf("a relative folder: %v", err)
	}
}

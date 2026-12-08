//go:build windows

package windows

import (
	"fmt"
	"os"
	"os/exec"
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

// The platform names the folder of the crash reports: Windows Error Reporting writes the dumps of a crashed process only when its
// key LocalDumps exists, so without the key the answer is the error that names it, and with the key it is an absolute folder. The
// registry is read with reg of the system, independently of the host; the value that the key names is judged by
// TestTheCrashFolderIsTheLocalDumpsFolderOfTheApplication.
// contract: diagnostics.crash.folder-is-named-by-the-platform
func TestThePlatformNamesTheFolderOfCrashReports(t *testing.T) {
	query := exec.Command("reg", "query", `HKLM\`+localDumps)
	folder, err := implementation{}.DiagnosticReportsDirectory()
	if query.Run() == nil {
		if err != nil || !filepath.IsAbs(folder) {
			t.Fatalf("the key LocalDumps exists, and the folder is %q, %v", folder, err)
		}
		return
	}
	if err == nil || !strings.HasPrefix(err.Error(), "Windows Error Reporting writes no local dumps") {
		t.Fatalf("the key LocalDumps does not exist, and the folder is %q, %v", folder, err)
	}
}

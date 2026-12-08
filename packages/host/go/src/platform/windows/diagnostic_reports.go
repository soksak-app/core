//go:build windows

package windows

import (
	"errors"
	"fmt"
	"os"
	"path/filepath"

	sys "golang.org/x/sys/windows"
	"golang.org/x/sys/windows/registry"
)

// localDumps is the key of the settings of the local dumps of Windows Error Reporting.
const localDumps = `SOFTWARE\Microsoft\Windows\Windows Error Reporting\LocalDumps`

// DiagnosticReportsDirectory returns the folder in which Windows Error Reporting writes the dump of a crashed process of the
// application, as its settings under HKEY_LOCAL_MACHINE name it.
func (implementation) DiagnosticReportsDirectory() (string, error) {
	executable, err := os.Executable()
	if err != nil {
		return "", fmt.Errorf("the crash report folder: %w", err)
	}
	return dumpFolder(registry.LOCAL_MACHINE, localDumps, filepath.Base(executable))
}

// dumpFolder reads the folder of the local dumps of the executable from the key path under root: the value DumpFolder of the
// subkey of the executable, else that of the key, else the folder %LOCALAPPDATA%\CrashDumps that Windows Error Reporting takes
// when the key names none. Without the key Windows Error Reporting writes no local dump, so the folder is unknown and an error.
func dumpFolder(root registry.Key, path, executable string) (string, error) {
	key, err := registry.OpenKey(root, path, registry.QUERY_VALUE)
	if errors.Is(err, registry.ErrNotExist) {
		return "", fmt.Errorf("Windows Error Reporting writes no local dumps: the key %s does not exist", path)
	}
	if err != nil {
		return "", fmt.Errorf("the crash report folder: %s: %w", path, err)
	}
	defer key.Close()
	for _, subkey := range []string{path + `\` + executable, path} {
		folder, found, err := folderValue(root, subkey)
		if err != nil {
			return "", err
		}
		if found {
			return folder, nil
		}
	}
	local, err := sys.KnownFolderPath(sys.FOLDERID_LocalAppData, 0)
	if err != nil {
		return "", fmt.Errorf("the crash report folder: the local application data folder: %w", err)
	}
	return filepath.Join(local, "CrashDumps"), nil
}

// folderValue reads the value DumpFolder of the key path under root with its environment variables expanded. A key or a value
// that does not exist names no folder.
func folderValue(root registry.Key, path string) (string, bool, error) {
	key, err := registry.OpenKey(root, path, registry.QUERY_VALUE)
	if errors.Is(err, registry.ErrNotExist) {
		return "", false, nil
	}
	if err != nil {
		return "", false, fmt.Errorf("the crash report folder: %s: %w", path, err)
	}
	defer key.Close()
	value, kind, err := key.GetStringValue("DumpFolder")
	if errors.Is(err, registry.ErrNotExist) {
		return "", false, nil
	}
	if err != nil {
		return "", false, fmt.Errorf("the crash report folder: %s\\DumpFolder: %w", path, err)
	}
	if kind == registry.EXPAND_SZ {
		if value, err = registry.ExpandString(value); err != nil {
			return "", false, fmt.Errorf("the crash report folder: %s\\DumpFolder: %w", path, err)
		}
	}
	if !filepath.IsAbs(value) {
		return "", false, fmt.Errorf("the crash report folder: %s\\DumpFolder is not an absolute path: %q", path, value)
	}
	return value, true, nil
}

// CrashRunMarks are none: the run ledger of Windows keeps the process identifier and the moment of a run.
func (implementation) CrashRunMarks() ([]string, error) { return []string{}, nil }

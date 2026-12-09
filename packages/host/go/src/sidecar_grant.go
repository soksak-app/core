package host

// The folder of a folder grant request (docs/spec/sidecars.md#requests): the host names the folder of the setting that the request
// names and refuses the grant with the texts of the refusal table, before the sidecar receives the request.

import (
	"encoding/json"
	"errors"
	"fmt"
	"io/fs"
	"os"
	"path/filepath"
	"strings"
	"syscall"
	"unicode/utf8"
)

// maxGrantValueLength is the longest folder value of a setting in characters (docs/spec/settings.md).
const maxGrantValueLength = 2048

// resolveGrantFolder returns the real path of the folder that the grant of plugin names for sidecar with the setting key. The
// value of the setting is stored as <plugin>.<key> in the common settings of configDir. A grant that is not declared, a folder that
// is not set, is not an absolute path, is longer than the limit, is not a directory, or is not grantable is refused.
func resolveGrantFolder(configDir, plugin, sidecar, key string) (string, error) {
	grants, err := InstalledGrants(configDir)
	if err != nil {
		return "", err
	}
	declared := false
	for _, entry := range grants {
		if entry.Plugin != plugin {
			continue
		}
		if entry.Error != "" {
			return "", errors.New(entry.Error)
		}
		for _, grant := range entry.Grants {
			if grant.Sidecar == sidecar && grant.Setting == key {
				declared = true
			}
		}
	}
	if !declared {
		return "", fmt.Errorf("plugin %s grant %s: not declared", plugin, key)
	}
	settings, err := commonSettings(filepath.Join(configDir, "settings.json"))
	if err != nil {
		return "", err
	}
	value, has := settings[plugin+"."+key]
	if !has || value == nil || value == "" {
		return "", fmt.Errorf("plugin %s grant %s: folder is not set", plugin, key)
	}
	text, ok := value.(string)
	if !ok {
		return "", fmt.Errorf("plugin %s grant %s: %s is not an absolute path", plugin, key, jsonTypeName(value))
	}
	home, err := os.UserHomeDir()
	if err != nil {
		return "", fmt.Errorf("plugin %s grant %s: the home folder is unknown", plugin, key)
	}
	var path string
	switch {
	case strings.HasPrefix(text, "~/"):
		path = filepath.Join(home, text[2:])
	case filepath.IsAbs(text):
		path = text
	default:
		return "", fmt.Errorf("plugin %s grant %s: %s is not an absolute path", plugin, key, text)
	}
	if err := CheckGrantValueLength(plugin, key, text); err != nil {
		return "", err
	}
	path = filepath.Clean(path)
	real, err := filepath.EvalSymlinks(path)
	if err != nil {
		if errors.Is(err, fs.ErrNotExist) || errors.Is(err, syscall.ENOTDIR) {
			return "", fmt.Errorf("plugin %s grant %s: %s is not a directory", plugin, key, path)
		}
		return "", fmt.Errorf("plugin %s grant %s: %s cannot be read: %v", plugin, key, path, err)
	}
	if !utf8.ValidString(real) {
		return "", fmt.Errorf("plugin %s grant %s: the real path is not UTF-8", plugin, key)
	}
	info, err := os.Stat(real)
	if err != nil {
		return "", err
	}
	if !info.IsDir() {
		return "", fmt.Errorf("plugin %s grant %s: %s is not a directory", plugin, key, path)
	}
	grantable, err := grantableFolder(real, configDir, home)
	if err != nil {
		return "", err
	}
	if !grantable {
		return "", fmt.Errorf("plugin %s grant %s: %s is not grantable", plugin, key, path)
	}
	return real, nil
}

// CheckGrantValueLength refuses a folder value of a grant that is longer than maxGrantValueLength characters, Unicode scalar
// values (docs/spec/sidecars.md#requests).
func CheckGrantValueLength(plugin, key, text string) error {
	if utf8.RuneCountInString(text) > maxGrantValueLength {
		return fmt.Errorf("plugin %s grant %s: folder value is longer than %d characters", plugin, key, maxGrantValueLength)
	}
	return nil
}

// jsonTypeName names the JSON type of a decoded setting value, which a refusal shows in place of the value.
func jsonTypeName(value any) string {
	switch value.(type) {
	case bool:
		return "boolean"
	case float64, json.Number:
		return "number"
	case []any:
		return "array"
	case map[string]any:
		return "object"
	case nil:
		return "null"
	}
	return "unknown"
}

// grantableFolder reports whether the real path of a granted folder is outside the folders that the host keeps: the root of a
// file system, the home folder itself, and the configuration folder with the plugin data folders inside it. A folder inside the
// home folder is grantable, as the default value of a folder setting is a folder of the home folder. A root is a real path that
// is its own parent folder: / on macOS and Linux, and on Windows the root of a volume that a letter or a GUID names or of a UNC
// share (docs/spec/sidecars.md#requests).
func grantableFolder(real, configDir, home string) (bool, error) {
	realHome, err := filepath.EvalSymlinks(home)
	if err != nil {
		return false, err
	}
	realConfig, err := filepath.EvalSymlinks(configDir)
	if err != nil {
		return false, err
	}
	if filepath.Dir(real) == real || real == realHome {
		return false, nil
	}
	return real != realConfig && !strings.HasPrefix(real, realConfig+string(filepath.Separator)), nil
}

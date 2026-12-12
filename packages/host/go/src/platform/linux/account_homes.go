//go:build linux

package linux

import (
	"errors"
	"os"
	"path/filepath"

	"golang.org/x/sys/unix"
)

// UserDataFolder is the folder of the user data of the XDG Base Directory Specification: an absolute XDG_DATA_HOME, and
// ~/.local/share when it is missing, empty or relative (docs/spec/plugins.md#account-homes). The standard library has no data
// folder of the user, so the folder is named here.
func (implementation) UserDataFolder() (string, error) {
	if folder := os.Getenv("XDG_DATA_HOME"); filepath.IsAbs(folder) {
		return folder, nil
	}
	// default: the specification ignores an XDG_DATA_HOME that is missing, empty or relative.
	home, err := os.UserHomeDir()
	if err != nil {
		return "", err
	}
	return filepath.Join(home, ".local", "share"), nil
}

// OtherVolume reports whether err is the refusal of a rename whose target is on another volume, EXDEV.
func (implementation) OtherVolume(err error) bool {
	return errors.Is(err, unix.EXDEV)
}

//go:build darwin

package darwin

import (
	"errors"
	"os"
	"path/filepath"

	"golang.org/x/sys/unix"
)

// UserDataFolder is ~/Library/Application Support, the folder that macOS names for the data that applications keep for the user
// (docs/spec/plugins.md#account-homes). The standard library has no data folder of the user, so the folder is named here.
func (implementation) UserDataFolder() (string, error) {
	home, err := os.UserHomeDir()
	if err != nil {
		return "", err
	}
	return filepath.Join(home, "Library", "Application Support"), nil
}

// OtherVolume reports whether err is the refusal of a rename whose target is on another volume, EXDEV.
func (implementation) OtherVolume(err error) bool {
	return errors.Is(err, unix.EXDEV)
}

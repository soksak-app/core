//go:build windows

package windows

import (
	"errors"
	"os"
	"path/filepath"

	sys "golang.org/x/sys/windows"
)

// UserDataFolder is %APPDATA%, the roaming application data folder that Windows names for the data that applications keep for the
// user (docs/spec/plugins.md#account-homes). The standard library has no data folder of the user, so the folder is named here.
func (implementation) UserDataFolder() (string, error) {
	folder := os.Getenv("APPDATA")
	if !filepath.IsAbs(folder) {
		return "", errors.New("the user data folder: %APPDATA% is not an absolute path")
	}
	return folder, nil
}

// OtherVolume reports whether err is the refusal of a rename whose target is on another volume, ERROR_NOT_SAME_DEVICE.
func (implementation) OtherVolume(err error) bool {
	return errors.Is(err, sys.ERROR_NOT_SAME_DEVICE)
}

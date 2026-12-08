//go:build !windows

package platform

import (
	"fmt"
	"os"
)

// PrivateFile fails unless the file at path is private to the user of the process as the host creates its private files: mode
// 0600 on macOS and Linux (docs/spec/logging.md#files).
func PrivateFile(path string) error {
	info, err := os.Stat(path)
	if err != nil {
		return err
	}
	if mode := info.Mode().Perm(); mode != 0o600 {
		return fmt.Errorf("%s has mode %o, not 0600", path, mode)
	}
	return nil
}

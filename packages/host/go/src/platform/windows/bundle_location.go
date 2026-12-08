//go:build windows

package windows

// The location of the application folder that the person keeps (docs/spec/installation.md#application-update). Windows has no App
// Translocation, so the original path of an application folder is the folder itself, as on Linux.

import (
	"errors"
	"fmt"
	"io/fs"
	"os"
)

// BundleOriginalPath returns the application folder at path, which is the folder that the person keeps. A folder whose status
// cannot be read is the error `stat <path>: <reason>`.
func (implementation) BundleOriginalPath(path string) (string, error) {
	if _, err := os.Stat(path); err != nil {
		var failure *fs.PathError
		if errors.As(err, &failure) {
			err = failure.Err
		}
		return "", fmt.Errorf("stat %s: %w", path, err)
	}
	return path, nil
}

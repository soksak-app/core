//go:build linux

package linux

// The location of the application folder that the person keeps, read by the native library (host_api_bundle_location.h). Linux
// has no App Translocation, so the library answers the folder itself.

import (
	"errors"
	"fmt"
)

var hostBundleOriginalPath func(bundle string, failure **byte) *byte

func init() { bind("hostBundleOriginalPath", &hostBundleOriginalPath) }

// BundleOriginalPath returns the application folder at path, which is the folder that the person keeps.
func (implementation) BundleOriginalPath(path string) (string, error) {
	if err := ensureNative(); err != nil {
		return "", fmt.Errorf("bundle original path: %w", err)
	}
	if err := withoutNul("bundle original path", path); err != nil {
		return "", err
	}
	var failure *byte
	original := hostBundleOriginalPath(path, &failure)
	if original == nil {
		return "", errors.New(ownedText(failure))
	}
	return ownedText(original), nil
}

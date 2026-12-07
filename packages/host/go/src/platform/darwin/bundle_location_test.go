//go:build darwin

package darwin

import (
	"path/filepath"
	"strings"
	"testing"
)

// A folder that macOS does not run from a copy of App Translocation is its own original path.
// contract: platform.darwin.bundle-location-of-an-untranslocated-folder-is-the-folder
func TestTheOriginalPathOfAnUntranslocatedFolderIsTheFolder(t *testing.T) {
	folder := t.TempDir()
	if original, err := (implementation{}).BundleOriginalPath(folder); err != nil || original != folder {
		t.Fatalf("the original path of %s is %q, %v, want the folder", folder, original, err)
	}
}

// The translocation of a folder that does not exist cannot be read, so its original path is an error of the Security call.
// contract: platform.darwin.bundle-location-of-a-missing-folder-fails
func TestTheOriginalPathOfAMissingFolderIsAnError(t *testing.T) {
	missing := filepath.Join(t.TempDir(), "missing")
	if original, err := (implementation{}).BundleOriginalPath(missing); err == nil || !strings.HasPrefix(err.Error(), "SecTranslocateIsTranslocatedURL: ") {
		t.Fatalf("the original path of a missing folder is %q, %v, want an error of SecTranslocateIsTranslocatedURL", original, err)
	}
}

// A path with a NUL byte cannot reach the library and is refused.
// contract: platform.darwin.bundle-location-refuses-a-nul
func TestAPathWithANulByteIsRefused(t *testing.T) {
	if original, err := (implementation{}).BundleOriginalPath("/folder\x00name"); err == nil {
		t.Fatalf("a path with a NUL byte was accepted with the original path %q", original)
	}
}

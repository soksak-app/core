//go:build linux

package linux

import (
	"path/filepath"
	"strings"
	"testing"
)

// Linux has no App Translocation, so the original path of an application folder is the folder itself.
// contract: platform.linux.bundle-location-of-a-folder-is-the-folder
func TestTheOriginalPathOfAnApplicationFolderIsTheFolder(t *testing.T) {
	folder := t.TempDir()
	original, err := implementation{}.BundleOriginalPath(folder)
	if err != nil {
		t.Fatal(err)
	}
	if original != folder {
		t.Fatalf("the original path of %s is %s, want the folder", folder, original)
	}
}

// A folder that does not exist is an error of the library that names the path.
// contract: platform.linux.bundle-location-of-a-missing-folder-names-it
func TestTheOriginalPathOfAMissingFolderIsAnErrorThatNamesIt(t *testing.T) {
	missing := filepath.Join(t.TempDir(), "missing")
	_, err := implementation{}.BundleOriginalPath(missing)
	if err == nil || !strings.Contains(err.Error(), "stat "+missing) {
		t.Fatalf("the original path of a missing folder gave the error %v, want one that names stat %s", err, missing)
	}
}

// A path with a NUL byte cannot reach the library and is refused.
// contract: platform.linux.bundle-location-refuses-a-nul
func TestAPathWithANulByteIsRefused(t *testing.T) {
	if _, err := (implementation{}).BundleOriginalPath("/folder\x00name"); err == nil {
		t.Fatal("a path with a NUL byte was accepted")
	}
}

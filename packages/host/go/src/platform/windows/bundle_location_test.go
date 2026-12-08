//go:build windows

package windows

import (
	"path/filepath"
	"strings"
	"testing"
)

// Windows has no App Translocation, so the original path of an application folder is the folder itself.
// contract: platform.windows.bundle-location-of-a-folder-is-the-folder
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

// A folder that does not exist is the error of its status read, which names the path.
// contract: platform.windows.bundle-location-of-a-missing-folder-names-it
func TestTheOriginalPathOfAMissingFolderIsAnErrorThatNamesIt(t *testing.T) {
	missing := filepath.Join(t.TempDir(), "missing")
	_, err := implementation{}.BundleOriginalPath(missing)
	if err == nil || !strings.HasPrefix(err.Error(), "stat "+missing+": ") {
		t.Fatalf("the original path of a missing folder gave the error %v, want one that begins with stat %s", err, missing)
	}
}

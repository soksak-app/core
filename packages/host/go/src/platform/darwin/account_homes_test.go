//go:build darwin

package darwin

import (
	"os"
	"path/filepath"
	"testing"

	"golang.org/x/sys/unix"
)

// contract: account.home.shared-root-of-the-system
// The data folder of the user on macOS is Library/Application Support of the home folder.
func TestTheUserDataFolderIsApplicationSupportOfTheHome(t *testing.T) {
	home := t.TempDir()
	t.Setenv("HOME", home)
	folder, err := (implementation{}).UserDataFolder()
	if err != nil || folder != filepath.Join(home, "Library", "Application Support") {
		t.Fatalf("the user data folder is %q, %v", folder, err)
	}
}

// contract: account.home.copies-to-another-volume
// A rename to another volume is the one refusal that OtherVolume names.
func TestOtherVolumeNamesTheRefusalOfARenameToAnotherVolume(t *testing.T) {
	if !(implementation{}).OtherVolume(&os.LinkError{Op: "rename", Old: "a", New: "b", Err: unix.EXDEV}) {
		t.Fatal("a rename to another volume is not named")
	}
	if (implementation{}).OtherVolume(&os.LinkError{Op: "rename", Old: "a", New: "b", Err: unix.ENOENT}) {
		t.Fatal("a missing source is named as another volume")
	}
}

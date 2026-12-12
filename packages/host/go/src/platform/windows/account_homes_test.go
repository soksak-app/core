//go:build windows

package windows

import (
	"os"
	"testing"

	sys "golang.org/x/sys/windows"
)

// contract: account.home.shared-root-of-the-system
// The data folder of the user on Windows is %APPDATA%, and an APPDATA that is not absolute is refused.
func TestTheUserDataFolderIsAppData(t *testing.T) {
	data := t.TempDir()
	t.Setenv("APPDATA", data)
	if folder, err := (implementation{}).UserDataFolder(); err != nil || folder != data {
		t.Fatalf("the user data folder is %q, %v", folder, err)
	}
	t.Setenv("APPDATA", "")
	if _, err := (implementation{}).UserDataFolder(); err == nil || err.Error() != "the user data folder: %APPDATA% is not an absolute path" {
		t.Fatalf("an empty APPDATA answered %v", err)
	}
}

// contract: account.home.copies-to-another-volume
// A rename to another volume is the one refusal that OtherVolume names.
func TestOtherVolumeNamesTheRefusalOfARenameToAnotherVolume(t *testing.T) {
	if !(implementation{}).OtherVolume(&os.LinkError{Op: "rename", Old: "a", New: "b", Err: sys.ERROR_NOT_SAME_DEVICE}) {
		t.Fatal("a rename to another volume is not named")
	}
	if (implementation{}).OtherVolume(&os.LinkError{Op: "rename", Old: "a", New: "b", Err: sys.ERROR_FILE_NOT_FOUND}) {
		t.Fatal("a missing source is named as another volume")
	}
}

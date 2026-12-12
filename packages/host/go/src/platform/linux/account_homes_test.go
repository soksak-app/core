//go:build linux

package linux

import (
	"os"
	"path/filepath"
	"testing"

	"golang.org/x/sys/unix"
)

// contract: account.home.shared-root-of-the-system
// The data folder of the user on Linux is an absolute XDG_DATA_HOME, and .local/share of the home folder otherwise.
func TestTheUserDataFolderIsXDGDataHomeOrLocalShare(t *testing.T) {
	home := t.TempDir()
	t.Setenv("HOME", home)
	data := filepath.Join(t.TempDir(), "data")
	for _, test := range []struct{ value, want string }{
		{data, data},
		{"", filepath.Join(home, ".local", "share")},
		{"relative/data", filepath.Join(home, ".local", "share")},
	} {
		t.Setenv("XDG_DATA_HOME", test.value)
		folder, err := (implementation{}).UserDataFolder()
		if err != nil || folder != test.want {
			t.Fatalf("XDG_DATA_HOME %q gives %q, %v; want %q", test.value, folder, err, test.want)
		}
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

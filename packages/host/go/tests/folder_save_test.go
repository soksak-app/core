// The folder save (docs/spec/native-host.md): the suggested name of the save panel is one path element, and a name that is not one
// is refused before the panel shows.
package host_test

import (
	"testing"

	host "github.com/soksak-app/core/packages/host/go/src"
)

// contract: native-host.folder-save.refuses-a-name-that-is-not-a-path-element
func TestAFolderSaveNameThatIsNotAPathElementIsRefused(t *testing.T) {
	for _, name := range []string{"", ".", "..", "a/b", `a\b`, "a\x00b"} {
		err := host.FolderSaveName(name)
		want := "folder save: name " + name + " is not a file name"
		if err == nil || err.Error() != want {
			t.Fatalf("FolderSaveName(%q) error %v; want %q", name, err, want)
		}
	}
	if err := host.FolderSaveName("new-project"); err != nil {
		t.Fatalf("FolderSaveName(new-project) = %v", err)
	}
}

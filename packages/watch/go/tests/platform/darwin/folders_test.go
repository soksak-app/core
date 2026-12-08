//go:build darwin

package darwin

// Checks the read of the folders of a recursive watch on macOS (src/platform/darwin/folders.go).

import (
	"errors"
	"io/fs"
	"os"
	"path/filepath"
	"slices"
	"testing"

	"github.com/soksak-app/core/packages/watch/go/src/platform"
	// The layer of the system registers itself in the init of its package.
	_ "github.com/soksak-app/core/packages/watch/go/src/platform/darwin"
)

// The platform reads a folder with os.ReadDir and answers the names of the folders in it: no file, no a symbolic link to a folder, and
// neither . nor ..; a folder that does not exist is an error of a missing file.
// contract: platform.darwin.watch.folders-of-a-folder-are-its-folders
func TestFoldersAnswersTheFoldersOfAFolder(t *testing.T) {
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	path := t.TempDir()
	for _, name := range []string{"a", "b"} {
		if err := os.Mkdir(filepath.Join(path, name), 0o700); err != nil {
			t.Fatal(err)
		}
	}
	if err := os.WriteFile(filepath.Join(path, "c.txt"), []byte("c"), 0o600); err != nil {
		t.Fatal(err)
	}
	if err := os.Symlink(filepath.Join(path, "a"), filepath.Join(path, "link")); err != nil {
		t.Fatal(err)
	}
	names, err := system.Folders(path)
	if err != nil {
		t.Fatal(err)
	}
	slices.Sort(names)
	if want := []string{"a", "b"}; !slices.Equal(names, want) {
		t.Fatalf("the folders of the folder are %q, want %q", names, want)
	}
	if names, err := system.Folders(filepath.Join(path, "a")); err != nil || len(names) != 0 {
		t.Fatalf("the folders of an empty folder are %q with the error %v, want none", names, err)
	}
	if _, err := system.Folders(filepath.Join(path, "missing")); !errors.Is(err, fs.ErrNotExist) {
		t.Fatalf("the read of a missing folder answered %v, want an error of a missing file", err)
	}
}

package sok

import (
	"os"
	"path/filepath"
	"testing"

	"github.com/soksak-app/core/packages/sok/go/src/platform"
)

// contract: cli.path-search.program-file-names
func TestThePathSearchFindsTheProgramUnderItsFileNames(t *testing.T) {
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	names, err := system.ProgramFileNames("sok")
	if err != nil {
		t.Fatal(err)
	}
	if len(names) == 0 {
		t.Fatal("the program sok has no file name")
	}
	// The last file name of the search order is found only after the others are missing: sok on Unix, sok.cmd on Windows.
	empty, folder := t.TempDir(), t.TempDir()
	file := filepath.Join(folder, names[len(names)-1])
	if err := os.WriteFile(file, nil, 0o755); err != nil {
		t.Fatal(err)
	}
	want, err := filepath.EvalSymlinks(file)
	if err != nil {
		t.Fatal(err)
	}
	found, err := findOnPath(empty+string(os.PathListSeparator)+folder, "sok")
	if err != nil || found != want {
		t.Fatalf("found %q, error %v, want %q", found, err, want)
	}
	if found, err := findOnPath(empty, "sok"); err != nil || found != "" {
		t.Fatalf("a PATH without the program found %q, error %v", found, err)
	}
}

//go:build windows

package windows

// Checks the judgement of a read-only volume on Windows (docs/spec/cli.md#mcp-registration). A user without administrator rights
// cannot mount a read-only volume on Windows, so the refusal is checked with the Windows platform whose query of the flags of a
// volume answers FILE_READ_ONLY_VOLUME for the folder of the test, and the acceptance with the real query of a writable volume.

import (
	"os"
	"path/filepath"
	"testing"

	sok "github.com/soksak-app/core/packages/sok/go/src"
	"github.com/soksak-app/core/packages/sok/go/src/platform"
	sys "golang.org/x/sys/windows"
)

// readOnlyFolder is the name of the folder whose volume the query of the test answers as read-only.
const readOnlyFolder = "read-only-volume"

// markedReadOnly answers the flags of the volume of path: FILE_READ_ONLY_VOLUME for a path in a folder named readOnlyFolder, and the
// flags that the system answers for any other path.
func markedReadOnly(path string) (uint32, error) {
	if filepath.Base(filepath.Dir(path)) == readOnlyFolder {
		return sys.FILE_READ_ONLY_VOLUME, nil
	}
	return systemVolumeFlags(path)
}

// A sok on a volume whose flags hold FILE_READ_ONLY_VOLUME is refused with the text of every system, and a sok on the writable volume
// of the temporary folder is accepted through the real query of the system.
// contract: cli.setup.refuses-a-read-only-volume
func TestRefusesASokOnAReadOnlyVolume(t *testing.T) {
	root := t.TempDir()
	folder := filepath.Join(root, readOnlyFolder)
	if err := os.Mkdir(folder, 0o755); err != nil {
		t.Fatal(err)
	}
	readOnly, writable := filepath.Join(folder, "sok.exe"), filepath.Join(root, "sok.exe")
	for _, path := range []string{readOnly, writable} {
		if err := os.WriteFile(path, nil, 0o755); err != nil {
			t.Fatal(err)
		}
	}
	previous, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	platform.Register(windows{volumeFlags: markedReadOnly})
	want := readOnly + " is on a read-only volume; move the application to a folder such as /Applications and start it again"
	if err := sok.RequireWritableVolume(readOnly); err == nil || err.Error() != want {
		t.Errorf("read-only volume: %v, want %q", err, want)
	}
	if err := sok.RequireWritableVolume(writable); err != nil {
		t.Errorf("writable volume of the test platform: %v", err)
	}
	platform.Register(previous)
	if err := sok.RequireWritableVolume(writable); err != nil {
		t.Errorf("writable volume: %v", err)
	}
}

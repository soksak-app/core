//go:build windows

package windows

import (
	"os"
	"path/filepath"
	"testing"

	sok "github.com/soksak-app/core/packages/sok/go/src"
	sys "golang.org/x/sys/windows"
)

// The judgement with which sok mcp install refuses the registered sok. Windows has no read-only volume on every system, so the
// volume query of the platform answers the flags of the volume of the sok with FILE_READ_ONLY_VOLUME, the flag of a volume that is
// mounted read-only; the real query accepts the volume of the temporary folder of the test.
// contract: cli.setup.refuses-a-read-only-volume
func TestSetupRefusesASokOnAReadOnlyVolume(t *testing.T) {
	executable := filepath.Join(t.TempDir(), "sok.exe")
	if err := os.WriteFile(executable, nil, 0o755); err != nil {
		t.Fatal(err)
	}
	if err := sok.RequireWritableVolume(executable); err != nil {
		t.Fatalf("writable volume: %v", err)
	}
	saved := volumeInformation
	t.Cleanup(func() { volumeInformation = saved })
	volumeInformation = func(root *uint16, name *uint16, nameSize uint32, serial *uint32, length *uint32, flags *uint32,
		system *uint16, systemSize uint32) error {
		if err := saved(root, name, nameSize, serial, length, flags, system, systemSize); err != nil {
			return err
		}
		*flags |= sys.FILE_READ_ONLY_VOLUME
		return nil
	}
	want := executable + " is on a read-only volume; move the application to a folder such as /Applications and start it again"
	if err := sok.RequireWritableVolume(executable); err == nil || err.Error() != want {
		t.Fatalf("read-only volume: %v, want %q", err, want)
	}
}

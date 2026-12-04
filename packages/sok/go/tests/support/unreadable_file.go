package support

// A file that the reader of a test cannot read, for the tests of a read that fails. The mode 000 stops a user that the permissions of
// a file bind. A user that overrides them, such as uid 0 with CAP_DAC_OVERRIDE or CAP_DAC_READ_SEARCH, reads any file, so for that
// user the reader runs through `setpriv --bounding-set -dac_override,-dac_read_search`, which starts the reader without those
// capabilities, and the mode stops it as the owner of the file. A user that overrides the permissions and has no setpriv fails with
// that requirement.

import (
	"errors"
	"fmt"
	"io/fs"
	"os"
	"os/exec"
)

// LockFile gives file the mode 000 and returns the command that starts program as a reader whom the mode stops: program itself when
// the mode stops this process, which a read of the file tells, and otherwise program through setpriv.
func LockFile(file, program string) (*exec.Cmd, error) {
	if err := os.Chmod(file, 0o000); err != nil {
		return nil, err
	}
	opened, err := os.Open(file)
	if errors.Is(err, fs.ErrPermission) {
		// The permissions of the file bind this user, so the mode stops every reader that this process starts.
		return exec.Command(program), nil
	}
	if err != nil {
		return nil, fmt.Errorf("probe the read of %s: %w", file, err)
	}
	if err := opened.Close(); err != nil {
		return nil, err
	}
	setpriv, err := exec.LookPath("setpriv")
	if err != nil {
		return nil, fmt.Errorf("the user %d overrides the permissions of %s, and the test needs a user that the permissions bind or the "+
			"command setpriv, which starts a reader without that right: %w", os.Geteuid(), file, err)
	}
	return exec.Command(setpriv, "--bounding-set", "-dac_override,-dac_read_search", program), nil
}

// UnlockFile gives file the mode 0600 again, so the folder of the test can be removed.
func UnlockFile(file string) error {
	return os.Chmod(file, 0o600)
}

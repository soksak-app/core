package support

// A file that a process of a test cannot read and a folder in which it cannot write, for the tests of an access that fails. The mode
// 000 of a file and the mode 0555 of a folder stop a user that the permissions bind. A user that overrides them, such as uid 0 with
// CAP_DAC_OVERRIDE or CAP_DAC_READ_SEARCH, reads and writes any file, so for that user the process runs through
// `setpriv --bounding-set -dac_override,-dac_read_search`, which starts the process without those capabilities, and the mode stops
// it as the owner of the file or the folder. A user that overrides the permissions and has no setpriv fails with that requirement.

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
	return withoutOverride(file, program)
}

// UnlockFile gives file the mode 0600 again, so the folder of the test can be removed.
func UnlockFile(file string) error {
	return os.Chmod(file, 0o600)
}

// LockFolders gives each folder the mode 0555 and returns the command that starts program as a writer whom the mode stops: program
// itself when the mode stops this process, which a file created in the first folder tells, and otherwise program through setpriv.
func LockFolders(program string, folders ...string) (*exec.Cmd, error) {
	if len(folders) == 0 {
		return nil, errors.New("LockFolders needs at least one folder")
	}
	for _, folder := range folders {
		if err := os.Chmod(folder, 0o555); err != nil {
			return nil, err
		}
	}
	probe, err := os.CreateTemp(folders[0], ".probe")
	if errors.Is(err, fs.ErrPermission) {
		// The permissions of the folder bind this user, so the mode stops every writer that this process starts.
		return exec.Command(program), nil
	}
	if err != nil {
		return nil, fmt.Errorf("probe the write in %s: %w", folders[0], err)
	}
	if err := errors.Join(probe.Close(), os.Remove(probe.Name())); err != nil {
		return nil, err
	}
	return withoutOverride(folders[0], program)
}

// UnlockFolder gives folder the mode 0755 again, so the folder of the test can be removed.
func UnlockFolder(folder string) error {
	return os.Chmod(folder, 0o755)
}

// setpriv is the setpriv that PATH of the test process finds at its start, and setprivErr the failure to find it. A test may change
// PATH for the sok that it runs, so the search does not use the PATH of the test.
var setpriv, setprivErr = exec.LookPath("setpriv")

// withoutOverride returns the command that starts program through setpriv without CAP_DAC_OVERRIDE and CAP_DAC_READ_SEARCH, for a
// user that overrides the permissions of path.
func withoutOverride(path, program string) (*exec.Cmd, error) {
	if setprivErr != nil {
		return nil, fmt.Errorf("the user %d overrides the permissions of %s, and the test needs a user that the permissions bind or the "+
			"command setpriv, which starts a process without that right: %w", os.Geteuid(), path, setprivErr)
	}
	return exec.Command(setpriv, "--bounding-set", "-dac_override,-dac_read_search", program), nil
}

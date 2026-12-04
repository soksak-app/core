package support

// A file that the reader of a test cannot read, for the tests of a read that fails. The operating system of the tests
// (support/platform) makes the file unreadable: the mode 000 on macOS and Linux, and on Windows an access list that denies the
// user of the process the read of the data and gives no other user any access. The mode 000 stops a user that the
// permissions of a file bind. A user that overrides them, such as uid 0 with CAP_DAC_OVERRIDE or CAP_DAC_READ_SEARCH, reads any
// file, so for that user the reader runs through `setpriv --bounding-set -dac_override,-dac_read_search`, which starts the reader
// without those capabilities, and the mode stops it as the owner of the file. A user that overrides the permissions and has no
// setpriv fails with that requirement. The entry that denies the read on Windows binds the user of the process, so a reader
// there is always the program itself.

import (
	"errors"
	"fmt"
	"io/fs"
	"os"
	"os/exec"
	"strings"
	"testing"
	"unicode"
	"unicode/utf8"

	"github.com/soksak-app/core/packages/sok/go/tests/support/platform"
	// The support registers the implementation of the operating system that runs the tests.
	_ "github.com/soksak-app/core/packages/sok/go/tests/support/platform/darwin"
	_ "github.com/soksak-app/core/packages/sok/go/tests/support/platform/linux"
	_ "github.com/soksak-app/core/packages/sok/go/tests/support/platform/windows"
)

// LockFile makes file unreadable and returns the command that starts program as a reader whom the file refuses: program itself
// when the file refuses this process, which a read of the file tells, and otherwise program through setpriv.
func LockFile(file, program string) (*exec.Cmd, error) {
	system, err := platform.Current()
	if err != nil {
		return nil, err
	}
	if err := system.MakeUnreadable(file); err != nil {
		return nil, err
	}
	opened, err := os.Open(file)
	if errors.Is(err, fs.ErrPermission) {
		// The permissions of the file bind this user, so they stop every reader that this process starts.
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

// UnlockFile gives file the private access of its user again, so the folder of the test can be removed.
func UnlockFile(file string) error {
	system, err := platform.Current()
	if err != nil {
		return err
	}
	return system.MakeReadable(file)
}

// SokEnvironment is the whole environment of a sok that a test starts with the home folder home, the variables that the sok needs
// on this system to find its folders in home and to start.
func SokEnvironment(home string) ([]string, error) {
	system, err := platform.Current()
	if err != nil {
		return nil, err
	}
	return system.SokEnvironment(home)
}

// SetSokEnvironment sets in the process of the test, until the test ends, the variables of SokEnvironment(home), so a sok that
// runs in the test process finds its folders in home and writes nothing outside the folders of the test.
func SetSokEnvironment(t testing.TB, home string) {
	t.Helper()
	env, err := SokEnvironment(home)
	if err != nil {
		t.Fatal(err)
	}
	for _, variable := range env {
		name, value, _ := strings.Cut(variable, "=")
		t.Setenv(name, value)
	}
}

// DeniedReadReason is the reason that the sok gives for a read that the file refuses: the text of the error of the system with
// a lowercase first letter, as a file error of the sok writes its reason (contract
// cli.file.errors-name-the-path-and-the-reason).
func DeniedReadReason() (string, error) {
	system, err := platform.Current()
	if err != nil {
		return "", err
	}
	text := system.DeniedRead().Error()
	first, size := utf8.DecodeRuneInString(text)
	return string(unicode.ToLower(first)) + text[size:], nil
}

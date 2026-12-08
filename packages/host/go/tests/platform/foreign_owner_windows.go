package platform

import (
	"errors"
	"fmt"
	"os/exec"
	"time"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	sys "golang.org/x/sys/windows"
)

// systemProcess is the process identifier of the System process of Windows, which the account LocalSystem runs from the start of the
// system.
const systemProcess = 4

// ForeignOwnerDirectory fails: the owner check of the endpoint socket directory is not implemented on Windows.
func ForeignOwnerDirectory(string) (string, error) {
	return "", errors.New("the directory of another user is not implemented on windows")
}

// ProcessOfAnotherUser gives a live process of another user than the user of the test: the System process (pid 4), which the account
// LocalSystem runs from the start of the system, so the test gets no command to end. The process is read from the process table through
// the platform interface of the host, which lists the processes of every account, and it started before this call, so only its account
// tells it from a publisher of an endpoint. A test that LocalSystem runs fails, as the System process is then a process of its user.
func ProcessOfAnotherUser() (int, *exec.Cmd, error) {
	user, err := sys.GetCurrentProcessToken().GetTokenUser()
	if err != nil {
		return 0, nil, fmt.Errorf("process of another user: the user of the test: %w", err)
	}
	if user.User.Sid.IsWellKnown(sys.WinLocalSystemSid) {
		return 0, nil, errors.New("process of another user: the test runs as LocalSystem, the account of the System process")
	}
	system, err := platform.Current()
	if err != nil {
		return 0, nil, err
	}
	entry, found, err := system.ProcessEntry(systemProcess)
	if err != nil {
		return 0, nil, fmt.Errorf("process of another user: %w", err)
	}
	if !found {
		return 0, nil, fmt.Errorf("process of another user: the process table lists no System process (pid %d)", systemProcess)
	}
	if now := time.Now().UnixMilli(); entry.Started > now {
		return 0, nil, fmt.Errorf("process of another user: the System process (pid %d) started at %d ms, after now (%d ms)", systemProcess, entry.Started, now)
	}
	return systemProcess, nil, nil
}

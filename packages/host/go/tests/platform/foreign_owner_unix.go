//go:build !windows

package platform

import (
	"fmt"
	"os"
	"os/exec"
	"os/user"
	"path/filepath"
	"strconv"
	"syscall"
)

// ForeignOwnerDirectory answers a directory of another user than the test, inside parent. A test that runs as root gives a new
// directory to the user nobody; any other user gets /usr, which root owns.
func ForeignOwnerDirectory(parent string) (string, error) {
	if os.Geteuid() != 0 {
		return "/usr", nil
	}
	nobody, err := user.Lookup("nobody")
	if err != nil {
		return "", fmt.Errorf("find the user nobody: %w", err)
	}
	uid, err := strconv.Atoi(nobody.Uid)
	if err != nil {
		return "", fmt.Errorf("the uid %q of nobody: %w", nobody.Uid, err)
	}
	gid, err := strconv.Atoi(nobody.Gid)
	if err != nil {
		return "", fmt.Errorf("the gid %q of nobody: %w", nobody.Gid, err)
	}
	directory := filepath.Join(parent, "foreign")
	if err := os.Mkdir(directory, 0700); err != nil {
		return "", err
	}
	if err := os.Chown(directory, uid, gid); err != nil {
		return "", fmt.Errorf("give %s to nobody: %w", directory, err)
	}
	return directory, nil
}

// ProcessOfAnotherUser gives a live process of another user than the effective user of the test. A test that root does not run takes
// process 1, the first process of the system, which root runs, and gets no command; a test that root runs starts sleep as the user
// nobody (65534) and gets its command, which the test ends.
func ProcessOfAnotherUser() (int, *exec.Cmd, error) {
	if os.Geteuid() != 0 {
		return 1, nil, nil
	}
	command := exec.Command("sleep", "30")
	command.SysProcAttr = &syscall.SysProcAttr{Credential: &syscall.Credential{Uid: 65534, Gid: 65534}}
	if err := command.Start(); err != nil {
		return 0, nil, fmt.Errorf("process of another user: %w", err)
	}
	return command.Process.Pid, command, nil
}

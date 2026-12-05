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

// RunAsNobody makes command start as the user nobody (65534), so a test that runs as root has a process of another user.
func RunAsNobody(command *exec.Cmd) error {
	command.SysProcAttr = &syscall.SysProcAttr{Credential: &syscall.Credential{Uid: 65534, Gid: 65534}}
	return nil
}

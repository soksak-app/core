//go:build darwin

package darwin

import (
	"net"
	"os"
	"os/exec"
	"path/filepath"
	"syscall"

	"github.com/soksak-app/core/packages/sok/go/tests/support/platform"
)

type darwin struct{}

func init() { platform.Register(darwin{}) }

// MakeUnreadable gives the file at path the mode 000.
func (darwin) MakeUnreadable(path string) error { return os.Chmod(path, 0o000) }

// MakeReadable gives the file at path the mode 0600.
func (darwin) MakeReadable(path string) error { return os.Chmod(path, 0o600) }

// MakeUnwritable gives the folder at path the mode 0555.
func (darwin) MakeUnwritable(path string) error { return os.Chmod(path, 0o555) }

// MakeWritable gives the folder at path the mode 0755.
func (darwin) MakeWritable(path string) error { return os.Chmod(path, 0o755) }

// DeniedRead is EACCES.
func (darwin) DeniedRead() error { return syscall.EACCES }

// SessionCwd is path itself.
func (darwin) SessionCwd(path string) string { return path }

// SessionFolder is folder itself.
func (darwin) SessionFolder(folder string) string { return folder }

// FolderCaseForm is the pair of the case itself.
func (darwin) FolderCaseForm() string { return "" }

// HookCaseForm is the file itself, whose command and install bytes are those of macOS and Linux.
func (darwin) HookCaseForm() string { return "" }

// HookCommand is /bin/sh -c with the command of the entry, as Claude Code and Codex run a hook on this system, with an empty
// environment: sh finds a program on PATH by its name alone.
func (darwin) HookCommand(entry map[string]string) (*exec.Cmd, error) {
	command := exec.Command("/bin/sh", "-c", entry["command"])
	command.Env = []string{}
	return command, nil
}

// ExecutablePath is path itself.
func (darwin) ExecutablePath(path string) string { return path }

// UnixModes is nil: the system keeps the mode of a file, and a process has a umask.
func (darwin) UnixModes() error { return nil }

// ListenEndpoint listens on the Unix socket at path.
func (darwin) ListenEndpoint(path string) (net.Listener, string, error) {
	listener, err := net.Listen("unix", path)
	return listener, path, err
}

// SokEnvironment is HOME, under which the sok finds its configuration directory and the folders of the agents.
func (darwin) SokEnvironment(home string) ([]string, error) { return []string{"HOME=" + home}, nil }

// ProgramFile writes a program file named name in folder, with the mode 0700 when it is executable and 0600 otherwise, and returns
// its path.
func (darwin) ProgramFile(folder, name string, executable bool) (string, error) {
	path := filepath.Join(folder, name)
	mode := os.FileMode(0o600)
	if executable {
		mode = 0o700
	}
	if err := os.WriteFile(path, []byte("#!/bin/sh\n"), mode); err != nil {
		return "", err
	}
	return path, os.Chmod(path, mode)
}

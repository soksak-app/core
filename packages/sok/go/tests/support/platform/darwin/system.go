//go:build darwin

package darwin

import (
	"net"
	"os"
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

// AgentFixtures is nil: the system starts the scripts of sh and registers the running sok of an application.
func (darwin) AgentFixtures() error { return nil }

// HookShell is nil: the system runs /bin/sh.
func (darwin) HookShell() error { return nil }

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

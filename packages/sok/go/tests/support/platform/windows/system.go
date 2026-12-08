//go:build windows

package windows

import (
	"errors"
	"fmt"
	"net"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"syscall"

	sys "golang.org/x/sys/windows"

	sokwindows "github.com/soksak-app/core/packages/sok/go/src/platform/windows"
	"github.com/soksak-app/core/packages/sok/go/tests/support/platform"
)

type windows struct{}

func init() { platform.Register(windows{}) }

// MakeUnreadable gives the file at path a protected access list whose first entry denies the user of this process
// FILE_READ_DATA and whose second gives that user full access, so the owner can still change the list. It is the meaning of
// the mode 000 that the tests of an unreadable file use on the other systems.
func (windows) MakeUnreadable(path string) error {
	return setAccessList(path, "D:P(D;;0x1;;;%[1]s)(A;;FA;;;%[1]s)")
}

// MakeReadable gives the file at path a protected access list that gives the user of this process alone full access, the
// meaning of the mode 0600.
func (windows) MakeReadable(path string) error {
	return setAccessList(path, "D:P(A;;FA;;;%[1]s)")
}

// MakeUnwritable gives the folder at path a protected access list whose first entry denies the user of this process
// FILE_ADD_FILE and FILE_ADD_SUBDIRECTORY and whose second gives that user full access. It is the meaning of the mode 0555 of a
// folder that the tests of a write that fails use on the other systems; the read-only attribute that os.Chmod sets on Windows
// stops no file from being created in a folder.
func (windows) MakeUnwritable(path string) error {
	return setAccessList(path, "D:P(D;;0x6;;;%[1]s)(A;;FA;;;%[1]s)")
}

// MakeWritable gives the folder at path a protected access list that gives the user of this process alone full access.
func (windows) MakeWritable(path string) error {
	return setAccessList(path, "D:P(A;;FA;;;%[1]s)")
}

// ListenEndpoint listens on the named pipe whose name is path under `\\.\pipe\` with each backslash written as a slash, the one
// character that a pipe name cannot hold, through ListenPipe of the Windows platform of the sok, the listener of the host.
func (windows) ListenEndpoint(path string) (net.Listener, string, error) {
	name := `\\.\pipe\` + strings.ReplaceAll(path, `\`, "/")
	listener, err := sokwindows.ListenPipe(name)
	return listener, name, err
}

// SessionCwd is path on the volume C:, with backslashes as separators: an absolute path of Windows is a path on a volume.
func (windows) SessionCwd(path string) string { return "C:" + filepath.FromSlash(path) }

// SessionFolder writes the volume C: as C-, and each backslash is a "-" as each slash is, so the folder of a short path gets C-
// before it.
func (windows) SessionFolder(folder string) string { return "C-" + folder }

// FolderCaseForm is the member windows, the pair of the same path on the volume C:.
func (windows) FolderCaseForm() string { return "windows" }

// HookCaseForm is the member windows, which holds the entries of Claude Code and Codex on Windows and their install bytes.
func (windows) HookCaseForm() string { return "windows" }

// HookCommand is the process of the shell that the entry names: powershell.exe with -Command for the shell powershell, as Claude
// Code runs it, and cmd.exe /C with the line of commandWindows in quotes, as Codex runs it. Its environment holds the PATHEXT of the
// test process, because both shells find a program on PATH by the extensions that PATHEXT names, as in the session of an agent.
// Each shell is the program of the system, PowerShell of %SystemRoot% and the command processor of %ComSpec%, as Codex takes it,
// since the PATH of the test names no folder of the system.
func (windows) HookCommand(entry map[string]string) (*exec.Cmd, error) {
	extensions, root, processor := os.Getenv("PATHEXT"), os.Getenv("SystemRoot"), os.Getenv("ComSpec")
	if extensions == "" || root == "" || processor == "" {
		return nil, errors.New("%PATHEXT%, %SystemRoot% or %ComSpec% of the test process is not defined")
	}
	var command *exec.Cmd
	switch {
	case entry["shell"] == "powershell":
		powershell := filepath.Join(root, "System32", "WindowsPowerShell", "v1.0", "powershell.exe")
		command = exec.Command(powershell, "-NoProfile", "-NonInteractive", "-Command", entry["command"])
	case entry["commandWindows"] != "":
		command = exec.Command(processor)
		command.SysProcAttr = &syscall.SysProcAttr{CmdLine: `cmd.exe /C "` + entry["commandWindows"] + `"`}
	default:
		return nil, fmt.Errorf("the hook entry %v names no shell of windows", entry)
	}
	command.Env = []string{"PATHEXT=" + extensions}
	return command, nil
}

// ExecutablePath is path with .exe, the file that the hosts and the sok start for a path that names a program without it.
func (windows) ExecutablePath(path string) string { return path + ".exe" }

// UnixModes is the reason that the tests read no Unix mode: Windows keeps no Unix mode of a file, and a process has no umask.
func (windows) UnixModes() error {
	return errors.New("windows keeps no unix mode of a file, and a process has no umask")
}

// DeniedRead is ERROR_ACCESS_DENIED.
func (windows) DeniedRead() error { return sys.ERROR_ACCESS_DENIED }

// SokEnvironment is USERPROFILE, the home under which the sok finds the folders of the agents, AppData in home, under which it finds its
// configuration directory (docs/spec/cli.md#operating-systems), and the SystemRoot of the test process, which Windows needs to load
// the libraries of the system into a program.
func (windows) SokEnvironment(home string) ([]string, error) {
	root := os.Getenv("SystemRoot")
	if root == "" {
		return nil, errors.New("%SystemRoot% of the test process is not defined")
	}
	return []string{"USERPROFILE=" + home, "AppData=" + filepath.Join(home, "AppData", "Roaming"), "SystemRoot=" + root}, nil
}

// setAccessList sets on the file at path the protected access list of the security descriptor text, in which %[1]s names the
// user of this process.
func setAccessList(path, text string) error {
	user, err := sys.GetCurrentProcessToken().GetTokenUser()
	if err != nil {
		return fmt.Errorf("the user of this process: %w", err)
	}
	descriptor, err := sys.SecurityDescriptorFromString(fmt.Sprintf(text, user.User.Sid.String()))
	if err != nil {
		return fmt.Errorf("the security descriptor %s: %w", text, err)
	}
	dacl, _, err := descriptor.DACL()
	if err != nil {
		return fmt.Errorf("the access list of %s: %w", text, err)
	}
	information := sys.SECURITY_INFORMATION(sys.DACL_SECURITY_INFORMATION | sys.PROTECTED_DACL_SECURITY_INFORMATION)
	if err := sys.SetNamedSecurityInfo(path, sys.SE_FILE_OBJECT, information, nil, nil, dacl, nil); err != nil {
		return fmt.Errorf("set the access list of %s: %w", path, err)
	}
	return nil
}

// ProgramFile writes a program file named name in folder and returns its path: a program of Windows is a file whose extension
// PATHEXT names, so an executable file is name.exe and another file is name without an extension.
func (windows) ProgramFile(folder, name string, executable bool) (string, error) {
	if executable {
		name += ".exe"
	}
	path := filepath.Join(folder, name)
	return path, os.WriteFile(path, []byte("#!/bin/sh\n"), 0o600)
}

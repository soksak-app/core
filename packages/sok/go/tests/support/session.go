package support

// The working directory of an agent session on the operating system that runs the tests.

import "github.com/soksak-app/core/packages/sok/go/tests/support/platform"

// system is the registered test support of the operating system; a test binary without one cannot run its cases.
func system() platform.System {
	current, err := platform.Current()
	if err != nil {
		panic(err)
	}
	return current
}

// SessionCwd is the working directory of an agent session whose Unix form is path, an absolute path of this system.
func SessionCwd(path string) string { return system().SessionCwd(path) }

// SessionFolder is the encoded cwd of Claude Code for the working directory of SessionCwd whose Unix form encodes to folder.
func SessionFolder(folder string) string { return system().SessionFolder(folder) }

// AgentFixtures is nil where the tests of the agent setup run, and otherwise the reason that they do not.
func AgentFixtures() error { return system().AgentFixtures() }

// HookShell is nil where the tests run the command of the hook through /bin/sh, and otherwise the reason that they do not.
func HookShell() error { return system().HookShell() }

// ExecutablePath is the program file of a path that names a program without the extension of Windows: path, and on Windows
// path with .exe.
func ExecutablePath(path string) string { return system().ExecutablePath(path) }

// UnixModes is nil where the system keeps the Unix mode of a file and a process has a umask, and otherwise the reason.
func UnixModes() error { return system().UnixModes() }

// ProgramFile writes a program file named name in folder, executable or not for this system, and returns its path.
func ProgramFile(folder, name string, executable bool) (string, error) {
	return system().ProgramFile(folder, name, executable)
}

// FolderCaseForm is the member of a folder-name case that holds the pair of this system, or "" for the pair of the case itself.
func FolderCaseForm() string { return system().FolderCaseForm() }

package platform

import (
	"errors"
	"os"
	"syscall"
)

// EndChildProcess ends the child process pid and waits for its exit. Windows has no zombie to reap: the process object ends with
// its last handle, so the end is KillProcess and the wait is WaitProcessExit, and a process that already ended needs neither.
func EndChildProcess(pid int) error {
	return errors.Join(KillProcess(pid), WaitProcessExit(pid))
}

// StartEnded starts executable with args and the environment env, waits for its end and keeps its handle open until release:
// Windows takes the ID of an ended process again soon after its last handle closes, so the handle keeps the ID from a new process
// while the process reads as ended.
func StartEnded(executable string, args, env []string) (pid int, release func() error, err error) {
	pid, handle, err := syscall.StartProcess(executable, append([]string{executable}, args...), &syscall.ProcAttr{
		Env:   env,
		Files: []uintptr{uintptr(syscall.Stdin), uintptr(syscall.Stdout), uintptr(syscall.Stderr)},
	})
	if err != nil {
		return 0, nil, err
	}
	release = func() error { return syscall.CloseHandle(syscall.Handle(handle)) }
	if _, err := syscall.WaitForSingleObject(syscall.Handle(handle), syscall.INFINITE); err != nil {
		return 0, nil, errors.Join(err, release())
	}
	return pid, release, nil
}

// EndedByKill answers whether the ended process of state ended with the exit code 1, the code with which os.Process.Kill ends a
// process through TerminateProcess.
func EndedByKill(state *os.ProcessState) bool {
	return state.ExitCode() == 1
}

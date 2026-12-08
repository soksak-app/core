//go:build !windows

package platform

import (
	"errors"
	"fmt"
	"os"
	"syscall"
)

// EndChildProcess ends the child process pid with SIGKILL and reaps it. A process that already ended (ESRCH) needs no signal, and
// a child that another wait already reaped (ECHILD) needs no wait. A signal of the Go runtime interrupts the wait with EINTR, and
// the wait starts again.
func EndChildProcess(pid int) error {
	if err := syscall.Kill(pid, syscall.SIGKILL); err != nil && !errors.Is(err, syscall.ESRCH) {
		return fmt.Errorf("end the child process %d: %w", pid, err)
	}
	var status syscall.WaitStatus
	for {
		_, err := syscall.Wait4(pid, &status, 0, nil)
		if errors.Is(err, syscall.EINTR) {
			continue
		}
		if err != nil && !errors.Is(err, syscall.ECHILD) {
			return fmt.Errorf("wait for the child process %d: %w", pid, err)
		}
		return nil
	}
}

// StartEnded starts executable with args and the environment env and reaps it. The system hands out process IDs in increasing
// order and takes an ID again only after it has used the others, so the ID of the reaped process stays free while the test runs;
// release has nothing to give back.
func StartEnded(executable string, args, env []string) (pid int, release func() error, err error) {
	process, err := os.StartProcess(executable, append([]string{executable}, args...), &os.ProcAttr{Env: env})
	if err != nil {
		return 0, nil, err
	}
	if _, err := process.Wait(); err != nil {
		return 0, nil, err
	}
	return process.Pid, func() error { return nil }, nil
}

// EndedByKill answers whether the ended process of state ended by SIGKILL, the end that os.Process.Kill sends.
func EndedByKill(state *os.ProcessState) bool {
	status, ok := state.Sys().(syscall.WaitStatus)
	return ok && status.Signaled() && status.Signal() == syscall.SIGKILL
}

// Unreaped answers whether the ended child process is not reaped yet: the signal 0 reaches a process that exists, a zombie that
// no one reaped among them, and after the reap the process is done.
func Unreaped(process *os.Process) (bool, error) {
	switch err := process.Signal(syscall.Signal(0)); {
	case err == nil:
		return true, nil
	case errors.Is(err, os.ErrProcessDone):
		return false, nil
	default:
		return false, err
	}
}

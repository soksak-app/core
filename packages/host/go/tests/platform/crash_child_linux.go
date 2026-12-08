//go:build linux

package platform

import (
	"errors"
	"fmt"
	"os"
	"os/exec"
	"sync"
	"syscall"

	"golang.org/x/sys/unix"
)

// CrashChild is a child that a test starts to crash on purpose.
type CrashChild struct{ command *exec.Cmd }

// coreLimit serializes the starts of crash children, each of which lowers the core file size limit of this process while it starts.
var coreLimit sync.Mutex

// coreSignals are the signals whose default action ends a process with a core dump (signal(7)).
var coreSignals = map[syscall.Signal]bool{
	syscall.SIGQUIT: true, syscall.SIGILL: true, syscall.SIGTRAP: true, syscall.SIGABRT: true, syscall.SIGBUS: true,
	syscall.SIGFPE: true, syscall.SIGSEGV: true, syscall.SIGXCPU: true, syscall.SIGXFSZ: true, syscall.SIGSYS: true,
}

// SpawnCrashChild starts executable with arguments and the NAME=VALUE entry environment added to the inherited environment; its
// standard output and standard error go to output. The child starts with the core file size limit RLIMIT_CORE of 0, which the
// kernel applies to a core file and which the core dump handlers of the distributions (systemd-coredump, apport) read from the
// dump and obey (core(5)), so its crash leaves no core dump. A child inherits the resource limits of its parent at fork(2) and
// keeps them across execve(2), and os/exec runs no code of the caller in the child before execve, so the start lowers the soft
// limit of this process to 0 for the fork and restores it after the start.
func SpawnCrashChild(executable string, arguments []string, environment string, output *os.File) (*CrashChild, error) {
	command := exec.Command(executable, arguments...)
	command.Env = append(os.Environ(), environment)
	command.Stdout = output
	command.Stderr = output
	coreLimit.Lock()
	defer coreLimit.Unlock()
	var limit unix.Rlimit
	if err := unix.Getrlimit(unix.RLIMIT_CORE, &limit); err != nil {
		return nil, fmt.Errorf("read the core file size limit: %w", err)
	}
	if err := unix.Setrlimit(unix.RLIMIT_CORE, &unix.Rlimit{Cur: 0, Max: limit.Max}); err != nil {
		return nil, fmt.Errorf("lower the core file size limit: %w", err)
	}
	started := command.Start()
	if err := unix.Setrlimit(unix.RLIMIT_CORE, &limit); err != nil {
		return nil, errors.Join(started, fmt.Errorf("restore the core file size limit: %w", err))
	}
	if started != nil {
		return nil, fmt.Errorf("start the crash child %s: %w", executable, started)
	}
	return &CrashChild{command: command}, nil
}

// Wait waits for the child to end and returns its wait status and the number of crashes that ended it without a core dump: 1 when
// a signal whose default action dumps a core ended the child and the wait status reports no core dump, and 0 otherwise.
func (child *CrashChild) Wait() (syscall.WaitStatus, int, error) {
	var exit *exec.ExitError
	if err := child.command.Wait(); err != nil && !errors.As(err, &exit) {
		return 0, 0, fmt.Errorf("wait for the crash child: %w", err)
	}
	status, ok := child.command.ProcessState.Sys().(syscall.WaitStatus)
	if !ok {
		return 0, 0, fmt.Errorf("the crash child has no wait status: %T", child.command.ProcessState.Sys())
	}
	handled := 0
	if status.Signaled() && coreSignals[status.Signal()] && !status.CoreDump() {
		handled = 1
	}
	return status, handled, nil
}

// AbortSelf ends the calling process by SIGABRT, which the Go runtime raises again under the traceback mode crash, so the system
// writes a crash report of the process. It returns only the error of the signal.
func AbortSelf() error {
	return syscall.Kill(os.Getpid(), syscall.SIGABRT)
}

// EndedBySystemCrash reports whether status is the end of a Go process by the system crash of a fatal error: the signal SIGABRT,
// which the Go runtime raises under the traceback mode crash.
func EndedBySystemCrash(status syscall.WaitStatus) bool {
	return status.Signaled() && status.Signal() == syscall.SIGABRT
}

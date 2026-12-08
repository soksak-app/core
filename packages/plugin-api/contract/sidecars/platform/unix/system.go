//go:build unix

package unix

import (
	"fmt"
	"os"
	"os/signal"
	"strings"
	"syscall"
	"time"

	"soksak.local/sidecar-fixture/platform"
)

type system struct{}

func init() { platform.Register(system{}) }

// MaxExitCode is the largest exit code: the system keeps the low 8 bits of a code.
func (system) MaxExitCode() int { return 255 }

// signals are the signals that "signal NAME" sends, by name without the SIG prefix.
var signals = map[string]syscall.Signal{
	"HUP": syscall.SIGHUP, "INT": syscall.SIGINT, "QUIT": syscall.SIGQUIT, "ILL": syscall.SIGILL, "TRAP": syscall.SIGTRAP,
	"ABRT": syscall.SIGABRT, "BUS": syscall.SIGBUS, "FPE": syscall.SIGFPE, "KILL": syscall.SIGKILL, "USR1": syscall.SIGUSR1,
	"SEGV": syscall.SIGSEGV, "USR2": syscall.SIGUSR2, "PIPE": syscall.SIGPIPE, "ALRM": syscall.SIGALRM, "TERM": syscall.SIGTERM,
	"CHLD": syscall.SIGCHLD, "CONT": syscall.SIGCONT, "STOP": syscall.SIGSTOP, "TSTP": syscall.SIGTSTP, "TTIN": syscall.SIGTTIN,
	"TTOU": syscall.SIGTTOU, "URG": syscall.SIGURG, "WINCH": syscall.SIGWINCH,
}

// continuing are the signals after which the program goes on: those whose default action is not the end of the program.
var continuing = map[syscall.Signal]bool{
	syscall.SIGCHLD: true, syscall.SIGCONT: true, syscall.SIGURG: true, syscall.SIGWINCH: true, syscall.SIGSTOP: true,
	syscall.SIGTSTP: true, syscall.SIGTTIN: true, syscall.SIGTTOU: true,
}

// IgnoreTerm ignores the terminate signal.
func (system) IgnoreTerm() {
	signal.Ignore(syscall.SIGTERM)
}

// SignalSelf sends the signal name to the program. A signal that ends the program ends it before the next operation, as the
// signal that a shell sends itself does.
func (system) SignalSelf(name string, ignoringTerm bool) error {
	number, known := signals[strings.TrimPrefix(name, "SIG")]
	if !known {
		return fmt.Errorf("unknown signal %s", name)
	}
	if err := syscall.Kill(os.Getpid(), number); err != nil {
		return err
	}
	if continuing[number] || (number == syscall.SIGTERM && ignoringTerm) {
		return nil
	}
	// The signal ends the program; nothing runs after it.
	for {
		// timer bound signal delivery: the Go runtime ends the process with the default action of the signal on a thread of its own,
		// which no event of the program announces, and a blocked select would end the process first as a deadlock.
		time.Sleep(time.Hour)
	}
}

// DetachedAttributes start a process in a session of its own, outside the process group of the program.
func (system) DetachedAttributes() *syscall.SysProcAttr {
	return &syscall.SysProcAttr{Setsid: true}
}

// OpenPath opens the file path with flag; a FIFO opens as the system opens it, waiting for its other end.
func (system) OpenPath(path string, flag int) (*os.File, error) {
	return os.OpenFile(path, flag, 0o644)
}

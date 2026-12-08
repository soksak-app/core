//go:build darwin

package darwin

import (
	"errors"
	"fmt"
	"math"
	"os"
	"os/exec"
	"strings"
	"syscall"
	"unsafe"

	"golang.org/x/sys/unix"
)

// StartProcessGroup starts command as the leader of a new process group with setpgid. Its standard streams are files or nil, as
// on Windows.
func (implementation) StartProcessGroup(command *exec.Cmd) error {
	for i, stream := range []any{command.Stdin, command.Stdout, command.Stderr} {
		if _, isFile := stream.(*os.File); stream != nil && !isFile {
			return fmt.Errorf("start process group %s: standard stream %d is a %T, not a file", command.Path, i, stream)
		}
	}
	command.SysProcAttr = &syscall.SysProcAttr{Setpgid: true}
	return command.Start()
}

// EndProcessGroup sends SIGKILL to the process group pid; ESRCH, or EPERM while no process of the group runs, means that the group
// has ended (signalProcessGroup).
func (implementation) EndProcessGroup(pid int) error {
	if err := signalProcessGroup(pid, syscall.SIGKILL); err != nil {
		return fmt.Errorf("end process group %d: %w", pid, err)
	}
	return nil
}

// TerminateProcessGroup sends SIGTERM to the process group pid; ESRCH, or EPERM while no process of the group runs, means that the
// group has ended (signalProcessGroup).
func (implementation) TerminateProcessGroup(pid int) error {
	if err := signalProcessGroup(pid, syscall.SIGTERM); err != nil {
		return fmt.Errorf("terminate process group %d: %w", pid, err)
	}
	return nil
}

// signalProcessGroup sends signal to the process group pid. Darwin answers ESRCH only for a group that no longer exists, and a
// group exists until its last process is reaped. It signals each process of the group that is neither a zombie nor exiting (the
// kernel finds no reference to an exiting process), and answers EPERM when it signalled none: so EPERM also answers a group whose
// processes have all ended, whether or not its leader was reaped, and a group whose leader has closed its descriptors in its exit
// but is not yet a zombie. The refusal is therefore judged by the states of the processes of the group: EPERM while none of them
// runs is the end of the group, as ESRCH is; EPERM while one runs, which the kernel does for a process that the host may not
// signal, is an error that names the processes that run.
func signalProcessGroup(pid int, signal syscall.Signal) error {
	group, err := processGroupID(pid)
	if err != nil {
		return err
	}
	return groupSignalResult(syscall.Kill(-group, signal), func() ([]int, error) { return runningGroupProcesses(group) })
}

// processGroupID returns the id of the process group of the leader pid as the system takes it: a positive signed 32-bit number,
// because the system reads the negated id as 32 bits and signals the group of the caller for 0, one process for a negative id
// and every process for -1.
func processGroupID(pid int) (int, error) {
	if pid <= 0 || pid > math.MaxInt32 {
		return 0, errors.New("out of range")
	}
	return pid, nil
}

// groupSignalResult judges the answer err of a signal to a process group (signalProcessGroup); running reads the processes of the
// group that run.
func groupSignalResult(err error, running func() ([]int, error)) error {
	switch {
	case err == nil, errors.Is(err, syscall.ESRCH):
		return nil
	case !errors.Is(err, syscall.EPERM):
		return systemError(err)
	}
	members, err := running()
	if err != nil {
		return fmt.Errorf("read the processes of the group: %w", systemError(err))
	}
	if len(members) == 0 {
		return nil
	}
	names := make([]string, len(members))
	for i, member := range members {
		names[i] = fmt.Sprintf("pid %d", member)
	}
	return fmt.Errorf("operation not permitted; running: %s", strings.Join(names, ", "))
}

// sZomb and pWExit are SZOMB and P_WEXIT of <sys/proc.h>, which golang.org/x/sys/unix does not declare: the process is a zombie,
// and the process is in its exit.
const (
	sZomb  = 5
	pWExit = 0x2000
)

// runningGroupProcesses answers the processes of the group group that run: those that are neither zombies (SZOMB) nor exiting
// (P_WEXIT), from the process table of the kern.proc.pgrp sysctl, which lists the zombies and the exiting processes of the group
// as well.
func runningGroupProcesses(group int) ([]int, error) {
	processes, err := unix.SysctlKinfoProcSlice("kern.proc.pgrp", group)
	if err != nil {
		return nil, err
	}
	var running []int
	for _, process := range processes {
		if process.Proc.P_stat != sZomb && process.Proc.P_flag&pWExit == 0 {
			running = append(running, int(process.Proc.P_pid))
		}
	}
	return running, nil
}

// pID and siginfoSize are P_PID of <sys/wait.h> and the size of siginfo_t of <sys/signal.h>, which golang.org/x/sys/unix
// does not declare for darwin.
const (
	pID         = 1
	siginfoSize = 104
)

// WaitProcessExit waits until the child process pid exits, without reaping it, with waitid and WEXITED|WNOWAIT: os.Process
// waits on darwin only by reaping the process, and golang.org/x/sys/unix declares no waitid for darwin. A child that another
// wait reaped first has exited too (ECHILD).
func (implementation) WaitProcessExit(pid int) error {
	var info [siginfoSize]byte
	for {
		_, _, errno := unix.Syscall6(unix.SYS_WAITID, pID, uintptr(pid), uintptr(unsafe.Pointer(&info[0])),
			unix.WEXITED|unix.WNOWAIT, 0, 0)
		switch {
		case errno == 0:
			return nil
		case errors.Is(errno, syscall.EINTR):
			continue
		case errors.Is(errno, syscall.ECHILD):
			return nil
		}
		return fmt.Errorf("wait for the exit of process %d: %w", pid, errno)
	}
}

// OutputPipe is a pipe of the system, whose read end the runtime poller reads, so a read deadline ends a read that waits.
func (implementation) OutputPipe() (*os.File, *os.File, error) {
	return os.Pipe()
}

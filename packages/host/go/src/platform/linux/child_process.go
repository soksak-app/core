//go:build linux

package linux

import (
	"errors"
	"fmt"
	"math"
	"os"
	"os/exec"
	"strconv"
	"strings"
	"syscall"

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

// signalProcessGroup sends signal to the process group pid. Linux answers ESRCH when the group has no process, which is so once
// its last process was reaped, and signals a zombie of the group with success. It answers EPERM when it signalled no process of
// the group because the host may signal none of them; a zombie of another user is such a process. The refusal is therefore
// judged by the states of the processes of the group: EPERM while none of them runs is the end of the group, as ESRCH is; EPERM
// while one runs is an error that names the processes that run.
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

// runningGroupProcesses answers the processes of the group group that run, from the process table of the kernel: the processes
// of /proc whose fifth field of /proc/<pid>/stat, the process group, is group and whose third field, the state, is neither a
// zombie (Z) nor dead (X) (proc(5)).
func runningGroupProcesses(group int) ([]int, error) {
	entries, err := os.ReadDir("/proc")
	if err != nil {
		return nil, err
	}
	var running []int
	for _, entry := range entries {
		pid, err := strconv.Atoi(entry.Name())
		if err != nil {
			// A name that is no number names no process: /proc also holds the files of the system.
			continue
		}
		path := "/proc/" + entry.Name() + "/stat"
		stat, err := os.ReadFile(path)
		if errors.Is(err, os.ErrNotExist) || errors.Is(err, syscall.ESRCH) {
			// A process that ended after the listing is no member that runs.
			continue
		}
		if err != nil {
			return nil, err
		}
		// The command name of the second field is in parentheses and may hold spaces and parentheses, so the fields after it start
		// after its last closing parenthesis.
		end := strings.LastIndexByte(string(stat), ')')
		if end < 0 {
			return nil, fmt.Errorf("%s has no command field", path)
		}
		fields := strings.Fields(string(stat[end+1:]))
		if len(fields) < 3 {
			return nil, fmt.Errorf("%s has no field 5", path)
		}
		member, err := strconv.Atoi(fields[2])
		if err != nil {
			return nil, fmt.Errorf("field 5 of %s: %w", path, err)
		}
		if member == group && fields[0] != "Z" && fields[0] != "X" {
			running = append(running, pid)
		}
	}
	return running, nil
}

// WaitProcessExit waits until the child process pid exits, without reaping it, with waitid and WEXITED|WNOWAIT. A child that
// another wait reaped first has exited too (ECHILD).
func (implementation) WaitProcessExit(pid int) error {
	var info unix.Siginfo
	for {
		err := unix.Waitid(unix.P_PID, pid, &info, unix.WEXITED|unix.WNOWAIT, nil)
		switch {
		case err == nil:
			return nil
		case errors.Is(err, syscall.EINTR):
			continue
		case errors.Is(err, syscall.ECHILD):
			return nil
		}
		return fmt.Errorf("wait for the exit of process %d: %w", pid, err)
	}
}

// OutputPipe is a pipe of the system, whose read end the runtime poller reads, so a read deadline ends a read that waits.
func (implementation) OutputPipe() (*os.File, *os.File, error) {
	return os.Pipe()
}

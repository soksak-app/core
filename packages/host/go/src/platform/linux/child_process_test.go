//go:build linux

package linux

import (
	"bufio"
	"errors"
	"math"
	"os"
	"os/exec"
	"strconv"
	"strings"
	"syscall"
	"testing"

	"golang.org/x/sys/unix"
)

// The system refuses a signal to a process group with an error other than ESRCH or EPERM, or the read of the processes of the
// group fails, only for an input that the host does not make; the test hands the judgement of the signal answer those errors, and
// both hosts name the system error with its number (docs/spec/sidecars.md#declaration-and-startup).
// contract: sidecars.end.names-the-system-error-by-its-number
func TestARefusedGroupSignalNamesTheSystemErrorByItsNumber(t *testing.T) {
	for _, test := range []struct {
		name    string
		answer  error
		running func() ([]int, error)
		want    string
	}{
		{"signal", syscall.EINVAL, func() ([]int, error) { panic("an EINVAL answer reads no process") }, "errno 22"},
		{"read", syscall.EPERM, func() ([]int, error) { return nil, syscall.ENOMEM }, "read the processes of the group: errno 12"},
		{"running", syscall.EPERM, func() ([]int, error) { return []int{7, 8}, nil }, "operation not permitted; running: pid 7, pid 8"},
	} {
		if err := groupSignalResult(test.answer, test.running); err == nil || err.Error() != test.want {
			t.Errorf("%s: %v, want %s", test.name, err, test.want)
		}
	}
}

// A process group id is a positive signed 32-bit number: the system reads the negated id of a group signal as 32 bits, so 0
// would signal the group of the host, a negative id one process, and an id that wraps to 0 or -1 the group of the host or every
// process. The test hands the conversion those ids without sending a signal (docs/spec/sidecars.md#declaration-and-startup).
// contract: sidecars.end.refuses-a-group-id-out-of-range
func TestAProcessGroupIDOutOfRangeIsRefused(t *testing.T) {
	for _, pid := range []int{0, -5, 1 << 31, 1 << 32, math.MaxUint32} {
		if group, err := processGroupID(pid); err == nil || err.Error() != "out of range" {
			t.Errorf("%d: %d, %v, want out of range", pid, group, err)
		}
	}
	for _, pid := range []int{1, math.MaxInt32} {
		if group, err := processGroupID(pid); err != nil || group != pid {
			t.Errorf("%d: %d, %v, want %d", pid, group, err, pid)
		}
	}
}

// The processes of a group that run are its members that are neither zombies nor dead, read from the process table: a leader
// that runs is one, and the same leader as a zombie is none.
// contract: platform.linux.running-group-processes-leave-out-zombies
func TestTheRunningProcessesOfAGroupLeaveOutItsZombies(t *testing.T) {
	leader, _ := startGroup(t, "echo started; exec sleep 30")
	pid := leader.Process.Pid
	if running, err := runningGroupProcesses(pid); err != nil || len(running) != 1 || running[0] != pid {
		t.Errorf("running: %v, %v, want [%d]", running, err, pid)
	}
	if err := (implementation{}).EndProcessGroup(pid); err != nil {
		t.Fatal(err)
	}
	if err := (implementation{}).WaitProcessExit(pid); err != nil {
		t.Fatal(err)
	}
	if running, err := runningGroupProcesses(pid); err != nil || len(running) != 0 {
		t.Errorf("zombie: %v, %v, want none", running, err)
	}
	if err := leader.Wait(); err == nil {
		t.Error("the leader exited with success after SIGKILL")
	}
}

// startGroup starts script with /bin/sh as the leader of a new process group and reads the first line that it writes; the
// cleanup kills the group, so a failed test leaves no process of its group behind.
func startGroup(t *testing.T, script string) (*exec.Cmd, string) {
	t.Helper()
	command := exec.Command("/bin/sh", "-c", script)
	output, write, err := os.Pipe()
	if err != nil {
		t.Fatal(err)
	}
	command.Stdout = write
	started := (implementation{}).StartProcessGroup(command)
	write.Close()
	if started != nil {
		output.Close()
		t.Fatal(started)
	}
	t.Cleanup(func() { output.Close() })
	t.Cleanup(func() {
		if err := syscall.Kill(-command.Process.Pid, syscall.SIGKILL); err != nil && !errors.Is(err, syscall.ESRCH) {
			t.Errorf("kill the process group %d: %v", command.Process.Pid, err)
		}
	})
	line, err := bufio.NewReader(output).ReadString('\n')
	if err != nil {
		t.Fatalf("read the first line of the leader: %q, %v", line, err)
	}
	return command, strings.TrimSpace(line)
}

// endsWithin answers whether the process pid ends within milliseconds, read from a pidfd of the process; a process that no
// longer exists has ended.
func endsWithin(t *testing.T, pid, milliseconds int) bool {
	t.Helper()
	descriptor, err := unix.PidfdOpen(pid, 0)
	if errors.Is(err, unix.ESRCH) {
		return true
	}
	if err != nil {
		t.Fatalf("pidfd_open %d: %v", pid, err)
	}
	defer unix.Close(descriptor)
	watch := []unix.PollFd{{Fd: int32(descriptor), Events: unix.POLLIN}}
	ready, err := unix.Poll(watch, milliseconds)
	if err != nil {
		t.Fatalf("poll: %v", err)
	}
	return ready == 1
}

// A child that the host starts in a new process group leads that group, and the processes that it starts belong to it
// (docs/spec/sidecars.md#declaration-and-startup).
// contract: platform.linux.process-group-holds-the-child-and-its-processes
func TestANewProcessGroupHoldsTheChildAndTheProcessesThatItStarts(t *testing.T) {
	leader, line := startGroup(t, "sleep 30 & echo $!; wait")
	child, err := strconv.Atoi(line)
	if err != nil {
		t.Fatal(err)
	}
	pid := leader.Process.Pid
	for _, member := range []int{pid, child} {
		if group, err := unix.Getpgid(member); err != nil || group != pid {
			t.Errorf("group of %d: %d, %v, want %d", member, group, err, pid)
		}
	}
	if err := (implementation{}).EndProcessGroup(pid); err != nil {
		t.Fatal(err)
	}
	if err := leader.Wait(); err == nil {
		t.Error("the leader exited with success after SIGKILL")
	}
}

// The terminate signal to a process group ends the leader by SIGTERM and the processes that it started, the stop of a sidecar
// (docs/spec/sidecars.md#declaration-and-startup).
// contract: platform.linux.process-group-terminate-ends-the-leader-and-its-children
func TestTerminatingAProcessGroupEndsTheLeaderAndItsChildren(t *testing.T) {
	leader, line := startGroup(t, "sleep 30 & echo $!; wait")
	child, err := strconv.Atoi(line)
	if err != nil {
		t.Fatal(err)
	}
	if err := (implementation{}).TerminateProcessGroup(leader.Process.Pid); err != nil {
		t.Fatal(err)
	}
	if err := leader.Wait(); !(implementation{}).ExitedByTermination(leader.ProcessState) {
		t.Errorf("leader: %v, want the end by SIGTERM", err)
	}
	if !endsWithin(t, child, 10_000) {
		t.Errorf("the child %d of the leader runs", child)
	}
}

// The force-kill signal to a process group ends the leader by SIGKILL and the processes that it started.
// contract: platform.linux.process-group-end-kills-the-leader-and-its-children
func TestEndingAProcessGroupKillsTheLeaderAndItsChildren(t *testing.T) {
	leader, line := startGroup(t, "sleep 30 & echo $!; wait")
	child, err := strconv.Atoi(line)
	if err != nil {
		t.Fatal(err)
	}
	if err := (implementation{}).EndProcessGroup(leader.Process.Pid); err != nil {
		t.Fatal(err)
	}
	err = leader.Wait()
	if status, ok := leader.ProcessState.Sys().(syscall.WaitStatus); !ok || !status.Signaled() || status.Signal() != syscall.SIGKILL {
		t.Errorf("leader: %v, want the end by SIGKILL", err)
	}
	if !endsWithin(t, child, 10_000) {
		t.Errorf("the child %d of the leader runs", child)
	}
}

// A group whose processes have all ended has ended, whether its leader is a zombie or was reaped: both signals answer success.
// contract: sidecars.end.a-group-of-ended-processes-has-ended
func TestAGroupWithoutARunningProcessHasEnded(t *testing.T) {
	leader, _ := startGroup(t, "echo started")
	pid := leader.Process.Pid
	if err := (implementation{}).WaitProcessExit(pid); err != nil {
		t.Fatalf("wait: %v", err)
	}
	if err := (implementation{}).EndProcessGroup(pid); err != nil {
		t.Errorf("end, zombie leader: %v", err)
	}
	if err := (implementation{}).TerminateProcessGroup(pid); err != nil {
		t.Errorf("terminate, zombie leader: %v", err)
	}
	if err := leader.Wait(); err != nil {
		t.Fatal(err)
	}
	if err := (implementation{}).EndProcessGroup(pid); err != nil {
		t.Errorf("end, reaped group: %v", err)
	}
	if err := (implementation{}).TerminateProcessGroup(pid); err != nil {
		t.Errorf("terminate, reaped group: %v", err)
	}
}

// The wait for the exit of a child does not reap it, so its owner still reads its status; a child that another wait reaped has
// exited too.
// contract: platform.linux.exit-wait-leaves-the-child-to-its-owner
func TestWaitingForTheExitOfAChildLeavesItToItsOwner(t *testing.T) {
	child := exec.Command("/bin/sh", "-c", "exit 7")
	if err := child.Start(); err != nil {
		t.Fatal(err)
	}
	if err := (implementation{}).WaitProcessExit(child.Process.Pid); err != nil {
		t.Fatalf("exit: %v", err)
	}
	if err := child.Wait(); child.ProcessState.ExitCode() != 7 {
		t.Errorf("wait: %v, want exit status 7", err)
	}
	if err := (implementation{}).WaitProcessExit(child.Process.Pid); err != nil {
		t.Errorf("reaped: %v", err)
	}
}

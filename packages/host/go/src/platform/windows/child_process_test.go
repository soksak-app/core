//go:build windows

package windows

import (
	"bufio"
	"errors"
	"fmt"
	"io"
	"os"
	"os/exec"
	"strconv"
	"strings"
	"testing"
	"time"

	"golang.org/x/sys/windows"
)

// groupChildRole is the variable that makes this test binary a process of a test group: `leader` starts a `member`, prints its
// process id and waits, and `member` waits.
const groupChildRole = "SOKSAK_TEST_GROUP_CHILD"

// TestGroupChild is the body of a process of a test group; it does nothing in a test run.
// contract: platform.windows.process-group.job-holds-the-processes-of-the-leader
func TestGroupChild(t *testing.T) {
	switch os.Getenv(groupChildRole) {
	case "":
		return
	case "leader":
		// The member prints a line once it runs, after the system attached it to the console of the leader.
		member := exec.Command(os.Args[0], "-test.run=^TestGroupChild$")
		member.Env = append(os.Environ(), groupChildRole+"=member")
		output, err := member.StdoutPipe()
		if err == nil {
			err = member.Start()
		}
		if err == nil {
			_, err = bufio.NewReader(output).ReadString('\n')
		}
		if err != nil {
			fmt.Println("start:", err)
			os.Exit(2)
		}
		fmt.Println(member.Process.Pid)
	case "host":
		// A host starts a member as the leader of a new group and ends at once, before it does anything else with the process.
		member := exec.Command(os.Args[0], "-test.run=^TestGroupChild$")
		member.Env = append(os.Environ(), groupChildRole+"=member")
		if err := (implementation{}).StartProcessGroup(member); err != nil {
			fmt.Println("start:", err)
			os.Exit(2)
		}
		fmt.Println(member.Process.Pid)
		os.Exit(0)
	case "member":
		fmt.Println("running")
	}
	time.Sleep(time.Hour)
	os.Exit(0)
}

// startGroup starts a leader of a new group and returns it and the process id of the member that it started.
func startGroup(t *testing.T) (*exec.Cmd, int) {
	t.Helper()
	leader := exec.Command(os.Args[0], "-test.run=^TestGroupChild$")
	leader.Env = append(os.Environ(), groupChildRole+"=leader")
	output, write, err := os.Pipe()
	if err != nil {
		t.Fatal(err)
	}
	leader.Stdout = write
	started := (implementation{}).StartProcessGroup(leader)
	write.Close()
	if started != nil {
		output.Close()
		t.Fatal(started)
	}
	t.Cleanup(func() { output.Close() })
	t.Cleanup(func() {
		if err := (implementation{}).EndProcessGroup(leader.Process.Pid); err != nil {
			t.Errorf("end the process group %d: %v", leader.Process.Pid, err)
		}
	})
	line, err := bufio.NewReader(output).ReadString('\n')
	if err != nil {
		t.Fatalf("read the first line of the leader: %q, %v", line, err)
	}
	member, err := strconv.Atoi(strings.TrimSpace(line))
	if err != nil {
		t.Fatalf("the leader printed %q", line)
	}
	return leader, member
}

// endsWithin answers whether the process pid ends within the wait; a process that no longer exists has ended.
func endsWithin(t *testing.T, pid int, wait time.Duration) bool {
	t.Helper()
	process, err := windows.OpenProcess(windows.SYNCHRONIZE, false, uint32(pid))
	if err == windows.ERROR_INVALID_PARAMETER {
		return true
	}
	if err != nil {
		t.Fatalf("open process %d: %v", pid, err)
	}
	defer windows.CloseHandle(process)
	event, err := windows.WaitForSingleObject(process, uint32(wait.Milliseconds()))
	if err != nil {
		t.Fatalf("wait for process %d: %v", pid, err)
	}
	return event == windows.WAIT_OBJECT_0
}

// A host that ends right after it started a group, before it did anything else with the process, leaves no process of the group:
// the process is in its job from its creation, and the end of the host closes the job.
// contract: platform.windows.process-group.host-end-ends-the-group
func TestAHostThatEndsRightAfterAGroupStartLeavesNoProcess(t *testing.T) {
	host := exec.Command(os.Args[0], "-test.run=^TestGroupChild$")
	host.Env = append(os.Environ(), groupChildRole+"=host")
	output, err := host.Output()
	if err != nil {
		t.Fatalf("the host ended with %v: %s", err, output)
	}
	member, err := strconv.Atoi(strings.TrimSpace(string(output)))
	if err != nil {
		t.Fatalf("the host printed %q", output)
	}
	if !endsWithin(t, member, 10*time.Second) {
		if process, err := windows.OpenProcess(windows.PROCESS_TERMINATE, false, uint32(member)); err == nil {
			windows.TerminateProcess(process, 1)
			windows.CloseHandle(process)
		}
		t.Fatalf("the member %d of the group runs after its host ended", member)
	}
}

// contract: platform.windows.process-group.job-holds-the-processes-of-the-leader
func TestANewProcessGroupHoldsTheChildAndTheProcessesThatItStarts(t *testing.T) {
	leader, member := startGroup(t)
	pid := leader.Process.Pid
	members, err := groupProcesses(groupJob(pid), pid)
	if err != nil {
		t.Fatal(err)
	}
	held := map[uint32]bool{}
	for _, id := range members {
		held[id] = true
	}
	if !held[uint32(pid)] || !held[uint32(member)] {
		t.Fatalf("the job holds %v, want the leader %d and its member %d", members, pid, member)
	}
	if err := (implementation{}).EndProcessGroup(pid); err != nil {
		t.Fatal(err)
	}
	if err := leader.Wait(); err == nil {
		t.Error("the leader exited with success after the end of its group")
	}
}

// contract: platform.windows.process-group.termination-ends-the-group
func TestTerminatingAProcessGroupEndsTheLeaderAndItsChildren(t *testing.T) {
	leader, member := startGroup(t)
	if err := (implementation{}).TerminateProcessGroup(leader.Process.Pid); err != nil {
		t.Fatal(err)
	}
	if !endsWithin(t, leader.Process.Pid, 10*time.Second) {
		t.Errorf("the leader %d runs", leader.Process.Pid)
	}
	if !endsWithin(t, member, 10*time.Second) {
		t.Errorf("the member %d of the leader runs", member)
	}
	if err := leader.Wait(); err == nil {
		t.Error("the leader exited with success after the termination of its group")
	}
}

// contract: platform.windows.process-group.end-ends-every-process
func TestEndingAProcessGroupKillsTheLeaderAndItsChildren(t *testing.T) {
	leader, member := startGroup(t)
	if err := (implementation{}).EndProcessGroup(leader.Process.Pid); err != nil {
		t.Fatal(err)
	}
	if err := leader.Wait(); leader.ProcessState.ExitCode() != 1 {
		t.Errorf("leader: %v, want the exit code 1 of the end of the job", err)
	}
	if !endsWithin(t, member, 10*time.Second) {
		t.Errorf("the member %d of the leader runs", member)
	}
}

// contract: platform.windows.process-group.end-ends-every-process
func TestAGroupWithoutARunningProcessHasEnded(t *testing.T) {
	leader := exec.Command("cmd.exe", "/c", "exit 0")
	if err := (implementation{}).StartProcessGroup(leader); err != nil {
		t.Fatal(err)
	}
	pid := leader.Process.Pid
	if err := (implementation{}).WaitProcessExit(pid); err != nil {
		t.Fatalf("wait: %v", err)
	}
	if err := (implementation{}).TerminateProcessGroup(pid); err != nil {
		t.Errorf("terminate, exited leader: %v", err)
	}
	if err := (implementation{}).EndProcessGroup(pid); err != nil {
		t.Errorf("end, exited leader: %v", err)
	}
	if err := leader.Wait(); err != nil {
		t.Fatal(err)
	}
}

// A group of Windows is a job object, whose processes leave no zombie: the end and the termination of a group whose processes have
// all ended, also after its leader was reaped, are no error.
// contract: sidecars.end.a-group-of-ended-processes-has-ended
func TestTheEndOfAGroupWhoseLeaderWasReapedIsNoError(t *testing.T) {
	leader := exec.Command("cmd.exe", "/c", "exit 0")
	if err := (implementation{}).StartProcessGroup(leader); err != nil {
		t.Fatal(err)
	}
	pid := leader.Process.Pid
	if err := leader.Wait(); err != nil {
		t.Fatal(err)
	}
	if err := (implementation{}).EndProcessGroup(pid); err != nil {
		t.Errorf("end: %v", err)
	}
	if err := (implementation{}).TerminateProcessGroup(pid); err != nil {
		t.Errorf("terminate: %v", err)
	}
}

// contract: platform.windows.process-group.wait-leaves-the-exit-to-its-owner
func TestWaitingForTheExitOfAChildLeavesItToItsOwner(t *testing.T) {
	child := exec.Command("cmd.exe", "/c", "exit 7")
	if err := child.Start(); err != nil {
		t.Fatal(err)
	}
	if err := (implementation{}).WaitProcessExit(child.Process.Pid); err != nil {
		t.Fatalf("exit: %v", err)
	}
	if err := child.Wait(); child.ProcessState.ExitCode() != 7 {
		t.Errorf("wait: %v, want exit status 7", err)
	}
	status, err := (implementation{}).ExitStatus(child.ProcessState)
	if err != nil || status != "exit status 7" {
		t.Errorf("exit status %q, %v, want %q", status, err, "exit status 7")
	}
}

// contract: platform.windows.process-group.termination-ends-the-group
func TestTerminatingAGroupThatCannotBeAskedEndsIt(t *testing.T) {
	// A process that leads a session has no console and no window, so nothing can ask it to end.
	leader := exec.Command(os.Args[0], "-test.run=^TestGroupChild$")
	leader.Env = append(os.Environ(), groupChildRole+"=member")
	if err := (implementation{}).NewSession(leader); err != nil {
		t.Fatal(err)
	}
	if err := leader.Start(); err != nil {
		t.Fatal(err)
	}
	if err := (implementation{}).TerminateProcessGroup(leader.Process.Pid); err != nil {
		t.Fatal(err)
	}
	if !endsWithin(t, leader.Process.Pid, 10*time.Second) {
		t.Errorf("the leader %d runs", leader.Process.Pid)
	}
	if err := leader.Wait(); leader.ProcessState.ExitCode() != 0xC000013A {
		t.Errorf("leader: %v, want the exit code STATUS_CONTROL_C_EXIT of its end", err)
	}
	if !(implementation{}).ExitedByTermination(leader.ProcessState) {
		t.Error("the exit of the end of the termination is not the exit by the termination")
	}
}

// An exit with another code than STATUS_CONTROL_C_EXIT, such as the code 1 of a force-kill, is no exit by the termination.
// contract: platform.windows.process-group.termination-ends-the-group
func TestAnExitWithAnotherCodeIsNoExitByTheTermination(t *testing.T) {
	child := exec.Command("cmd.exe", "/c", "exit 1")
	if err := child.Run(); child.ProcessState == nil {
		t.Fatalf("run: %v", err)
	}
	if (implementation{}).ExitedByTermination(child.ProcessState) {
		t.Error("the exit code 1 is the exit by the termination")
	}
}

// contract: platform.windows.process-group.session-leader-is-detached
func TestANewSessionStartsDetachedInAGroupOfItsOwn(t *testing.T) {
	command := exec.Command("cmd.exe", "/c", "exit 0")
	if err := (implementation{}).NewSession(command); err != nil {
		t.Fatal(err)
	}
	want := uint32(windows.CREATE_NEW_PROCESS_GROUP | windows.DETACHED_PROCESS)
	if command.SysProcAttr == nil || command.SysProcAttr.CreationFlags != want {
		t.Fatalf("the creation flags are %+v, want %#x", command.SysProcAttr, want)
	}
}

// The end of an output of a child ends its reads at what the pipe holds, although the writer keeps the pipe open: a read that
// waits ends at the read deadline, and the reads after the deadline take what the pipe holds and then the end of the stream.
// contract: platform.windows.process-group.output-end-ends-the-reads
func TestTheEndOfAnOutputEndsItsReadsAtWhatThePipeHolds(t *testing.T) {
	read, write, err := (implementation{}).OutputPipe()
	if err != nil {
		t.Fatal(err)
	}
	defer read.Close()
	defer write.Close()
	waiting := make(chan error, 1)
	go func() {
		_, err := read.Read(make([]byte, 16))
		waiting <- err
	}()
	if _, err := write.WriteString("held"); err != nil {
		t.Fatal(err)
	}
	// The read that waited took the first bytes; the next one waits for more until the end.
	if err := <-waiting; err != nil {
		t.Fatalf("the first read answered %v", err)
	}
	if _, err := write.WriteString("kept"); err != nil {
		t.Fatal(err)
	}
	buffer := make([]byte, 16)
	if err := read.SetReadDeadline(time.Now()); err != nil {
		t.Fatalf("the read end takes no read deadline: %v", err)
	}
	if _, err := read.Read(buffer); !errors.Is(err, os.ErrDeadlineExceeded) {
		t.Fatalf("the read after the end answered %v, want the deadline", err)
	}
	if err := read.SetReadDeadline(time.Time{}); err != nil {
		t.Fatal(err)
	}
	if n, err := (implementation{}).ReadAvailable(read, buffer); err != nil || string(buffer[:n]) != "kept" {
		t.Fatalf("the read of what the pipe holds = %q, %v; want kept", buffer[:n], err)
	}
	if n, err := (implementation{}).ReadAvailable(read, buffer); n != 0 || err != io.EOF {
		t.Fatalf("the read of an empty pipe = %d, %v; want the end of the stream", n, err)
	}
}

//go:build windows

package windows

import (
	"bufio"
	"errors"
	"fmt"
	"io/fs"
	"os"
	"os/exec"
	"path/filepath"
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
	output, err := leader.StdoutPipe()
	if err != nil {
		t.Fatal(err)
	}
	if err := (implementation{}).NewProcessGroup(leader); err != nil {
		t.Fatal(err)
	}
	if err := leader.Start(); err != nil {
		t.Fatal(err)
	}
	if err := (implementation{}).JoinProcessGroup(leader); err != nil {
		t.Fatal(err)
	}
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
	if err := (implementation{}).NewProcessGroup(leader); err != nil {
		t.Fatal(err)
	}
	if err := leader.Start(); err != nil {
		t.Fatal(err)
	}
	if err := (implementation{}).JoinProcessGroup(leader); err != nil {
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
	if err := leader.Wait(); leader.ProcessState.ExitCode() != 1 {
		t.Errorf("leader: %v, want the exit code 1 of its end", err)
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

// copyFile copies the file source to target.
func copyFile(t *testing.T, source, target string) {
	t.Helper()
	data, err := os.ReadFile(source)
	if err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(target, data, 0o755); err != nil {
		t.Fatal(err)
	}
}

// contract: platform.windows.sidecar.declared-executable-is-its-exe-file
func TestADeclaredExecutableStartsItsExeFile(t *testing.T) {
	folder := t.TempDir()
	copyFile(t, os.Args[0], filepath.Join(folder, "declared.exe"))
	declared := filepath.Join(folder, "declared")
	if file := (implementation{}).ProgramFile(declared); file != declared+".exe" {
		t.Fatalf("the program file of %s is %s, want the .exe file", declared, file)
	}
	command := exec.Command((implementation{}).ProgramFile(declared), "-test.run=^TestGroupChild$")
	command.Env = append(os.Environ(), groupChildRole+"=member")
	output, err := command.StdoutPipe()
	if err != nil {
		t.Fatal(err)
	}
	if err := command.Start(); err != nil {
		t.Fatalf("start %s: %v", declared, err)
	}
	line, err := bufio.NewReader(output).ReadString('\n')
	ended := command.Process.Kill()
	waited := command.Wait()
	if err != nil || strings.TrimSpace(line) != "running" {
		t.Fatalf("the started file wrote %q (%v), want running", line, err)
	}
	if ended != nil {
		t.Fatalf("end: %v (wait: %v)", ended, waited)
	}
}

// contract: platform.windows.sidecar.declared-executable-is-its-exe-file
func TestADeclaredExecutableDoesNotStartABatchFileOfItsName(t *testing.T) {
	folder := t.TempDir()
	if err := os.WriteFile(filepath.Join(folder, "declared.cmd"), []byte("@echo running\r\n"), 0o644); err != nil {
		t.Fatal(err)
	}
	command := exec.Command((implementation{}).ProgramFile(filepath.Join(folder, "declared")))
	err := command.Start()
	if err == nil {
		ended := command.Process.Kill()
		t.Fatalf("the batch file started (end: %v, wait: %v), want no start", ended, command.Wait())
	}
	if !errors.Is(err, fs.ErrNotExist) {
		t.Fatalf("the start failed with %v, want a missing declared.exe", err)
	}
}

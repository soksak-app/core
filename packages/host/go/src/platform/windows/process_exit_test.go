//go:build windows && diagnostics

package windows

import (
	"os"
	"os/exec"
	"testing"
	"time"
)

// awaitExitAnswer returns the answer of a wait, which the UI thread gives.
func awaitExitAnswer(t *testing.T, answers <-chan bool) bool {
	t.Helper()
	select {
	case exited := <-answers:
		return exited
	case <-time.After(10 * time.Second):
		t.Fatal("the wait gave no answer")
		return false
	}
}

// contract: platform.windows.process-exit.wait-answers-the-exit-and-its-end
func TestAProcessExitWaitAnswersTheExitAndItsEnd(t *testing.T) {
	if err := startTestUIThread(); err != nil {
		t.Fatal(err)
	}
	child := exec.Command(os.Args[0], "-test.run=^TestGroupChild$")
	child.Env = append(os.Environ(), groupChildRole+"=member")
	if err := child.Start(); err != nil {
		t.Fatal(err)
	}
	exits := make(chan bool, 2)
	var endExit func()
	onUI(t, func() {
		endExit = (implementation{}).WhenProcessExited(int32(child.Process.Pid), func(exited bool) { exits <- exited })
	})
	ends := make(chan bool, 2)
	onUI(t, func() {
		end := (implementation{}).WhenProcessExited(int32(child.Process.Pid), func(exited bool) { ends <- exited })
		end()
		end()
	})
	if exited := awaitExitAnswer(t, ends); exited {
		t.Error("an ended wait answered that the process exited")
	}
	if err := child.Process.Kill(); err != nil {
		t.Fatal(err)
	}
	if exited := awaitExitAnswer(t, exits); !exited {
		t.Error("the wait answered that the killed process runs")
	}
	onUI(t, endExit)
	if err := child.Wait(); err == nil {
		t.Error("the killed child exited with success")
	}
	gone := make(chan bool, 1)
	onUI(t, func() {
		(implementation{}).WhenProcessExited(int32(child.Process.Pid), func(exited bool) { gone <- exited })
	})
	if exited := awaitExitAnswer(t, gone); !exited {
		t.Error("the wait for a process that no longer exists answered that it runs")
	}
	select {
	case extra := <-ends:
		t.Errorf("the ended wait answered again: %v", extra)
	case extra := <-exits:
		t.Errorf("the answered wait answered again: %v", extra)
	default:
	}
}

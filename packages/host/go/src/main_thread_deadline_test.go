package host

import (
	"bytes"
	"os"
	"os/exec"
	"strings"
	"testing"
	"time"
)

const mainThreadStuckChild = "SOKSAK_MAIN_THREAD_STUCK_CHILD"

// A step that the main run loop never runs ends the call of runOnMainThread with a failure that names the call site, within
// mainThreadDeadline. The child process replaces the wake-up of the run loop, so the queued step never runs.
// contract: test.main-thread.step-never-runs-fails
func TestRunOnMainThreadFailsWhenItsStepNeverRuns(t *testing.T) {
	if os.Getenv(mainThreadStuckChild) != "" {
		mainThread.signal = func(uintptr) {}
		mainThread.wake = func(uintptr) {}
		mainThreadDeadline = time.Second
		runOnMainThread(func() {})
		return
	}
	command := exec.Command(os.Args[0], "-test.run", "^TestRunOnMainThreadFailsWhenItsStepNeverRuns$", "-test.count=1")
	command.Env = append(os.Environ(), mainThreadStuckChild+"=1")
	var output bytes.Buffer
	command.Stdout, command.Stderr = &output, &output
	if err := command.Start(); err != nil {
		t.Fatalf("start the child: %v", err)
	}
	done := make(chan error, 1)
	go func() { done <- command.Wait() }()
	select {
	case err := <-done:
		exit, ok := err.(*exec.ExitError)
		if !ok || exit.ExitCode() != 1 {
			t.Fatalf("the child ends with %v, want exit status 1: %s", err, output.String())
		}
		if !strings.Contains(output.String(), "runOnMainThread") || !strings.Contains(output.String(), "did not run") {
			t.Fatalf("the child does not name the step that did not run: %s", output.String())
		}
	case <-time.After(20 * time.Second):
		if err := command.Process.Kill(); err != nil {
			t.Fatalf("runOnMainThread did not return within 20s, and the child was not killed: %v: %s", err, output.String())
		}
		t.Fatalf("runOnMainThread did not return within 20s, so its test waited past its limit: %s", output.String())
	}
}

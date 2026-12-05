//go:build linux

package linux

import (
	"os/exec"
	"testing"
)

// startReader starts a shell that runs until its standard input closes, and answers the close of its input.
func startReader(t *testing.T) (*exec.Cmd, func()) {
	t.Helper()
	service := exec.Command("/bin/sh", "-c", "cat >/dev/null")
	input, err := service.StdinPipe()
	if err != nil {
		t.Fatal(err)
	}
	if err := service.Start(); err != nil {
		t.Fatal(err)
	}
	return service, func() {
		if err := input.Close(); err != nil {
			t.Errorf("close the input of the service: %v", err)
		}
	}
}

type waitAnswer struct {
	ended bool
	err   error
}

// The wait for a service process answers its end, also while the process stays a zombie that no wait reaped
// (docs/spec/persistent-services.md#updates).
// contract: platform.linux.service-process-wait-answers-its-end
func TestTheWaitForAServiceProcessAnswersItsEnd(t *testing.T) {
	service, end := startReader(t)
	answer := make(chan waitAnswer, 1)
	go func() {
		ended, err := (implementation{}).WaitServiceProcessEnd(service.Process.Pid, make(chan struct{}))
		answer <- waitAnswer{ended, err}
	}()
	end()
	if got := <-answer; !got.ended || got.err != nil {
		t.Errorf("wait: %v, %v, want true", got.ended, got.err)
	}
	if err := service.Wait(); err != nil {
		t.Fatal(err)
	}
}

// A process that does not exist has ended.
// contract: platform.linux.missing-service-process-has-ended
func TestAServiceProcessThatDoesNotExistHasEnded(t *testing.T) {
	service := exec.Command("/bin/sh", "-c", "exit 0")
	if err := service.Run(); err != nil {
		t.Fatal(err)
	}
	for _, pid := range []int{service.Process.Pid, 0} {
		if ended, err := (implementation{}).WaitServiceProcessEnd(pid, make(chan struct{})); !ended || err != nil {
			t.Errorf("%d: %v, %v, want true", pid, ended, err)
		}
	}
}

// The stop ends the wait for a service process that runs, which answers that the process did not end; a stopped signal answers
// so at once.
// contract: platform.linux.stop-ends-the-service-process-wait
func TestTheStopEndsTheWaitForAServiceProcess(t *testing.T) {
	service, end := startReader(t)
	stop := make(chan struct{})
	answer := make(chan waitAnswer, 1)
	go func() {
		ended, err := (implementation{}).WaitServiceProcessEnd(service.Process.Pid, stop)
		answer <- waitAnswer{ended, err}
	}()
	close(stop)
	if got := <-answer; got.ended || got.err != nil {
		t.Errorf("stop during the wait: %v, %v, want false", got.ended, got.err)
	}
	if ended, err := (implementation{}).WaitServiceProcessEnd(service.Process.Pid, stop); ended || err != nil {
		t.Errorf("stopped signal: %v, %v, want false", ended, err)
	}
	end()
	if err := service.Wait(); err != nil {
		t.Fatal(err)
	}
}

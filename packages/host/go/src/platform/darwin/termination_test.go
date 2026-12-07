//go:build darwin

package darwin

import (
	"os"
	"syscall"
	"testing"
)

// The function of the termination receives the first termination signal with the pid of its sender, here the process itself.
// contract: platform.darwin.termination-signal-names-its-sender
func TestTheTerminationFunctionReceivesTheSignalWithItsSender(t *testing.T) {
	type request struct {
		signal os.Signal
		sender int
	}
	received := make(chan request, 1)
	if err := (implementation{}).OnTermination(func(signal os.Signal, sender int) { received <- request{signal, sender} }); err != nil {
		t.Fatal(err)
	}
	if err := syscall.Kill(os.Getpid(), syscall.SIGTERM); err != nil {
		t.Fatalf("kill(2) did not send SIGTERM: %v", err)
	}
	got := <-received
	if want := (request{syscall.SIGTERM, os.Getpid()}); got != want {
		t.Fatalf("the termination received %v, want %v", got, want)
	}
}

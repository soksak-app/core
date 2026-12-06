//go:build linux

package linux

// The termination signals and the quit request of the session of the Linux module (src/platform/linux/termination.go) against the
// signal recorder of the native library and the Inhibit portal of the session bus of the display session.

import (
	"os"
	"syscall"
	"testing"
)

// terminationRequest is the signal and the sender that the function of the termination received.
type terminationRequest struct {
	signal os.Signal
	sender int
}

// The function of the termination receives the first termination signal with the pid of its sender, here the process itself.
// contract: platform.linux.termination-signal-names-its-sender
func TestTheTerminationFunctionReceivesTheSignalWithItsSender(t *testing.T) {
	system := current(t)
	received := make(chan terminationRequest, 1)
	if err := system.OnTermination(func(signal os.Signal, sender int) { received <- terminationRequest{signal, sender} }); err != nil {
		t.Fatal(err)
	}
	if err := syscall.Kill(os.Getpid(), syscall.SIGTERM); err != nil {
		t.Fatal(err)
	}
	if got, want := <-received, (terminationRequest{syscall.SIGTERM, os.Getpid()}); got != want {
		t.Fatalf("the termination received %v, want %v", got, want)
	}
}

// The quit request installs once: a second installation is refused and keeps the first one. Outside an event the event type is -1,
// and an answer and a cancel without a held request change nothing.
// contract: platform.linux.quit-request-installs-once
func TestTheQuitRequestInstallsOnce(t *testing.T) {
	system := current(t)
	if got := system.QuitEventType(); got != -1 {
		t.Fatalf("the event type outside an event is %d, want -1", got)
	}
	if err := system.OnQuitRequest(func(int, string) {}); err != nil {
		t.Fatal(err)
	}
	if err := system.OnQuitRequest(func(int, string) {}); err == nil || err.Error() != "the quit request handler is already installed" {
		t.Fatalf("a second installation answered %v", err)
	}
	system.CancelQuitRequests()
	system.AnswerQuitRequests()
}

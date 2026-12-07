//go:build linux

package linux

// The termination signals, the quit request of the session (host_api_termination.h) and the signal mask of the main thread.

import (
	"errors"
	"fmt"
	"os"
	"os/signal"
	"syscall"

	"github.com/soksak-app/core/packages/host/go/src/routine"
)

var (
	spBlockAsyncSignals        func() int32
	spTerminationSignalsRecord func() int32
	spTerminationSignalSender  func(signal int32) int32
	installQuitRequest         func() bool
	mainSpQuitRequestAnswer    func()
	mainSpQuitRequestCancel    func()
	mainSpQuitRequestEventType func() int32
)

func init() {
	bind("sp_block_async_signals", &spBlockAsyncSignals)
	bind("sp_termination_signals_record", &spTerminationSignalsRecord)
	bind("sp_termination_signal_sender", &spTerminationSignalSender)
	bind("installQuitRequest", &installQuitRequest)
	bind("main_sp_quit_request_answer", &mainSpQuitRequestAnswer)
	bind("main_sp_quit_request_cancel", &mainSpQuitRequestCancel)
	bind("main_sp_quit_request_event_type", &mainSpQuitRequestEventType)
}

// terminationSignals are the signals that request the end of the process.
var terminationSignals = []os.Signal{syscall.SIGTERM, syscall.SIGINT, syscall.SIGHUP}

func (implementation) BlockAsyncSignals() error {
	switch result := spBlockAsyncSignals(); result {
	case 0:
		return nil
	case -1:
		return errors.New("block asynchronous signals: the calling thread is not the main thread")
	case -2:
		return fmt.Errorf("block asynchronous signals: JSC_SIGNAL_FOR_GC is %q, which is no whole decimal number of a signal that JavaScriptCore can use to suspend threads", os.Getenv("JSC_SIGNAL_FOR_GC"))
	default:
		return fmt.Errorf("block asynchronous signals: pthread_sigmask: %w", syscall.Errno(result))
	}
}

func (implementation) OnTermination(quit func(signal os.Signal, senderPid int)) error {
	received := make(chan os.Signal, 1)
	signal.Notify(received, terminationSignals...)
	// The recorder of the senders is installed after the handler of Go, so it passes each signal on to it.
	if result := spTerminationSignalsRecord(); result != 0 {
		signal.Stop(received)
		return fmt.Errorf("record the senders of termination signals: sigaction: %w", syscall.Errno(result))
	}
	routine.Go("termination-signal", func() {
		value := <-received
		// The next signal ends the process with the default action, so the process also ends when the save during termination
		// does not return.
		signal.Reset(terminationSignals...)
		sender := 0
		if number, ok := value.(syscall.Signal); ok {
			sender = int(spTerminationSignalSender(int32(number)))
		}
		quit(value, sender)
	})
	return nil
}

// quitRequest is the function that the quit request of the session calls.
var quitRequest func(senderPid int, sender string)

// quitRequested is the callback quit_request: it copies the borrowed name of the sender before the request runs on its own
// routine.
func quitRequested(senderPid int32, sender *byte) {
	pid, name := int(senderPid), goString(sender)
	routine.Go("quit-request", func() { quitRequest(pid, name) })
}

func (implementation) QuitEventType() int { return int(mainSpQuitRequestEventType()) }

// OnQuitRequest installs the one handler of the process. A second installation is refused before the handler is replaced, so the
// handler of the installed monitor stays.
func (implementation) OnQuitRequest(quit func(senderPid int, sender string)) error {
	if quitRequest != nil {
		return errors.New("the quit request handler is already installed")
	}
	quitRequest = quit
	if !installQuitRequest() {
		quitRequest = nil
		return errors.New("failed to register the quit request handler")
	}
	return nil
}

func (implementation) AnswerQuitRequests() { mainSpQuitRequestAnswer() }

func (implementation) CancelQuitRequests() { mainSpQuitRequestCancel() }

//go:build windows

package windows

import (
	"os"
	"os/signal"
	"syscall"

	"github.com/soksak-app/core/packages/host/go/src/routine"
)

// terminationSignals are the console control events that the Go runtime delivers as signals on Windows: a Ctrl+C or a Ctrl+Break as
// os.Interrupt, and the close of the console, a logoff and a shutdown as SIGTERM.
var terminationSignals = []os.Signal{os.Interrupt, syscall.SIGTERM}

// OnTermination calls quit with the first console control event that ends the process. Windows names no sender of a console control
// event, so the sender is 0. The handler is removed before quit runs, so the next event ends the process with the default handler.
func (implementation) OnTermination(quit func(signal os.Signal, senderPid int)) error {
	received := make(chan os.Signal, 1)
	signal.Notify(received, terminationSignals...)
	routine.Go("termination-signal", func() {
		value := <-received
		signal.Reset(terminationSignals...)
		quit(value, 0)
	})
	return nil
}

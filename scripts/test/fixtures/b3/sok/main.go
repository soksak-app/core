// A fixture sok of the B3 run tests, which each test builds into a program of its system, so the run starts it by its path as it starts
// a built sok, also on Windows, which starts no file with an interpreter line. It accepts the installation commands of a run and changes
// nothing. A session, through which the quit step of the run sends its request (docs/spec/cli.md#session), runs the built sok of
// B3_FIXTURE_SESSION_SOK with the same arguments and the same input and output, and ends with its status.
package main

import (
	"errors"
	"fmt"
	"os"
	"os/exec"
	"os/signal"
	"syscall"
)

func main() {
	if len(os.Args) < 2 || os.Args[1] != "session" {
		return
	}
	sok := os.Getenv("B3_FIXTURE_SESSION_SOK")
	if sok == "" {
		fmt.Fprintln(os.Stderr, "B3_FIXTURE_SESSION_SOK names no sok for the session of the fixture")
		os.Exit(1)
	}
	session := exec.Command(sok, os.Args[1:]...)
	session.Stdin, session.Stdout, session.Stderr = os.Stdin, os.Stdout, os.Stderr
	if err := session.Start(); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	// Ending the fixture ends the session that it relays, as the end of the input of sok does.
	signals := make(chan os.Signal, 1)
	signal.Notify(signals, os.Interrupt, syscall.SIGTERM)
	go func() {
		for received := range signals {
			// silent: a session that already ended takes no signal, and its end is the status below.
			_ = session.Process.Signal(received)
		}
	}()
	err := session.Wait()
	var exit *exec.ExitError
	switch {
	case err == nil:
	case errors.As(err, &exit):
		// A session that a signal ended has no status of its own, and ExitCode is -1 then.
		os.Exit(max(exit.ExitCode(), 1))
	default:
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}

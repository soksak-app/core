package sok

import (
	"fmt"
	"os"
	"os/exec"
	"strings"
	"testing"
)

// Guard returns the status of the command, or the panic of the command as a value with the name main.
// contract: cli.routine.guard-returns-the-outcome-or-the-panic
func TestGuardReturnsTheStatusOrThePanicOfTheCommand(t *testing.T) {
	status, panicked := Guard(func() int { return 3 })
	if status != 3 || panicked != nil {
		t.Fatalf("Guard = %d, %v; want 3, nil", status, panicked)
	}
	status, panicked = Guard(func() int { panic("the command failed") })
	if status != 0 || panicked == nil {
		t.Fatalf("Guard of a panic = %d, %v; want 0 and a panic", status, panicked)
	}
	if panicked.Name != "main" || panicked.Text != "the command failed" || !strings.Contains(panicked.Stack, "routine_test.go") {
		t.Fatalf("Guard panic = %+v; want main, the text and a stack through the test", panicked)
	}
}

// Go runs the function in a goroutine.
// contract: cli.routine.runs-the-function-in-its-own-routine
func TestGoRunsTheFunctionInAGoroutine(t *testing.T) {
	done := make(chan string, 1)
	Go("probe", func() { done <- "ran" })
	if got := <-done; got != "ran" {
		t.Fatalf("Go ran %q", got)
	}
}

// A panic of a goroutine is written to the standard error with the name of the goroutine, handed to the recorder and ends the
// process with PanicStatus. The test runs itself as a child process, whose goroutine panics.
// contract: cli.routine.panic-ends-the-process-with-the-panic-status
func TestAPanicOfAGoroutineEndsTheProcessWithThePanicStatus(t *testing.T) {
	if os.Getenv("SOK_ROUTINE_TEST_CHILD") == "panic" {
		record := func(p Panic) { fmt.Fprintf(os.Stderr, "recorded %s: %s\n", p.Name, p.Text) }
		panicRecorder.Store(&record)
		Go("worker", func() { panic("the worker failed") })
		// The panic of the worker ends the process, so this goroutine waits for that end.
		select {}
	}
	executable, err := os.Executable()
	if err != nil {
		t.Fatal(err)
	}
	child := exec.Command(executable, "-test.run", "^TestAPanicOfAGoroutineEndsTheProcessWithThePanicStatus$")
	child.Env = append(os.Environ(), "SOK_ROUTINE_TEST_CHILD=panic")
	var stderr strings.Builder
	child.Stderr = &stderr
	err = child.Run()
	exit, ok := err.(*exec.ExitError)
	if !ok || exit.ExitCode() != PanicStatus {
		t.Fatalf("child ended with %v, want exit status %d; stderr:\n%s", err, PanicStatus, stderr.String())
	}
	if !strings.HasPrefix(stderr.String(), "sok: panic: the worker failed\n\ngoroutine worker:\n") ||
		!strings.HasSuffix(stderr.String(), "recorded worker: the worker failed\n") {
		t.Fatalf("child stderr:\n%s", stderr.String())
	}
}

package host

import (
	"bytes"
	"errors"
	"os"
	"os/exec"
	"strings"
	"testing"
	"time"
)

// mainThreadChildEnv selects the child run of TestMainThreadStepFailureEndsTheRunWithItsReason.
const mainThreadChildEnv = "SOKSAK_MAIN_THREAD_FAILURE_CHILD"

// TestMainThreadStepFailureEndsTheRunWithItsReason runs a testing failure inside a runOnMainThread step in a child process. The
// child must end with the reason: a step that never returns ends the main run loop, and every later step would wait forever. The
// parent bounds its wait so that a child that does not end fails this test with the child output, instead of blocking the run.
// The guard ends the child with its reason and does not print the text of the testing call: the test process ends before the
// testing package writes its log.
// contract: test.main-thread.failure-ends-the-run
func TestMainThreadStepFailureEndsTheRunWithItsReason(t *testing.T) {
	if os.Getenv(mainThreadChildEnv) == "fatal" {
		runOnMainThread(func() { t.Fatal("failure inside a main-thread step") })
		t.Error("the step returned after its failure")
		return
	}
	child := exec.Command(os.Args[0], "-test.run=^TestMainThreadStepFailureEndsTheRunWithItsReason$")
	child.Env = append(os.Environ(), mainThreadChildEnv+"=fatal")
	var output bytes.Buffer
	child.Stdout, child.Stderr = &output, &output
	if err := child.Start(); err != nil {
		t.Fatal(err)
	}
	ended := make(chan error, 1)
	go func() { ended <- child.Wait() }()
	select {
	case err := <-ended:
		if err == nil {
			t.Fatalf("the child passed although its step failed: %s", output.String())
		}
		if !strings.Contains(output.String(), "ended without returning") {
			t.Fatalf("the child output lacks the reason of the end: %s", output.String())
		}
	case <-time.After(30 * time.Second):
		if err := child.Process.Kill(); err != nil {
			t.Fatalf("the child did not end within 30 s after its step failed, and killing it failed: %v; output: %s", err, output.String())
		}
		t.Fatalf("the child did not end within 30 s after its step failed; output: %s", output.String())
	}
}

// stepFailureText is the failure that the text test raises inside a main-thread step.
const stepFailureText = "failure text of a main-thread step"

// TestMainThreadStepFailureTextReachesTheOutput runs a step that fails in a child process and requires the failure text in the child
// output. The step returns its error, and the test goroutine fails the test with it, so the text is printed and the run loop keeps running.
// contract: test.main-thread.failure-ends-the-run
func TestMainThreadStepFailureTextReachesTheOutput(t *testing.T) {
	if os.Getenv(mainThreadChildEnv) == "error" {
		var err error
		runOnMainThread(func() { err = errors.New(stepFailureText) })
		if err != nil {
			t.Fatal(err)
		}
		return
	}
	child := exec.Command(os.Args[0], "-test.run=^TestMainThreadStepFailureTextReachesTheOutput$")
	child.Env = append(os.Environ(), mainThreadChildEnv+"=error")
	var output bytes.Buffer
	child.Stdout, child.Stderr = &output, &output
	if err := child.Start(); err != nil {
		t.Fatal(err)
	}
	ended := make(chan error, 1)
	go func() { ended <- child.Wait() }()
	select {
	case err := <-ended:
		if err == nil {
			t.Fatalf("the child passed although its step failed: %s", output.String())
		}
		if !strings.Contains(output.String(), stepFailureText) {
			t.Fatalf("the child output lacks the failure text of its step: %s", output.String())
		}
	case <-time.After(30 * time.Second):
		if err := child.Process.Kill(); err != nil {
			t.Fatalf("the child did not end within 30 s after its step failed, and killing it failed: %v; output: %s", err, output.String())
		}
		t.Fatalf("the child did not end within 30 s after its step failed; output: %s", output.String())
	}
}

// stepPanicText is the value of the panic that the panic test raises inside a main-thread step.
const stepPanicText = "panic value of a main-thread step"

// TestMainThreadStepPanicPrintsItsValueAndStack runs a step that panics in a child process and requires the value of the panic, the
// stack of the panic and the reason of the end in the child output, in that order.
// contract: test.main-thread.panic-prints-its-value-and-stack
func TestMainThreadStepPanicPrintsItsValueAndStack(t *testing.T) {
	if os.Getenv(mainThreadChildEnv) == "panic" {
		runOnMainThread(panicInAStep)
		t.Error("the step returned after its panic")
		return
	}
	child := exec.Command(os.Args[0], "-test.run=^TestMainThreadStepPanicPrintsItsValueAndStack$")
	child.Env = append(os.Environ(), mainThreadChildEnv+"=panic")
	var output bytes.Buffer
	child.Stdout, child.Stderr = &output, &output
	if err := child.Start(); err != nil {
		t.Fatal(err)
	}
	ended := make(chan error, 1)
	go func() { ended <- child.Wait() }()
	select {
	case err := <-ended:
		if err == nil {
			t.Fatalf("the child passed although its step panicked: %s", output.String())
		}
		text := output.String()
		value, stack, reason := strings.Index(text, stepPanicText), strings.Index(text, "panicInAStep"), strings.Index(text, "ended without returning")
		if value < 0 || stack < value || reason < stack {
			t.Fatalf("the child output lacks the value, the stack and the reason of the panic in that order: %s", text)
		}
	case <-time.After(30 * time.Second):
		if err := child.Process.Kill(); err != nil {
			t.Fatalf("the child did not end within 30 s after its step panicked, and killing it failed: %v; output: %s", err, output.String())
		}
		t.Fatalf("the child did not end within 30 s after its step panicked; output: %s", output.String())
	}
}

// panicInAStep is the step of the panic test; its name is the frame that the printed stack must hold.
func panicInAStep() { panic(stepPanicText) }

package host

import (
	"errors"
	"os"
	"os/exec"
	"syscall"
	"testing"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// A present that waits for the main thread ends when the sidecars stop, a presentation that the main thread runs later does not
// wait, and a present after the stop is refused without a step (docs/spec/sidecars.md#declaration-and-startup).
// contract: images.presentation.ends-with-the-sidecar-stop
func TestAPresentThatWaitsForTheMainThreadEndsWithTheStop(t *testing.T) {
	c, err := NewSidecars(nil, t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	// The main thread holds each step and does not run it, as the main thread that runs the stop at exit does.
	held := make(chan func(), 1)
	step := func(task func()) { held <- task }
	answered := make(chan error, 1)
	go func() { answered <- c.presents.present(func() error { return nil }, step) }()
	task := <-held
	c.Stop()
	// A present that still waits for the main thread does not answer, and the check stops at the limit of its runner.
	if err := <-answered; err == nil || err.Error() != presentsRefused {
		t.Fatalf("the present ended with %v, want %q", err, presentsRefused)
	}
	task()
	refused := c.presents.present(func() error {
		t.Error("a present after the stop ran")
		return nil
	}, func(func()) { t.Error("a present after the stop took a step") })
	if refused == nil || refused.Error() != presentsRefused {
		t.Fatalf("a present after the stop ended with %v, want %q", refused, presentsRefused)
	}
}

// A stop ends the wait of a replacement for the end of the process of the replaced service: the wait returns while that process
// runs, and the replacement ends (docs/spec/persistent-services.md#updates).
// contract: sidecars-transport.replace.waits-for-the-end-of-the-service-process
func TestAStopEndsTheWaitOfAReplacement(t *testing.T) {
	c, err := NewSidecars(nil, t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	// The process of the replaced service reads its input, whose write end the check holds, so it runs until the check ends it
	// and ends with the check process also when the check is killed.
	service := exec.Command("cat")
	input, err := service.StdinPipe()
	if err != nil {
		t.Fatal(err)
	}
	if err := service.Start(); err != nil {
		t.Fatal(err)
	}
	exited := make(chan struct{})
	go func() {
		service.Wait()
		close(exited)
	}()
	t.Cleanup(func() {
		input.Close()
		<-exited
	})
	running, installed := "0.0.6", "0.0.7"
	c.mu.Lock()
	c.replacing["fixture-service"] = replacement{running: &running, installed: &installed, pid: service.Process.Pid}
	c.mu.Unlock()
	waited := make(chan struct{})
	go func() {
		c.awaitReplacedService("fixture-service")
		close(waited)
	}()
	// A stop that does not end the wait leaves it waiting, and the check stops at the limit of its runner.
	c.Stop()
	<-waited
	c.mu.Lock()
	_, replacing := c.replacing["fixture-service"]
	c.mu.Unlock()
	if replacing {
		t.Fatal("the replacement that the stop ended is still recorded")
	}
	select {
	case <-exited:
		t.Fatal("the wait ended by the exit of the service process and not by the stop")
	default:
	}
}

// The exit wait of a sidecar ends the process group of the exited process before it reaps that process, so while the group
// ends the leader is a process of the host that no one reaped and its pid names its group and no other process
// (docs/spec/sidecars.md#declaration-and-startup).
// contract: sidecars.end.group-ends-before-leader-reap
func TestAGroupEndsBeforeItsLeaderIsReaped(t *testing.T) {
	current, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	leader := exec.Command("true")
	if err := current.NewProcessGroup(leader); err != nil {
		t.Fatal(err)
	}
	if err := leader.Start(); err != nil {
		t.Fatal(err)
	}
	if err := current.JoinProcessGroup(leader); err != nil {
		t.Fatal(err)
	}
	pid := leader.Process.Pid
	// The signal 0 reaches a process that exists, and a zombie that no one reaped exists; after the reap the pid names no
	// process.
	exists := func() (bool, error) {
		process, err := os.FindProcess(pid)
		if err != nil {
			return false, err
		}
		switch err := process.Signal(syscall.Signal(0)); {
		case err == nil:
			return true, nil
		case errors.Is(err, os.ErrProcessDone):
			return false, nil
		default:
			return false, err
		}
	}
	var exit processExit
	ended := false
	state, err := exit.endAndReap(leader.Process, current.WaitProcessExit, func() error {
		ended = true
		unreaped, err := exists()
		if err != nil {
			return err
		}
		if !unreaped {
			t.Errorf("the leader %d was reaped before the end of its group", pid)
		}
		return current.EndProcessGroup(pid)
	}, func(err error) { t.Error(err) })
	if err != nil {
		t.Fatalf("reap the leader %d: %v", pid, err)
	}
	if !ended {
		t.Fatal("the exit wait did not end the group")
	}
	if !state.Success() {
		t.Fatalf("the leader %d ended with %v", pid, state)
	}
	if unreaped, err := exists(); err != nil || unreaped {
		t.Fatalf("the leader %d is not reaped after the exit wait: exists %v, %v", pid, unreaped, err)
	}
	if err := exit.signalGroup(func() error {
		t.Error("a signal reached the group after its end")
		return nil
	}); err != nil {
		t.Fatal(err)
	}
}

// The stop of the exit returns after each start that began before it ended, and writes that it waits for it: a start that a read
// goroutine began before the stop, such as the revival of a lost persistent connection, registers nothing and stops its own process,
// and the check process exits only after that (docs/spec/sidecars.md#declaration-and-startup).
// contract: sidecars.stop.waits-for-earlier-starts
func TestTheStopReturnsAfterTheStartsThatBeganBeforeIt(t *testing.T) {
	c, err := NewSidecars(nil, t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	// The start of this check stands for a start that began before the stop and has not ended.
	const name = "stop-waits-fixture"
	done := make(chan struct{})
	c.mu.Lock()
	c.starting[name] = done
	c.mu.Unlock()
	returned := make(chan bool, 1)
	go func() {
		c.Stop()
		c.mu.Lock()
		_, inFlight := c.starting[name]
		c.mu.Unlock()
		returned <- inFlight
	}()
	// The record of the wait, or the return of a stop that does not wait, ends this wait; each record that the start buffer takes
	// wakes it.
	waits := func() (bool, chan struct{}) {
		records.Lock()
		defer records.Unlock()
		for _, fields := range tracesOf(t, "host.record.info") {
			if fields["where"] == "sidecar "+name && fields["text"] == "the stop waits for its start" {
				return true, nil
			}
		}
		if records.appended == nil {
			records.appended = make(chan struct{})
		}
		return false, records.appended
	}
	for {
		found, appended := waits()
		if found {
			break
		}
		select {
		case <-appended:
			continue
		case inFlight := <-returned:
			t.Fatalf("the stop returned without waiting for a start that began before it; the start is in flight: %v", inFlight)
		}
	}
	// The start ends as a start after the stop ends: it registers nothing and ends the waits of the starts.
	c.mu.Lock()
	delete(c.starting, name)
	close(done)
	c.mu.Unlock()
	if inFlight := <-returned; inFlight {
		t.Fatal("the stop returned while a start that began before it was in flight")
	}
}

// The quit stop ends after each start that began before it: with no running process it answers that the application does not exit
// yet, writes that it waits for the start, and runs ended after the start ended (docs/spec/sidecars.md#declaration-and-startup).
// contract: sidecars.quit-stop.waits-for-earlier-starts
func TestTheQuitStopEndsAfterTheStartsThatBeganBeforeIt(t *testing.T) {
	c, err := NewSidecars(nil, t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	// The start of this check stands for a start that began before the quit and has not ended.
	const name = "quit-waits-fixture"
	done := make(chan struct{})
	c.mu.Lock()
	c.starting[name] = done
	c.mu.Unlock()
	ended := make(chan struct{})
	if c.QuitStop(func() { close(ended) }) {
		t.Fatal("the quit stop answered that the application exits while a start that began before it was in flight")
	}
	// Each record that the start buffer takes wakes this wait for the record of the wait of the quit stop.
	for {
		found, appended := func() (bool, chan struct{}) {
			records.Lock()
			defer records.Unlock()
			for _, fields := range tracesOf(t, "host.record.info") {
				if fields["where"] == "sidecar "+name && fields["text"] == "the stop waits for its start" {
					return true, nil
				}
			}
			if records.appended == nil {
				records.appended = make(chan struct{})
			}
			return false, records.appended
		}()
		if found {
			break
		}
		select {
		case <-appended:
		case <-ended:
			t.Fatal("the quit stop ended while a start that began before it was in flight")
		}
	}
	select {
	case <-ended:
		t.Fatal("the quit stop ended while a start that began before it was in flight")
	default:
	}
	// The start ends as a start after the stop ends: it registers nothing and ends the waits of the starts.
	c.mu.Lock()
	delete(c.starting, name)
	close(done)
	c.mu.Unlock()
	<-ended
	if !c.QuitStop(func() { t.Error("a quit after the end of the quit stop ran ended again") }) {
		t.Fatal("a quit after the end of the quit stop answered that the application does not exit")
	}
}

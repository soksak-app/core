//go:build linux

package linux

import (
	"flag"
	"fmt"
	"os"
	"strings"
	"sync/atomic"
	"syscall"
	"testing"
	"time"

	"github.com/wailsapp/wails/v3/pkg/application"
	"github.com/wailsapp/wails/v3/pkg/events"

	host "github.com/soksak-app/core/packages/host/go/src"
	"github.com/soksak-app/core/packages/host/go/src/platform"
	sampler "github.com/soksak-app/core/packages/host/go/tests/platform/linux"
	"github.com/soksak-app/core/packages/host/go/tests/platform/stallcheck"
	adapterplatform "github.com/soksak-app/core/packages/host/wailsv3/src/platform"
)

// TestMain runs the tests inside a running Wails application, whose windows the layer of Linux observes through the native library,
// as Run of the adapter runs it: with the run loop and the worker query of the main-thread protocol that the layer registered. It
// records the main thread for the sampler and blocks the asynchronous signals there before the application runs, as the host does;
// the application package of Wails locked the main goroutine to the main thread in its init. A run that only lists the tests runs
// no application. The application does not quit when the last window of a test closes, because Wails ends the process at the quit,
// which ends the tests that follow. Run of Wails does not return on Linux: after the quit, Wails shuts its services down and ends
// the process with the status of its main loop, so PostShutdown, which Wails calls just before that end, ends the process with the
// status of the tests.
func TestMain(m *testing.M) {
	flag.Parse()
	if flag.Lookup("test.list").Value.String() != "" {
		os.Exit(m.Run())
	}
	system, err := platform.Current()
	if err == nil {
		err = system.RequireMainThread()
	}
	if err == nil {
		err = sampler.CaptureMainThread()
	}
	if err == nil {
		err = system.BlockAsyncSignals()
	}
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	linux := adapterplatform.LinuxOptions()
	linux.DisableQuitOnLastWindowClosed = true
	var code atomic.Int32
	code.Store(1)
	app := application.New(application.Options{
		Name: "soksak-linux-layer-test", Linux: linux, PostShutdown: func() { os.Exit(int(code.Load())) },
	})
	app.Event.OnApplicationEvent(events.Common.ApplicationStarted, func(*application.ApplicationEvent) {
		go func() {
			result := int32(m.Run())
			if err := endWebProcesses(); err != nil {
				fmt.Fprintln(os.Stderr, "the end of the web processes of the tests failed:", err)
				result = 1
			}
			code.Store(result)
			app.Quit()
		}()
	})
	err = app.Run()
	fmt.Fprintln(os.Stderr, "the application of the tests returned from its run:", err)
	os.Exit(1)
}

// spin runs Go code for the duration, as the work that a main-thread step of the host runs.
func spin(duration time.Duration) {
	for start := time.Now(); time.Since(start) < duration; {
	}
}

// onMain runs work as one main-thread step through EnqueueUI and returns its error, as the host runs the calls that need the
// main thread.
func onMain(system platform.Platform, work func() error) error {
	result := make(chan error, 1)
	if err := system.EnqueueUI(func() { result <- work() }); err != nil {
		return err
	}
	return <-result
}

// stallCheck runs the stall check of the test support package with the stall watch of the host and the heartbeat of the platform.
// The support package cannot import the Go language host library, whose tests import it, so the watch is passed in.
func stallCheck(t *testing.T, system platform.Platform, sendInWait bool) (stallcheck.StallCheck, error) {
	return stallcheck.CheckStallWatch(sampler.Native{}, stallcheck.StallCheckOptions{
		Start: func(heartbeat func() (time.Duration, time.Duration), emit func(string)) func() {
			return host.StartStallWatch(host.StallWatchOptions{
				Heartbeat:  heartbeat,
				AwaitAwake: system.StallAwaitAwake,
				Schedule:   system.StallSchedule,
				Sample:     func(string) error { return nil },
				Folder:     t.TempDir(),
				EmitHost:   func(_ host.Level, name string, _ map[string]any) { emit(name) },
			})
		},
		Heartbeat:  host.StallHeartbeat(system),
		Step:       func(duration time.Duration) error { return onMain(system, func() error { spin(duration); return nil }) },
		Log:        t.Logf,
		SendInWait: sendInWait,
	})
}

// The main thread runs no code on a stack other than its own while the host runs its main-thread steps
// (docs/spec/hosts.md, main thread of the Wails host): the collector of a JavaScriptCore VM suspends the main thread with its signal,
// and a handler that finds the stack pointer outside the stack of the thread writes its frame below the stack pointer of Go. Each
// step runs its Go code on the worker of the main-thread protocol while the main thread waits in C.
// contract: host.main-thread.runs-no-code-outside-own-stack
func TestTheMainThreadRunsNoCodeOutsideItsOwnStack(t *testing.T) {
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	const rounds = 100
	const work = 2 * time.Millisecond
	entries := []struct {
		name  string
		drive func() error
	}{
		{"EnqueueUI", func() error {
			for range rounds {
				done := make(chan struct{})
				if err := system.EnqueueUI(func() { spin(work); close(done) }); err != nil {
					return err
				}
				<-done
			}
			return nil
		}},
		{"application.InvokeSync", func() error {
			for range rounds {
				application.InvokeSync(func() { spin(work) })
			}
			return nil
		}},
		// An injected level runs the callback of the memory pressure source inside the call that the step makes. The source of
		// Linux also reports the memory pressure of the system (memory_pressure.c), so the callback never blocks the worker: it
		// keeps up to 64 reports that no step reads and counts the rest, and a step waits for the report of its level. The steps
		// inject critical and normal in turn, because the source reports only a change of its level and ignores a warn trigger of
		// the system for 2.2 s after a critical one, so each injected level is a change.
		{"memory pressure callback", func() error {
			reported := make(chan string, 64)
			var unread atomic.Uint64
			if err := onMain(system, func() error {
				return system.OnMemoryPressure(func(level string, _ uint64) {
					spin(work)
					select {
					case reported <- level:
					default:
						unread.Add(1)
					}
				})
			}); err != nil {
				return err
			}
			levels := [2]string{"critical", "normal"}
			var others []string
			for round := range rounds {
				level := levels[round%2]
				if err := onMain(system, func() error { return system.InjectMemoryPressure(level) }); err != nil {
					return err
				}
				for got := <-reported; got != level; got = <-reported {
					others = append(others, got)
				}
			}
			if dropped := unread.Load(); dropped > 0 {
				return fmt.Errorf("the source made %d reports beyond the 64 that the test keeps", dropped)
			}
			if len(others) > 0 {
				t.Logf("memory pressure: the source also reported %s", strings.Join(others, ", "))
			}
			return nil
		}},
		// The stall watch of the host over the default main context (docs/spec/host-contract.md,
		// host.stall.waiting-run-loop-takes-no-heartbeat): its heartbeats are answered by the polls of the context, and through a
		// wait it sends nothing.
		{"stall heartbeat", func() error {
			check, err := stallCheck(t, system, false)
			if err != nil {
				return err
			}
			return check.Err()
		}},
		// The kernel delivers a signal that is sent to the process to a thread that does not block it, and the Go signal handler
		// runs on the signal stack of its thread, which the Go heap holds. The main thread waits in its main context while a
		// goroutine sends SIGCHLD and SIGURG to the process.
		{"asynchronous signals", func() error {
			pid := os.Getpid()
			for start := time.Now(); time.Since(start) < time.Second; {
				for _, signal := range []syscall.Signal{syscall.SIGCHLD, syscall.SIGURG} {
					if err := syscall.Kill(pid, signal); err != nil {
						return fmt.Errorf("sending %v: %w", signal, err)
					}
				}
				time.Sleep(50 * time.Microsecond)
			}
			return nil
		}},
	}
	if err := sampler.StartSampler(); err != nil {
		t.Fatal(err)
	}
	var driveErrors []string
	// The time of each entry tells where a slow run spent its time.
	durations := make([]time.Duration, len(entries))
	for phase, entry := range entries {
		sampler.SetPhase(phase)
		start := time.Now()
		if err := entry.drive(); err != nil {
			driveErrors = append(driveErrors, fmt.Sprintf("%s: %v", entry.name, err))
		}
		durations[phase] = time.Since(start)
	}
	sampler.SetPhase(-1)
	counts, err := sampler.StopSampler()
	if err != nil {
		t.Fatal(err)
	}
	if len(driveErrors) > 0 {
		t.Fatalf("driving the entry points failed: %s", strings.Join(driveErrors, "; "))
	}
	low, high := sampler.StackBounds()
	var report []string
	outside := false
	for phase, entry := range entries {
		count := counts[phase]
		if count.Samples == 0 {
			t.Fatalf("%s: the sampler took no sample", entry.name)
		}
		line := fmt.Sprintf("%s: %d of %d samples outside in %v", entry.name, count.Outside, count.Samples, durations[phase].Round(time.Millisecond))
		if count.Outside > 0 {
			outside = true
			line += fmt.Sprintf(" (first stack pointer %#x)", count.FirstOutside)
		}
		report = append(report, line)
	}
	if outside {
		t.Fatalf("the main thread ran outside its stack [%#x, %#x]: %s", low, high, strings.Join(report, "; "))
	}
	t.Logf("stack [%#x, %#x]: %s", low, high, strings.Join(report, "; "))
}

// A watch that sends a heartbeat into a wait of the default main context fails the stall check through the count of its sends into
// a wait and through the wake that its send causes, while the judgment of the waits that the heartbeats read alone does not see it:
// the context wakes from the send and waits again, so the next heartbeat reads a later wait.
// contract: host.main-thread.stall-check-fails-a-send-into-a-wait
func TestAHeartbeatSentIntoAWaitFailsTheStallCheck(t *testing.T) {
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	check, err := stallCheck(t, system, true)
	if err != nil {
		t.Fatal(err)
	}
	if check.SentInWait == nil {
		t.Error("the stall check counts no send into a wait of a watch that sent one")
	}
	if check.WokeByWatch == nil {
		t.Error("the stall check finds no wake that ended a wait into which the watch sent")
	}
	t.Logf("the judgment of the waits that the heartbeats read: %v", check.SameWait)
}

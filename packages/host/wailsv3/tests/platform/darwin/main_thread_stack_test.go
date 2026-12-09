//go:build darwin

package darwin

import (
	"fmt"
	"os"
	"runtime"
	"strings"
	"syscall"
	"testing"
	"time"

	"github.com/wailsapp/wails/v3/pkg/application"
	"github.com/wailsapp/wails/v3/pkg/events"

	host "github.com/soksak-app/core/packages/host/go/src"
	"github.com/soksak-app/core/packages/host/go/src/platform"
	sampler "github.com/soksak-app/core/packages/host/go/tests/platform/darwin"
	"github.com/soksak-app/core/packages/host/go/tests/platform/stallcheck"
	adapterplatform "github.com/soksak-app/core/packages/host/wailsv3/src/platform"
	// The macOS layer starts the main-thread protocol of the native library, which the steps below run through.
	_ "github.com/soksak-app/core/packages/host/wailsv3/src/platform/darwin"
)

// An init function runs on the main thread, and the lock keeps the main goroutine there, so TestMain runs the application on
// the main thread as the host does.
func init() { runtime.LockOSThread() }

// TestMain blocks the asynchronous signals on the main thread and runs the application of the framework there, as the host
// does, with the run loop and the worker query of the main-thread protocol that the layer registered, without a window and with
// the prohibited activation policy, so it takes no activation and shows no Dock icon. The tests start when the application
// finished launching, and the process ends with their status.
func TestMain(m *testing.M) {
	system, err := platform.Current()
	if err == nil {
		err = system.RequireMainThread()
	}
	if err == nil {
		err = InstallTestSupport()
	}
	if err == nil {
		err = sampler.CaptureMainThread()
	}
	// The host blocks the asynchronous signals on the main thread before the application runs.
	if err == nil {
		err = system.BlockAsyncSignals()
	}
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	// The application runs inside the run loop of the main-thread protocol that the layer registered, as Run of the adapter runs it.
	mac := adapterplatform.MacOptions()
	mac.ActivationPolicy, mac.DisableActivationOnLaunch = application.ActivationPolicyProhibited, true
	app := application.New(application.Options{Name: "soksak-main-thread-test", Mac: mac})
	app.Event.OnApplicationEvent(events.Mac.ApplicationDidFinishLaunching, func(*application.ApplicationEvent) {
		go func() { os.Exit(m.Run()) }()
	})
	// With the run loop of the protocol Run does not return: the end of the tests ends the process.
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
// (docs/spec/hosts.md, main thread of the Wails host): the collector of a JavaScriptCore VM copies the stack of the main thread from
// its stack pointer to the origin of its stack, and a stack pointer outside that stack ends the process.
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
		// The Dock menu item runs the exported callback of the Dock menu from the action of the menu.
		{"Dock menu callback", func() error {
			opened := make(chan struct{})
			if err := onMain(system, func() error {
				return system.InstallDock("app.soksak.wails", "Open a Window", func() { spin(work); opened <- struct{}{} }, func(string) {})
			}); err != nil {
				return err
			}
			for range rounds {
				if err := onMain(system, func() error { return system.DockSelect("Open a Window") }); err != nil {
					return err
				}
				<-opened
			}
			return nil
		}},
		// An injected level runs the exported callback of the memory pressure source inside the call that the step makes.
		{"memory pressure callback", func() error {
			reported := make(chan string, 1)
			if err := onMain(system, func() error {
				return system.OnMemoryPressure(func(level string, _ uint64) { spin(work); reported <- level })
			}); err != nil {
				return err
			}
			levels := [2]string{"warn", "normal"}
			for round := range rounds {
				level := levels[round%2]
				if err := onMain(system, func() error { return system.InjectMemoryPressure(level) }); err != nil {
					return err
				}
				if got := <-reported; got != level {
					return fmt.Errorf("the source reported %s for the injected level %s", got, level)
				}
			}
			return nil
		}},
		// The stall watch of the host over the main run loop (docs/spec/host-contract.md,
		// host.stall.waiting-run-loop-takes-no-heartbeat): its heartbeats are answered on the main thread, and through a wait it
		// sends nothing.
		{"stall heartbeat", func() error {
			check, err := stallCheck(t, system, false)
			if err != nil {
				return err
			}
			return check.Err()
		}},
		// The kernel delivers a signal that is sent to the process to a thread that does not block it, the main thread among
		// them, and the Go signal handler runs on the signal stack of its thread, which the Go heap holds. The main thread
		// waits in its run loop while a goroutine sends SIGCHLD and SIGURG to the process.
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

// A watch that sends a heartbeat into a wait of the main run loop fails the stall check through the count of its sends into a wait
// and through the wake that its send causes, while the judgment of the waits that the heartbeats read alone does not see it: the
// run loop wakes from the send and waits again, so the next heartbeat reads a later wait.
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

// The cause of a quit is stored before the quit runs, and the record of an exit request names where the quit came from.
package host_test

import (
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"os"
	"os/exec"
	"path/filepath"
	"reflect"
	"strings"
	"testing"
	"testing/fstest"

	host "github.com/soksak-app/core/packages/host/go/src"
	"github.com/soksak-app/core/packages/host/go/src/platform"
	testplatform "github.com/soksak-app/core/packages/host/go/tests/platform"
	"github.com/soksak-app/core/packages/host/go/tests/support"
	sok "github.com/soksak-app/core/packages/sok/go/src"
)

// contract: log.closed.cause-before-quit
func TestAQuitStoresItsCauseBeforeItRuns(t *testing.T) {
	log := support.UseEventLog(t)
	var fields any
	host.QuitWithCause("quit-command", host.HostQuitSource("quit-command"), func() {
		if err := log.Flush(); err != nil {
			t.Fatal(err)
		}
		for _, event := range readEventLog(t, log.Path()) {
			if event["event"] == "log.closed" {
				fields = event["fields"]
			}
		}
	})
	if cause, _ := fields.(map[string]any); cause == nil || cause["cause"] != "quit-command" {
		t.Fatalf("log.closed before quit = %v, want the cause quit-command", fields)
	}
}

// contract: log.closed.exit-request-source
// The record of an exit request names where the quit came from: an Apple event with its sender, a signal with its sender, a quit
// of the host itself with its request, or the framework with the type of the current event when no part of the host asked for
// the quit. Every record carries the windows that the host held and the windows that were ready.
func TestTheExitRequestNamesTheSourceOfItsQuit(t *testing.T) {
	log := support.UseEventLog(t)
	// A quit that names its source reads no current event: a test fails when it asks for one.
	noMenu := func() int {
		t.Error("the exit request read the current event although its quit named a source")
		return -1
	}
	host.QuitWithCause("quit-request", host.AppleEventQuitSource(77, "com.apple.dt.Xcode"), func() { host.EmitExitRequest(2, 1, noMenu) })
	host.QuitWithCause("update", host.HostQuitSource("update"), func() { host.EmitExitRequest(2, 1, noMenu) })
	var state host.Quit
	host.QuitFromSignal(&state, 15, 88, func() { host.EmitExitRequest(2, 1, noMenu) })
	host.QuitWithCause("quit-request", host.AppleEventQuitSource(0, ""), func() { host.EmitExitRequest(2, 1, noMenu) })
	// A quit that no part of the host asked for came from the framework, named by the current event.
	host.EmitExitRequest(2, 1, func() int { return 10 })
	host.EmitExitRequest(0, 0, func() int { return -1 })
	if err := log.Flush(); err != nil {
		t.Fatal(err)
	}
	var got []map[string]any
	for _, event := range readEventLog(t, log.Path()) {
		if fields, _ := event["fields"].(map[string]any); event["event"] == "log.closed" && fields["cause"] == "exit-request" {
			got = append(got, fields)
		}
	}
	want := []map[string]any{
		{"cause": "exit-request", "source": "apple-event", "sender_pid": float64(77), "sender": "com.apple.dt.Xcode", "windows": float64(2), "ready": float64(1)},
		{"cause": "exit-request", "source": "host", "request": "update", "windows": float64(2), "ready": float64(1)},
		{"cause": "exit-request", "source": "signal", "signal": float64(15), "sender_pid": float64(88), "windows": float64(2), "ready": float64(1)},
		{"cause": "exit-request", "source": "apple-event", "windows": float64(2), "ready": float64(1)},
		{"cause": "exit-request", "source": "framework", "event_type": float64(10), "windows": float64(2), "ready": float64(1)},
		{"cause": "exit-request", "source": "framework", "windows": float64(0), "ready": float64(0)},
	}
	if !reflect.DeepEqual(got, want) {
		t.Fatalf("exit requests = %v, want %v", got, want)
	}
	if !state.Active() {
		t.Fatal("a quit of a signal did not begin the quit state")
	}
}

// contract: log.closed.startup-failure-source
// A failed startup step ends the process with the status 1 after its exit request names the cause startup-failure, the host, the step
// and the text of its error. The error text names its step once, and the failure is written to the application log as an error record.
func TestAStartupFailureQuitNamesItsStepAndError(t *testing.T) {
	log := support.UseEventLog(t)
	failure := errors.New("system notifications: system notifications require the process to run from an application bundle")
	var statuses []int
	host.StartupFailure("system notifications", failure, func(status int) { statuses = append(statuses, status) })
	if !reflect.DeepEqual(statuses, []int{1}) {
		t.Fatalf("the exit statuses of the startup failure = %v, want [1]", statuses)
	}
	if err := log.Flush(); err != nil {
		t.Fatal(err)
	}
	var exitRequest map[string]any
	var errorRecord map[string]any
	for _, event := range readEventLog(t, log.Path()) {
		fields, _ := event["fields"].(map[string]any)
		if event["event"] == "log.closed" && fields["cause"] == "exit-request" {
			exitRequest = fields
		}
		if event["event"] == "host.record.error" && fields["site"] != nil && fields["text"] == failure.Error() {
			errorRecord = fields
		}
	}
	want := map[string]any{"cause": "exit-request", "source": "host", "request": "startup-failure", "step": "system notifications",
		"error": failure.Error(), "windows": float64(0), "ready": float64(0)}
	if !reflect.DeepEqual(exitRequest, want) {
		t.Fatalf("exit request = %v, want %v", exitRequest, want)
	}
	if errorRecord == nil {
		t.Fatalf("the application log holds no error record with the text %q", failure.Error())
	}
}

// contract: startup.failure.names-step-and-error
func TestAStartupFailureWritesItsStepAndErrorToStandardError(t *testing.T) {
	support.UseEventLog(t)
	failure := errors.New("system notifications: system notifications require the process to run from an application bundle")
	read, write, err := os.Pipe()
	if err != nil {
		t.Fatal(err)
	}
	saved := os.Stderr
	os.Stderr = write
	host.StartupFailure("system notifications", failure, func(int) {})
	os.Stderr = saved
	if err := write.Close(); err != nil {
		t.Fatal(err)
	}
	out, err := io.ReadAll(read)
	if err != nil {
		t.Fatal(err)
	}
	if want := "startup: " + failure.Error() + "\n"; string(out) != want {
		t.Fatalf("standard error of the startup failure = %q, want %q", out, want)
	}
}

// terminationChild is the environment variable that tells that the process is a child process.
const terminationChild = "SOKSAK_TERMINATION_CHILD"

// terminationStart is the environment variable that names the configuration folder of a child that runs the start of the host.
const terminationStart = "SOKSAK_TERMINATION_START"

// terminationDirectory is the environment variable that names the configuration folder of the child that records its end.
const terminationDirectory = "SOKSAK_TERMINATION_DIRECTORY"

// contract: termination.signal.first-requests-quit-second-ends-process
func TestTerminationSignalRequestsQuitOnceAndTheNextEndsTheProcess(t *testing.T) {
	if os.Getenv(terminationChild) != "" {
		terminate()
		return
	}
	command := exec.Command(os.Args[0], "-test.run=^TestTerminationSignalRequestsQuitOnceAndTheNextEndsTheProcess$")
	command.Env = append(os.Environ(), terminationChild+"=1")
	testplatform.PrepareQuitRequest(command)
	// The child waits while it reads standard input. The parent keeps the writing side open, so it does not end without a signal.
	stdin, err := command.StdinPipe()
	if err != nil {
		t.Fatal(err)
	}
	defer stdin.Close()
	output, err := command.Output()
	var exit *exec.ExitError
	if !errors.As(err, &exit) {
		t.Fatalf("child ended with %v, output %q", err, output)
	}
	if !testplatform.EndedByQuitRequest(exit.ProcessState) || string(output) != "quit requested\n" {
		t.Fatalf("child status %v, output %q", exit.ProcessState, output)
	}
}

// terminate receives the termination signal twice. The first signal calls quit and the second signal ends the process.
func terminate() {
	quit := make(chan struct{})
	if err := host.OnTermination(&host.Quit{}, func() { close(quit) }); err != nil {
		fmt.Println(err)
		os.Exit(2)
	}
	self, err := os.FindProcess(os.Getpid())
	if err != nil {
		fmt.Println(err)
		os.Exit(2)
	}
	if err := testplatform.RequestQuit(self); err != nil {
		fmt.Println(err)
		os.Exit(2)
	}
	<-quit
	fmt.Println("quit requested")
	if err := testplatform.RequestQuit(self); err != nil {
		fmt.Println(err)
		os.Exit(2)
	}
	os.Stdin.Read(make([]byte, 1))
	fmt.Println("the second signal did not end the process")
	os.Exit(3)
}

// contract: termination.signal.first-requests-quit-second-ends-process
// The host waits for the start of the application before it requests the quit of a signal, so the start ends that wait.
func TestATerminationSignalAfterTheStartQuitsTheFramework(t *testing.T) {
	directory := t.TempDir()
	command := exec.Command(os.Args[0])
	// The start makes the socket folder `soksak` in the temporary folder of the child and keeps it, so the child gets a folder of the test.
	command.Env = append(os.Environ(), terminationStart+"="+directory, "TMPDIR="+support.SocketParent(t))
	testplatform.PrepareQuitRequest(command)
	output, err := command.Output()
	if err == nil && string(output) == "quit requested\n" {
		return
	}
	// The start moves the standard error of the child to the files of its logs folder.
	files, failure := filepath.Glob(filepath.Join(directory, "logs", "host-*.[sc]*"))
	if failure != nil {
		t.Fatal(failure)
	}
	for _, file := range files {
		text, failure := os.ReadFile(file)
		if failure != nil {
			t.Fatal(failure)
		}
		t.Logf("%s: %s", filepath.Base(file), text)
	}
	t.Fatalf("child ended with %v, output %q", err, output)
}

// quitAfterTheStart runs the start of the host with quitFramework, delivers the termination signal and reports whether the
// framework received the quit. TestMain calls it while the main thread runs the main loop of the system, and the start of the host
// runs on the thread that starts a host on the platform.
func quitAfterTheStart(directory string) {
	quit := make(chan struct{})
	var session *host.Session
	testplatform.OnHostStartThread(func() {
		var err error
		session, err = host.Prepare(quitFramework{quit: quit}, startAssets(), host.Options{ConfigDir: directory})
		if err != nil {
			fmt.Println(err)
			os.Exit(2)
		}
		if err := session.Open(); err != nil {
			fmt.Println(err)
			os.Exit(2)
		}
		session.Started()[0]()
	})
	defer testplatform.OnHostStartThread(session.End)
	self, err := os.FindProcess(os.Getpid())
	if err == nil {
		err = testplatform.RequestQuit(self)
	}
	if err != nil {
		fmt.Println(err)
		return
	}
	// A framework that receives no quit leaves the child waiting, and the check of its parent stops at the limit of its runner.
	<-quit
	fmt.Println("quit requested")
}

// startAssets are the files of the frontend that the start of the host reads.
func startAssets() fstest.MapFS {
	return fstest.MapFS{
		"frontend/background.js":                            {},
		"frontend/modules/@soksak/plugin-api/view-start.js": {},
		"frontend/view-imports.json":                        {Data: []byte("{}")},
	}
}

// quitFramework is the framework of the start of the host without an application. A step of the main thread is a native call that
// needs the application, so it does not run. It names the application of the host of the linked sok command, because the start
// takes the identifier of the application of its framework (docs/spec/projects.md#persistence).
type quitFramework struct {
	host.Framework
	quit chan struct{}
}

func (quitFramework) ApplicationName() string { return sok.Application }
func (quitFramework) MainPage() bool          { return true }
func (quitFramework) DisplayName() string     { return "Test" }
func (quitFramework) Step(func())             {}

func (quitFramework) WindowButtons() host.WindowButtons { return nil }

func (quitFramework) RecordSteps(func(host.StepRecord), func(uint64)) (func(), func(), error) {
	return nil, nil, nil
}

func (quitFramework) Post(func())               {}
func (quitFramework) SetMenu([]host.Menu) error { return nil }
func (f quitFramework) Quit()                   { close(f.quit) }

func (quitFramework) NewWindow(options host.WindowOptions) host.Frontend {
	return quitWindow{name: options.Name}
}

// quitWindow is a window that has no native window, as a window has before the application runs.
type quitWindow struct {
	host.Frontend
	name string
}

func (quitWindow) Frames() *host.WindowFrames             { return nil }
func (quitWindow) ID() uint                               { return 1 }
func (w quitWindow) Name() string                         { return w.name }
func (quitWindow) NativeWindow() platform.Window          { return 0 }
func (quitWindow) OnWindowEvent(host.WindowEvent, func()) {}
func (quitWindow) OnClosing(func() bool)                  {}
func (quitWindow) IsFocused() bool                        { return false }
func (quitWindow) Emit(string, ...any)                    {}

// contract: log.closed.signal-before-quit
func TestTerminationSignalRecordsLogClosedBeforeQuit(t *testing.T) {
	if os.Getenv(terminationChild) != "" {
		recordClosedOnSignal(t, os.Getenv(terminationDirectory))
		return
	}
	directory := t.TempDir()
	command := exec.Command(os.Args[0], "-test.run=^TestTerminationSignalRecordsLogClosedBeforeQuit$")
	command.Env = append(os.Environ(), terminationChild+"=1", terminationDirectory+"="+directory)
	testplatform.PrepareQuitRequest(command)
	output, err := command.Output()
	if err != nil {
		t.Fatalf("child ended with %v, output %q", err, output)
	}
	if !strings.Contains(string(output), fmt.Sprintf(`log.closed: {"cause":"signal","signal":%d}`, testplatform.QuitRequestSignal)) {
		t.Fatalf("output %q", output)
	}
}

// recordClosedOnSignal receives the termination signal of the child, which stores its event log with the default policy.
// The record of the signal is stored before quit is requested, so it is in the log when quit has been requested.
func recordClosedOnSignal(t *testing.T, directory string) {
	log, err := host.StartEventLog(support.EventLogOptions(directory))
	if err != nil {
		t.Fatal(err)
	}
	host.UseHostEventLog(log)
	quit := make(chan struct{})
	if err := host.OnTermination(&host.Quit{}, func() { close(quit) }); err != nil {
		t.Fatal(err)
	}
	self, err := os.FindProcess(os.Getpid())
	if err != nil {
		t.Fatal(err)
	}
	if err := testplatform.RequestQuit(self); err != nil {
		t.Fatal(err)
	}
	<-quit
	if err := log.Flush(); err != nil {
		t.Fatal(err)
	}
	host.UseHostEventLog(nil)
	log.Close()
	for _, event := range support.ReadEvents(t, log.Path()) {
		if event["event"] == "log.closed" {
			fields, err := json.Marshal(event["fields"])
			if err != nil {
				t.Fatal(err)
			}
			fmt.Printf("log.closed: %s\n", fields)
			return
		}
	}
	fmt.Println("log.closed: none")
}

// contract: termination.signal.begins-the-quit-state
// The first termination signal begins the quit state before it requests the quit, so the end of a page process during that quit
// writes no error line (docs/spec/hosts.md#process-lifecycle).
func TestTerminationSignalBeginsTheQuitStateBeforeQuit(t *testing.T) {
	if os.Getenv(terminationChild) != "" {
		quitDuringSignal()
		return
	}
	command := exec.Command(os.Args[0], "-test.run=^TestTerminationSignalBeginsTheQuitStateBeforeQuit$")
	command.Env = append(os.Environ(), terminationChild+"=1")
	testplatform.PrepareQuitRequest(command)
	output, err := command.Output()
	var exit *exec.ExitError
	if err == nil {
		return
	}
	if !errors.As(err, &exit) {
		t.Fatalf("child ended with %v, output %q", err, output)
	}
	t.Fatalf("child status %v, output %q", exit.Sys(), output)
}

// quitDuringSignal delivers the termination signal and then reports whether the end of a page process during that quit is written.
func quitDuringSignal() {
	var state host.Quit
	quit := make(chan struct{})
	if err := host.OnTermination(&state, func() { close(quit) }); err != nil {
		fmt.Println(err)
		os.Exit(2)
	}
	self, err := os.FindProcess(os.Getpid())
	if err != nil {
		fmt.Println(err)
		os.Exit(2)
	}
	if err := testplatform.RequestQuit(self); err != nil {
		fmt.Println(err)
		os.Exit(2)
	}
	<-quit
	if place, text, reported := host.PageProcessEnded("main", state.Active()); reported {
		fmt.Printf("the end of a page process during the quit is written: %s\n", host.ErrorLine(place, text))
		os.Exit(3)
	}
	fmt.Println("quit requested")
	os.Exit(0)
}

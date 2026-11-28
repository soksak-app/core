// The cause of a quit is stored before the quit runs, and the record of an exit request names where the quit came from.
package host_test

import (
	"errors"
	"reflect"
	"testing"

	host "github.com/soksak-app/core/packages/host/go/src"
	"github.com/soksak-app/core/packages/host/go/tests/support"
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
// A failed startup step ends the application with the cause startup-failure. The exit request names the host, the step and the text
// of its error, and the failure is written to the application log as an error record of the startup.
func TestAStartupFailureQuitNamesItsStepAndError(t *testing.T) {
	log := support.UseEventLog(t)
	noMenu := func() int {
		t.Error("the exit request read the current event although its quit named a source")
		return -1
	}
	failure := errors.New("system notifications require the process to run from an application bundle")
	quits := 0
	host.StartupFailure("system notifications", failure, func() {
		quits++
		host.EmitExitRequest(2, 0, noMenu)
	})
	if quits != 1 {
		t.Fatalf("the startup failure ran the quit %d times, want 1", quits)
	}
	if err := log.Flush(); err != nil {
		t.Fatal(err)
	}
	var exitRequest map[string]any
	var closedCause any
	var errorRecord map[string]any
	for _, event := range readEventLog(t, log.Path()) {
		fields, _ := event["fields"].(map[string]any)
		if event["event"] == "log.closed" && fields["cause"] == "exit-request" {
			exitRequest = fields
		}
		if event["event"] == "log.closed" && fields["cause"] == "startup-failure" {
			closedCause = fields["cause"]
		}
		if event["event"] == "host.record.error" && fields["where"] == "startup" {
			errorRecord = fields
		}
	}
	if closedCause == nil {
		t.Fatal("no log.closed record of the cause startup-failure")
	}
	want := map[string]any{"cause": "exit-request", "source": "host", "request": "startup-failure", "step": "system notifications",
		"error": failure.Error(), "windows": float64(2), "ready": float64(0)}
	if !reflect.DeepEqual(exitRequest, want) {
		t.Fatalf("exit request = %v, want %v", exitRequest, want)
	}
	if errorRecord == nil || errorRecord["text"] != "system notifications: "+failure.Error() {
		t.Fatalf("the application log holds the startup error %v, want the text of the failed step", errorRecord)
	}
}

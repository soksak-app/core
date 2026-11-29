package adapter_test

// The windowed page-wire producer of the Wails host (docs/spec/cases/page-wire/README.md#producer-runs). The test process starts a child
// process of this test binary, which runs the application with the workbench page in a window. The child writes each call of the page
// as a line `call <json>` on its standard output and ends when its standard input ends.

import (
	"bufio"
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"io"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"
	"time"

	host "github.com/soksak-app/core/packages/host/go/src"
	"github.com/soksak-app/core/packages/host/go/src/platform"
	"github.com/soksak-app/core/packages/host/go/tests/pagewire"
	adapter "github.com/soksak-app/core/packages/host/wailsv3/src"
	"github.com/wailsapp/wails/v3/pkg/application"
)

// windowedChildHelper selects the child process of the windowed producer; its value is unused.
const windowedChildHelper = "SOKSAK_WAILSV3_WINDOW_HELPER"

// windowedChildFrontend names the directory whose frontend/ folder is the asset root of the child, the directory that
// apps/wailsv3/src holds after the frontend is staged.
const windowedChildFrontend = "SOKSAK_WAILSV3_WINDOW_FRONTEND"

// windowedFirstCallLimit bounds the wait for the first call line of the child, so a child that writes no call fails the check.
const windowedFirstCallLimit = 20 * time.Second

// windowedChildEndLimit bounds the wait for the child to end after its input ended.
const windowedChildEndLimit = 10 * time.Second

// bundledWindowedChild copies the test binary into an application bundle and returns the executable of the bundle. The notification
// center of the host starts only in a bundled process: outside a bundle the host ends the application with the error
// "system notifications require the process to run from an application bundle" before the window shows its page.
func bundledWindowedChild(t *testing.T) string {
	executable, err := os.Executable()
	if err != nil {
		t.Fatal(err)
	}
	image, err := os.ReadFile(executable)
	if err != nil {
		t.Fatal(err)
	}
	macos := filepath.Join(t.TempDir(), "windowed-child.app", "Contents", "MacOS")
	if err := os.MkdirAll(macos, 0o755); err != nil {
		t.Fatal(err)
	}
	program := filepath.Join(macos, "windowed-child")
	if err := os.WriteFile(program, image, 0o755); err != nil {
		t.Fatal(err)
	}
	const plist = `<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleExecutable</key><string>windowed-child</string>
  <key>CFBundleIdentifier</key><string>app.soksak.test.windowed-child</string>
  <key>CFBundleName</key><string>windowed-child</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleVersion</key><string>1</string>
  <key>CFBundleShortVersionString</key><string>1.0</string>
</dict>
</plist>
`
	if err := os.WriteFile(filepath.Join(macos, "..", "Info.plist"), []byte(plist), 0o600); err != nil {
		t.Fatal(err)
	}
	return program
}

// TestMain runs the child process of the windowed producer when its helper variable is set, and the tests otherwise.
func TestMain(m *testing.M) {
	if os.Getenv(windowedChildHelper) != "" {
		runWindowedChild()
	}
	os.Exit(m.Run())
}

// runWindowedChild runs the application of the host with the workbench page as the main thread does in apps/wailsv3/src/main.go, and
// ends when its standard input ends.
func runWindowedChild() {
	// The observers of the activations count from the start of the child, before the host creates its window.
	system, err := platform.Current()
	if err == nil {
		err = system.ObserveActivity()
	}
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(2)
	}
	go readCommands(os.Stdin)
	options, err := host.ParseArguments(os.Args[1:])
	if err == nil {
		err = host.ApplyArguments(options)
	}
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(2)
	}
	frontend := os.Getenv(windowedChildFrontend)
	adapter.RecordCallsTo(os.Stdout)
	host.ExitOnFailure(adapter.Run(os.DirFS(frontend), options))
	os.Exit(0)
}

// readCommands runs each command line of the standard input of the child and ends the child when the input ends. A line that is not a
// command line ends the child with status 2 after its error is written to the standard error. A command that the page refuses is
// written to the standard error, and the page records its reply as the call exposureReply.
func readCommands(input io.Reader) {
	scanner := bufio.NewScanner(input)
	for scanner.Scan() {
		line := scanner.Text()
		if line == "focus" {
			if err := focusWindow(); err != nil {
				fmt.Fprintln(os.Stderr, err)
				os.Exit(2)
			}
			fmt.Fprintln(os.Stdout, "focused")
			continue
		}
		if line == "state" {
			if err := writeState(); err != nil {
				fmt.Fprintln(os.Stderr, err)
				os.Exit(2)
			}
			continue
		}
		if strings.HasPrefix(line, "notice ") {
			event, payload, err := parseNoticeLine(line)
			if err != nil {
				fmt.Fprintln(os.Stderr, err)
				os.Exit(2)
			}
			if err := runNotice(event, payload); err != nil {
				fmt.Fprintln(os.Stderr, err)
			}
			continue
		}
		name, params, err := parseCommandLine(line)
		if err != nil {
			fmt.Fprintln(os.Stderr, err)
			os.Exit(2)
		}
		if err := runCommand(name, params); err != nil {
			fmt.Fprintln(os.Stderr, err)
		}
	}
	if err := scanner.Err(); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(2)
	}
	// The application quits through its own shutdown, which flushes the event log of the child before the process ends.
	app := application.Get()
	if app == nil {
		fmt.Fprintln(os.Stderr, "the child ends its input before its application starts")
		os.Exit(2)
	}
	app.Quit()
}

// parseCommandLine decodes a line `command <json>` of the child into the name and the params of the command. Params default to an
// empty object.
func parseCommandLine(line string) (string, json.RawMessage, error) {
	rest, ok := strings.CutPrefix(line, "command ")
	if !ok {
		return "", nil, fmt.Errorf("the input line %q is not a command line", line)
	}
	var command struct {
		Name   string          `json:"name"`
		Params json.RawMessage `json:"params"`
	}
	if err := json.Unmarshal([]byte(rest), &command); err != nil {
		return "", nil, fmt.Errorf("the command line is not JSON: %w", err)
	}
	if command.Name == "" {
		return "", nil, fmt.Errorf("the command line names no command: %s", rest)
	}
	if len(command.Params) == 0 {
		command.Params = json.RawMessage("{}")
	}
	return command.Name, command.Params, nil
}

// runCommand runs the command name with params on the main page of the window of the child, and returns the failure of the request.
func runCommand(name string, params json.RawMessage) error {
	windows := application.Get().Window.GetAll()
	if len(windows) == 0 {
		return fmt.Errorf("the command %s has no window to run in", name)
	}
	if _, err := adapter.RunPageCommand(context.Background(), windows[0].Name(), name, params); err != nil {
		return fmt.Errorf("the command %s failed: %w", name, err)
	}
	return nil
}

// focusWindow focuses the window of the child, which activates the application and makes the window key, and returns when the
// application is active and the window is focused. The child has no event to wait for here, so it reads the two states until both hold
// or the limit ends; each read is a call of the platform interface.
func focusWindow() error {
	windows := application.Get().Window.GetAll()
	if len(windows) == 0 {
		return fmt.Errorf("the child has no window to focus")
	}
	focusable, ok := windows[0].(interface{ Focus() })
	if !ok {
		return fmt.Errorf("the window %s cannot be focused", windows[0].Name())
	}
	focusable.Focus()
	system, err := platform.Current()
	if err != nil {
		return err
	}
	deadline := time.Now().Add(windowedFirstCallLimit)
	for {
		active, err := system.ApplicationActive()
		if err != nil {
			return err
		}
		if active && windows[0].(interface{ IsFocused() bool }).IsFocused() {
			return nil
		}
		if time.Now().After(deadline) {
			return fmt.Errorf("the window %s was not focused within %v", windows[0].Name(), windowedFirstCallLimit)
		}
		time.Sleep(10 * time.Millisecond)
	}
}

// writeState writes the activation of the application and the focus of the window of the child as a line `state <json>`. The
// application is read through the platform interface, and the window through the window of the framework.
func writeState() error {
	activePlatform, err := platform.Current()
	if err != nil {
		return fmt.Errorf("the platform is not registered: %w", err)
	}
	active, err := activePlatform.ApplicationActive()
	if err != nil {
		return fmt.Errorf("the activation of the application: %w", err)
	}
	// Before Run creates the application, no window exists, and the reading holds only the activation of the application.
	focused, windows := false, 0
	if app := application.Get(); app != nil {
		all := app.Window.GetAll()
		windows = len(all)
		if windows > 0 {
			focusable, ok := all[0].(interface{ IsFocused() bool })
			if !ok {
				return fmt.Errorf("the window %s cannot report its focus", all[0].Name())
			}
			focused = focusable.IsFocused()
		}
	}
	state, err := json.Marshal(map[string]any{"application_active": active, "window_focused": focused, "windows": windows})
	if err != nil {
		return err
	}
	_, err = fmt.Fprintf(os.Stdout, "state %s\n", state)
	return err
}

// parseNoticeLine decodes a line `notice <json>` of the child into the event of the notice and its payload. The payload is empty when the
// line has no payload field, and the notice then has no argument.
func parseNoticeLine(line string) (string, json.RawMessage, error) {
	rest, ok := strings.CutPrefix(line, "notice ")
	if !ok {
		return "", nil, fmt.Errorf("the line of the child is %q, want a notice line", line)
	}
	var notice struct {
		Event   string          `json:"event"`
		Payload json.RawMessage `json:"payload"`
	}
	if err := json.Unmarshal([]byte(rest), &notice); err != nil {
		return "", nil, fmt.Errorf("decode the notice line %q: %w", line, err)
	}
	if notice.Event == "" {
		return "", nil, fmt.Errorf("the notice line %q has no event", line)
	}
	return notice.Event, notice.Payload, nil
}

// runNotice emits the notice to the listeners of the page of the first window: the page receives it as an event, with the payload as its
// single argument when the notice has a payload. A notice that a listener cancels is an error.
func runNotice(event string, payload json.RawMessage) error {
	windows := application.Get().Window.GetAll()
	if len(windows) == 0 {
		return fmt.Errorf("the notice %s has no window to reach", event)
	}
	emitter, ok := windows[0].(interface {
		EmitEvent(name string, data ...any) bool
	})
	if !ok {
		return fmt.Errorf("the window %s cannot emit the notice %s", windows[0].Name(), event)
	}
	var cancelled bool
	if len(payload) == 0 {
		cancelled = emitter.EmitEvent(event)
	} else {
		var value any
		if err := json.Unmarshal(payload, &value); err != nil {
			return fmt.Errorf("decode the payload of the notice %s: %w", event, err)
		}
		cancelled = emitter.EmitEvent(event, value)
	}
	if cancelled {
		return fmt.Errorf("the notice %s was cancelled", event)
	}
	return nil
}

// startWindowedChild starts the child with a disposable configuration directory whose log policy stores the debug level of every
// class. It returns the standard input of the child and the lines of its standard output. The child is ended when the check ends.
func startWindowedChild(t *testing.T) (io.WriteCloser, <-chan string) {
	return startWindowedChildWith(t, nil)
}

// startWindowedChildWith starts the child as startWindowedChild does, and writes the workspace of the case into the configuration
// directory before the child starts, so the page starts with the stored documents of the case.
func startWindowedChildWith(t *testing.T, workspace *pagewire.Workspace) (io.WriteCloser, <-chan string) {
	input, lines, _ := startWindowedChildIn(t, workspace)
	return input, lines
}

// startWindowedChildIn starts the child as startWindowedChildWith does, and returns the configuration directory of the child too.
func startWindowedChildIn(t *testing.T, workspace *pagewire.Workspace) (io.WriteCloser, <-chan string, string) {
	frontend, err := filepath.Abs("../src")
	if err != nil {
		t.Fatal(err)
	}
	configDir := t.TempDir()
	home := t.TempDir()
	settings := `{"format":1,"diagnostics.log":{"lifecycle":"debug","input":"debug","call":"debug","io":"debug","frame":"debug"}}`
	if err := os.WriteFile(filepath.Join(configDir, "settings.json"), []byte(settings), 0o600); err != nil {
		t.Fatal(err)
	}
	writeWorkspace(t, configDir, workspace)
	// The host of the child keeps its socket folder in the temporary folder (SocketDirectory), so the child takes a temporary folder of
	// its own. Its cleanup is registered before the cleanup that ends the child, so it removes the folder after the child ended.
	temporary, err := os.MkdirTemp("", "child-")
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() {
		if err := os.RemoveAll(temporary); err != nil {
			t.Errorf("the temporary folder of the child: %v", err)
		}
	})
	child := exec.Command(bundledWindowedChild(t), "--config-dir", configDir)
	child.Env = append(os.Environ(), windowedChildHelper+"=1", windowedChildFrontend+"="+frontend, "HOME="+home, "TMPDIR="+temporary)
	child.Stderr = os.Stderr
	input, err := child.StdinPipe()
	if err != nil {
		t.Fatal(err)
	}
	output, err := child.StdoutPipe()
	if err != nil {
		t.Fatal(err)
	}
	if err := child.Start(); err != nil {
		t.Fatal(err)
	}
	// A child that is still running when the check ends is ended here, so no process of the check remains.
	ended := make(chan error, 1)
	go func() { ended <- child.Wait() }()
	t.Cleanup(func() {
		_ = input.Close()
		select {
		case <-ended:
		case <-time.After(windowedChildEndLimit):
			_ = child.Process.Kill()
			<-ended
			t.Errorf("the child did not end within %v after its input ended", windowedChildEndLimit)
		}
	})
	lines := make(chan string)
	go func() {
		defer close(lines)
		scanner := bufio.NewScanner(output)
		for scanner.Scan() {
			lines <- scanner.Text()
		}
	}()
	return input, lines, configDir
}

// callLine is the record of one call line of the child: the name of the call, its payload and the failure of the reply, if any.
type callLine struct {
	Name    string          `json:"name"`
	Payload json.RawMessage `json:"payload"`
	Error   json.RawMessage `json:"error"`
}

// parseCallLine decodes a call line `call <json>` of the child.
func parseCallLine(t *testing.T, line string) callLine {
	t.Helper()
	if !strings.HasPrefix(line, "call ") {
		t.Fatalf("the line of the child is %q, want a call line", line)
	}
	var record callLine
	if err := json.Unmarshal([]byte(strings.TrimPrefix(line, "call ")), &record); err != nil {
		t.Fatalf("the call line is not JSON: %v", err)
	}
	return record
}

// TestTheWindowedChildWritesTheFirstCallOfThePage starts the child and waits for the first call of the page with an argument on the
// standard output of the child. The startup calls with no argument may come first in any order, so the check skips them.
func TestTheWindowedChildWritesTheFirstCallOfThePage(t *testing.T) {
	_, lines := startWindowedChild(t)
	deadline := time.After(windowedFirstCallLimit)
	for {
		select {
		case line, ok := <-lines:
			if !ok {
				t.Fatal("the child ended before it wrote a call with an argument")
			}
			record := parseCallLine(t, line)
			if len(bytes.TrimSpace(record.Payload)) == 0 || bytes.Equal(bytes.TrimSpace(record.Payload), []byte("null")) {
				continue
			}
			// The payload of a call line is the one argument of the call, which the case records as its payload, not the list of arguments.
			if !bytes.HasPrefix(bytes.TrimSpace(record.Payload), []byte("{")) && !bytes.HasPrefix(bytes.TrimSpace(record.Payload), []byte("\"")) {
				t.Fatalf("the payload of the call %s is %s, want the one argument of the call", record.Name, record.Payload)
			}
			return
		case <-deadline:
			t.Fatalf("the child wrote no call with an argument within %v", windowedFirstCallLimit)
		}
	}
}

// TestTheWindowedChildRunsACommandLine writes a command line to the standard input of the child and waits for the reply of the page to
// the command, which the child writes as the call exposureReply. The reply is a success: the page ran the declared command.
func TestTheWindowedChildRunsACommandLine(t *testing.T) {
	input, lines := startWindowedChild(t)
	// The host refuses an exposure request before the page reports ready (WindowReady), so the command follows that call.
	deadline := time.After(windowedFirstCallLimit)
	ready := false
	for !ready {
		select {
		case line, ok := <-lines:
			if !ok {
				t.Fatal("the child ended before the page reported ready")
			}
			ready = parseCallLine(t, line).Name == "windowReady"
		case <-deadline:
			t.Fatalf("the page reported no WindowReady within %v", windowedFirstCallLimit)
		}
	}
	if _, err := fmt.Fprintln(input, `command {"name":"core.notices.toggle","params":{}}`); err != nil {
		t.Fatal(err)
	}
	deadline = time.After(windowedFirstCallLimit)
	for {
		select {
		case line, ok := <-lines:
			if !ok {
				t.Fatal("the child ended before the page replied to the command")
			}
			record := parseCallLine(t, line)
			if record.Name != "exposureReply" {
				continue
			}
			if len(record.Error) > 0 {
				t.Fatalf("the reply of the page to the command is %s, want a result", record.Error)
			}
			if !bytes.Contains(record.Payload, []byte(`"result"`)) {
				t.Fatalf("the reply payload is %s, want the result of the command", record.Payload)
			}
			return
		case <-deadline:
			t.Fatalf("the child wrote no exposureReply within %v after the command", windowedFirstCallLimit)
		}
	}
}

// TestTheWindowedChildDeliversANoticeBeforeItsCommand writes a notice line to the child before a command line. The child delivers the
// notice to the page as an event and keeps reading, so the command still reaches the page and its reply is written.
func TestTheWindowedChildDeliversANoticeBeforeItsCommand(t *testing.T) {
	input, lines := startWindowedChild(t)
	deadline := time.After(windowedFirstCallLimit)
	ready := false
	for !ready {
		select {
		case line, ok := <-lines:
			if !ok {
				t.Fatal("the child ended before the page reported ready")
			}
			ready = parseCallLine(t, line).Name == "windowReady"
		case <-deadline:
			t.Fatalf("the page reported no WindowReady within %v", windowedFirstCallLimit)
		}
	}
	if _, err := fmt.Fprintln(input, `notice {"event":"theme","payload":"dark"}`); err != nil {
		t.Fatal(err)
	}
	if _, err := fmt.Fprintln(input, `command {"name":"core.notices.toggle","params":{}}`); err != nil {
		t.Fatal(err)
	}
	deadline = time.After(windowedFirstCallLimit)
	for {
		select {
		case line, ok := <-lines:
			if !ok {
				t.Fatal("the child ended after a notice line, which it must deliver and read on")
			}
			if parseCallLine(t, line).Name == "exposureReply" {
				return
			}
		case <-deadline:
			t.Fatalf("the child wrote no exposureReply within %v after the notice and the command", windowedFirstCallLimit)
		}
	}
}

// activationEvents counts the events of the native activity entrance that the child stored in its log: the activations of the application
// (native.app.activated) and the key changes of its windows (native.window.key).
type activationEvents struct {
	Application uint64
	WindowKey   uint64
}

// awaitChildEnd reads the lines of the child until the child ends, so its event log is flushed when it returns.
func awaitChildEnd(t *testing.T, lines <-chan string) {
	t.Helper()
	deadline := time.After(windowedFirstCallLimit)
	for {
		select {
		case _, ok := <-lines:
			if !ok {
				return
			}
		case <-deadline:
			t.Fatalf("the child did not end within %v", windowedFirstCallLimit)
		}
	}
}

// countActivationEvents counts the activation events of the log files of the configuration directory. A line that is not an event
// object fails the check, so a malformed log is not counted as no activation.
func countActivationEvents(t *testing.T, configDir string) activationEvents {
	t.Helper()
	files, err := filepath.Glob(filepath.Join(configDir, "logs", "*.jsonl"))
	if err != nil {
		t.Fatal(err)
	}
	var counts activationEvents
	for _, file := range files {
		data, err := os.ReadFile(file)
		if err != nil {
			t.Fatal(err)
		}
		for _, line := range strings.Split(strings.TrimSpace(string(data)), "\n") {
			if line == "" {
				continue
			}
			var event struct {
				Event string `json:"event"`
			}
			if err := json.Unmarshal([]byte(line), &event); err != nil {
				t.Fatalf("decode the event line %q of %s: %v", line, file, err)
			}
			switch event.Event {
			case "native.app.activated":
				counts.Application++
			case "native.window.key":
				counts.WindowKey++
			}
		}
	}
	return counts
}

func TestTheWindowedChildHasNoActivationInItsRun(t *testing.T) {
	input, lines, configDir := startWindowedChildIn(t, nil)
	deadline := time.After(windowedFirstCallLimit)
	ready := false
	for !ready {
		select {
		case line, ok := <-lines:
			if !ok {
				t.Fatal("the child ended before the page reported ready")
			}
			ready = parseCallLine(t, line).Name == "windowReady"
		case <-deadline:
			t.Fatalf("the page reported no WindowReady within %v", windowedFirstCallLimit)
		}
	}
	if err := input.Close(); err != nil {
		t.Fatal(err)
	}
	awaitChildEnd(t, lines)
	counts := countActivationEvents(t, configDir)
	if counts.Application != 0 {
		t.Fatalf("the application was activated %d times during the run: the run takes the focus of the person", counts.Application)
	}
	if counts.WindowKey != 0 {
		t.Fatalf("a window became key %d times during the run: the run takes the focus of the person", counts.WindowKey)
	}
}

// TestTheWindowedChildReportsAnActivationWhenItsWindowIsFocused is the detector of the test above: the child focuses its window, which
// activates the application and makes the window key, and the counts of the child must show both.
func TestTheWindowedChildReportsAnActivationWhenItsWindowIsFocused(t *testing.T) {
	input, lines, configDir := startWindowedChildIn(t, nil)
	deadline := time.After(windowedFirstCallLimit)
	ready := false
	for !ready {
		select {
		case line, ok := <-lines:
			if !ok {
				t.Fatal("the child ended before the page reported ready")
			}
			ready = parseCallLine(t, line).Name == "windowReady"
		case <-deadline:
			t.Fatalf("the page reported no WindowReady within %v", windowedFirstCallLimit)
		}
	}
	if _, err := fmt.Fprintln(input, "focus"); err != nil {
		t.Fatal(err)
	}
	focused := false
	deadline = time.After(windowedFirstCallLimit)
	for !focused {
		select {
		case line, ok := <-lines:
			if !ok {
				t.Fatal("the child ended before it focused its window")
			}
			focused = line == "focused"
		case <-deadline:
			t.Fatalf("the child reported no focus within %v", windowedFirstCallLimit)
		}
	}
	if err := input.Close(); err != nil {
		t.Fatal(err)
	}
	awaitChildEnd(t, lines)
	counts := countActivationEvents(t, configDir)
	if counts.Application == 0 || counts.WindowKey == 0 {
		t.Fatalf("the counts after the focus are %+v: the observers did not count the activation", counts)
	}
}

// TestTheWindowedChildNeverActivatesItsWindow reads the activation of the application and the focus of the window of the child at each
// point of the run: before the page reports ready, at the report, and after it. The run takes no focus of the person, so none of the
// readings is active or focused.
func TestTheWindowedChildNeverActivatesItsWindow(t *testing.T) {
	input, lines := startWindowedChild(t)
	states := 0
	readState := func(deadline <-chan time.Time) {
		if _, err := fmt.Fprintln(input, "state"); err != nil {
			t.Fatal(err)
		}
		for {
			select {
			case line, ok := <-lines:
				if !ok {
					t.Fatal("the child ended before it wrote its state")
				}
				text, isState := strings.CutPrefix(line, "state ")
				if !isState {
					continue
				}
				var state struct {
					ApplicationActive bool `json:"application_active"`
					WindowFocused     bool `json:"window_focused"`
				}
				if err := json.Unmarshal([]byte(text), &state); err != nil {
					t.Fatalf("decode the state %q: %v", text, err)
				}
				states++
				if state.ApplicationActive {
					t.Fatalf("reading %d: the application of the window is active: the run takes the focus of the person", states)
				}
				if state.WindowFocused {
					t.Fatalf("reading %d: the window of the run is focused: the run takes the focus of the person", states)
				}
				return
			case <-deadline:
				t.Fatalf("the child wrote no state within %v", windowedFirstCallLimit)
			}
		}
	}
	readState(time.After(windowedFirstCallLimit))
	deadline := time.After(windowedFirstCallLimit)
	ready := false
	for !ready {
		select {
		case line, ok := <-lines:
			if !ok {
				t.Fatal("the child ended before the page reported ready")
			}
			ready = parseCallLine(t, line).Name == "windowReady"
		case <-deadline:
			t.Fatalf("the page reported no WindowReady within %v", windowedFirstCallLimit)
		}
	}
	readState(time.After(windowedFirstCallLimit))
	for range 10 {
		readState(time.After(windowedFirstCallLimit))
	}
}

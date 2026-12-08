// Package sok is the command line of the soksak application (docs/spec/cli.md). It sends requests to the endpoint of a
// running application and prints the result as JSON.
package sok

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"math"
	"os"
	"os/signal"
	"path/filepath"
	"reflect"
	"sort"
	"strconv"
	"strings"
	"syscall"
	"time"
)

// Usage is the usage text.
const Usage = `usage: sok <command> [options]

commands:
  <declared command> [window] [--surface S] [--<parameter> VALUE]... [--params JSON]
                            A declared send command sends its text as one paste, which the sidecar brackets when the program enabled bracketed paste mode, and then the steer input of the session, Enter unless its open declared another, as a separate input after the reply of the paste; a declared sendnow command sends the paste and then the sendNow input that the open of the session declared, and refuses a session that declares none. Both refuse text that contains CR or LF and return only that the sidecar answered both inputs; confirm acceptance from the status of the input line and of the agent busy state, never by waiting with a timer.
  commands [window]
  windows
  exposures [window]
  describe [window] [--surface S] [--full] [--after KEY] [--limit N]
                            prints the description of the window in pages; --after takes the next key of a page
                            web pages: When a plugin of the window opens web addresses, such as browser, every web page that you open, test, play or check, a local server too, goes into a tab of that plugin first: open it with core.layout.open {card, plugin, params?}, go to the address with its navigate command, such as browser.navigate {url}, and read and act through its declared commands, statuses and elements. Use an outside browser, a headless browser or a browser automation library only when no such plugin is installed or the person asks for one, and state which case applies.
  status NAME [window] [--surface S] [--watch [--until JSON]]
                            --until ends the watch with status 0 after it printed a value equal to JSON
  element rect|click|input|dispatch NAME [window] [--surface S] [--index N] [--value V] [--event JSON]
  input pointer [window] [--pointer NAME] --x X --y Y --phase move|down|drag|up|scroll [--button left|right] [--delta-x N] [--delta-y N] [--clicks N] [--activate]
  input gesture [window] [--pointer NAME] [--button left|right] [--clicks N] --points X,Y[;X,Y]...
                            sends down at the first point, a drag to each later point and up at the last on one connection
  input key [window] --key K --phase down|up [--text T] [--modifiers shift,control,option,command]
  input virtual-end [window] --reason R
                            ends the virtual key window of the window with the reason R, so a check ends the input state that it made
  input text [window] --phase mark|insert|unmark [--text T] [--selection START,LENGTH] [--replacement START,LENGTH]
                            gives one step of a composition to the text input client of the key responder, as an input method does
  debug query [--channel C] [--level L] [--class C] [--layer L] [--event E] [--event-prefix P] [--surface S] [--session S] [--cid C] [--run R] [--text T] [--from T] [--to T] [--order asc|desc] [--limit N] [--after CURSOR]
                            prints one page of the events of the event files that pass the filter
  debug replay SESSION [--until SEQUENCE]
                            replays the session with the replay executable of its sidecar and compares every stored screen hash
  capture [window] [--covered]
                            (diagnostic builds) writes a still image of the window without focusing it; --covered first makes its image regions draw while it is covered and waits until each visible region presented a frame
  session                   relays JSON-RPC requests, one JSON object per line of standard input, to one endpoint connection, and writes
                            every answer and notification of the connection as one line of standard output
  diagnostics METHOD [--params JSON]
                            (diagnostic builds) sends the diagnostic method METHOD and prints its result
  context                   prints the configuration directory, the surface of this process and its window
  open URL                  opens the http or https address URL in a web plugin of the window of this process, as a modal or a tab that BROWSER_TARGET chooses
  skill print|install       writes the agent skill to standard output or into the skill folder of each agent folder
  mcp install               registers sok mcp with the claude command in its user scope
  setup check               prints each setup part with its state and its install step
  setup install [skill|mcp|hook]...
                            installs each missing setup part of the named kinds
  setup environment         prints HOME, PATH, CLAUDE_CONFIG_DIR and every variable of the environment as one JSON line
  app update --wait PID --bundle PATH --target PATH [-- ARGUMENT...]
                            replaces the application bundle TARGET with BUNDLE after the process PID ended
  app relaunch --wait PID --target PATH [-- ARGUMENT...]
                            starts the application bundle TARGET again in the background after the process PID ended
  process wait PID
                            waits for the operating system to report that PID ended
  conversation read --agent claude-code|codex --cwd PATH
                            prints the messages of the agent conversation of the working directory, read from its session file
  message send [--reply [--answers TOKEN]] FOLDER TEXT
                            writes TEXT as a message of the surface of this process into the folder FOLDER, and prints its file name and the hold of the receiver; sok message send FOLDER TEXT adds to TEXT the request to report the result with sok message send --reply to the folder of the sender, so a sender writes no request; a report is sent with --reply, which adds none, and a report is never answered.
  registry build DIRECTORY [--previous INDEX]
                            checks a registry and writes its index.json; with --previous, releases that the published index INDEX lists unchanged are not read
  registry use INDEX        sets the registry index that installation reads
  plugin install|update|remove|enable|disable ID
                            changes the installed plugins of the configuration directory
  plugin list               prints plugins/installed.json

window:
  --window NAME | --project DIRECTORY   without either, the window of the surface of this process, else the only window of the application

common options:
  --config-dir DIR          configuration directory of the running application (default: this application's)`

// UsageError is a wrongly written command. It is reported with exit status 2 and the usage text.
type UsageError struct{ message string }

func (e UsageError) Error() string { return e.message }

func usage(format string, args ...any) error { return UsageError{fmt.Sprintf(format, args...)} }

// booleans are the flags that take no value.
var booleans = map[string]bool{"watch": true, "activate": true, "help": true, "full": true, "covered": true}

// options are the flags that take a value.
var options = map[string]bool{
	"config-dir": true, "window": true, "project": true, "surface": true, "index": true, "value": true, "event": true,
	"wait": true, "bundle": true, "target": true, "x": true, "y": true, "phase": true, "platform": true, "button": true, "pointer": true, "delta-x": true, "clicks": true, "delta-y": true, "points": true, "key": true, "text": true, "reason": true, "modifiers": true, "selection": true, "replacement": true,
	"level": true, "layer": true, "session": true, "cid": true, "from": true, "to": true, "previous": true,
	"channel": true, "class": true, "event-prefix": true, "kind": true, "query": true, "run": true, "order": true, "limit": true, "after": true, "around": true, "earlier": true, "later": true, "until": true,
}

type arguments struct {
	positionals []string
	values      map[string]string
	flags       map[string]bool
}

func parse(args []string) (arguments, error) {
	return parseAllowed(args, booleans, options)
}

// parseAllowed applies one command's declared option names using the same CLI token grammar.
func parseAllowed(args []string, allowedBooleans, allowedOptions map[string]bool) (arguments, error) {
	parsed := arguments{values: map[string]string{}, flags: map[string]bool{}}
	for i := 0; i < len(args); i++ {
		arg := args[i]
		if !strings.HasPrefix(arg, "--") {
			parsed.positionals = append(parsed.positionals, arg)
			continue
		}
		name, value, inline := strings.Cut(arg[2:], "=")
		switch {
		case allowedBooleans[name]:
			if inline {
				return parsed, usage("--%s takes no value", name)
			}
			parsed.flags[name] = true
		case allowedOptions[name]:
			if _, seen := parsed.values[name]; seen {
				return parsed, usage("--%s is given twice", name)
			}
			if !inline {
				if i+1 >= len(args) {
					return parsed, usage("--%s needs a value", name)
				}
				i++
				value = args[i]
			}
			parsed.values[name] = value
		default:
			return parsed, usage("unknown option --%s", name)
		}
	}
	return parsed, nil
}

func (a arguments) required(name string) (string, error) {
	value, ok := a.values[name]
	if !ok {
		return "", usage("--%s is required", name)
	}
	return value, nil
}

func (a arguments) positional(index int, what string) (string, error) {
	if index >= len(a.positionals) {
		return "", usage("%s is required", what)
	}
	return a.positionals[index], nil
}

func (a arguments) number(name string) (any, error) {
	text, ok := a.values[name]
	if !ok {
		return nil, nil
	}
	value, err := strconv.ParseFloat(strings.TrimSpace(text), 64)
	if strings.TrimSpace(text) == "" || err != nil || math.IsInf(value, 0) || math.IsNaN(value) {
		return nil, usage("--%s must be a number", name)
	}
	return value, nil
}

// textRange reads --name START,LENGTH as the range {start, length} of input.text, or nil when it is not given.
func (a arguments) textRange(name string) (any, error) {
	text, ok := a.values[name]
	if !ok {
		return nil, nil
	}
	parts := strings.Split(text, ",")
	if len(parts) == 2 {
		start, startErr := strconv.Atoi(strings.TrimSpace(parts[0]))
		length, lengthErr := strconv.Atoi(strings.TrimSpace(parts[1]))
		if startErr == nil && lengthErr == nil {
			return map[string]any{"start": start, "length": length}, nil
		}
	}
	return nil, usage("--%s must be START,LENGTH", name)
}

func (a arguments) requiredNumber(name string) (any, error) {
	if _, err := a.required(name); err != nil {
		return nil, err
	}
	return a.number(name)
}

// compact is the request parameters without the fields that are nil.
func compact(fields ...any) map[string]any {
	params := map[string]any{}
	for i := 0; i+1 < len(fields); i += 2 {
		if value := fields[i+1]; value != nil {
			params[fields[i].(string)] = value
		}
	}
	return params
}

func optional(a arguments, name string) any {
	if value, ok := a.values[name]; ok {
		return value
	}
	return nil
}

// plan turns the command into an endpoint request. window is the function that chooses the window.
// captureRequest is the capture request that diagnostics.go defines in a diagnostic build. It is nil in a regular
// build.
var captureRequest func(window string) (request, error)

// captureCovered is the covered capture that diagnostics.go defines in a diagnostic build (`capture --covered`). It is nil in a
// regular build. reconnect opens another connection to the endpoint, which ends the covered drawing when an interrupt closes the first.
var captureCovered func(client *Client, window string, reconnect func() (*Client, error), stdout, stderr io.Writer) error

type request struct {
	method string
	params map[string]any
	watch  bool
	// until is the value after whose print the watch ends, when the command gave --until.
	until *untilValue
	// steps are the requests of a gesture, sent one after another on the connection of the command. A gesture prints nothing.
	steps []request
	// field is the field of the result object to print. When it is empty, the whole result is printed.
	field string
	// covered is the window of `capture --covered`, which runs captureCovered instead of one request.
	covered string
}

func plan(a arguments, window func() (string, error)) (request, error) {
	command, err := a.positional(0, "command")
	if err != nil {
		return request{}, err
	}
	withWindow := func(build func(string) (request, error)) (request, error) {
		name, err := window()
		if err != nil {
			return request{}, err
		}
		return build(name)
	}
	switch command {
	case "windows":
		return request{method: "windows.list"}, nil
	case "commands":
		return withWindow(func(w string) (request, error) {
			return request{method: "exposure.list", params: compact("window", w), field: "commands"}, nil
		})
	case "exposures":
		return withWindow(func(w string) (request, error) {
			return request{method: "exposure.list", params: compact("window", w)}, nil
		})
	case "capture":
		// Only the diagnostic build has the capture request (diagnostics.go). The sok of a regular build has no diagnostic
		// methods.
		if captureRequest == nil {
			return request{}, usage("capture needs a diagnostic build of sok")
		}
		if a.flags["covered"] {
			return withWindow(func(w string) (request, error) { return request{covered: w}, nil })
		}
		return withWindow(captureRequest)
	case "status":
		name, err := a.positional(1, "NAME")
		if err != nil {
			return request{}, err
		}
		until, err := untilOf(a)
		if err != nil {
			return request{}, err
		}
		return withWindow(func(w string) (request, error) {
			method := "status.get"
			if a.flags["watch"] {
				method = "status.watch"
			}
			return request{method: method, params: compact("window", w, "name", name, "surface", optional(a, "surface")), watch: a.flags["watch"], until: until}, nil
		})
	case "element":
		action, err := a.positional(1, "element action")
		if err != nil {
			return request{}, err
		}
		name, err := a.positional(2, "NAME")
		if err != nil {
			return request{}, err
		}
		index, err := a.number("index")
		if err != nil {
			return request{}, err
		}
		return withWindow(func(w string) (request, error) {
			base := []any{"window", w, "name", name, "surface", optional(a, "surface"), "index", index}
			switch action {
			case "rect":
				return request{method: "element.rect", params: compact(base...)}, nil
			case "click":
				return request{method: "element.act", params: compact(append(base, "action", "click")...)}, nil
			case "input":
				value, err := a.required("value")
				if err != nil {
					return request{}, err
				}
				return request{method: "element.act", params: compact(append(base, "action", "input", "value", value)...)}, nil
			case "dispatch":
				text, err := a.required("event")
				if err != nil {
					return request{}, err
				}
				var event map[string]any
				if err := json.Unmarshal([]byte(text), &event); err != nil || event == nil {
					return request{}, usage("--event must be a JSON object with a type")
				}
				if _, ok := event["type"].(string); !ok {
					return request{}, usage("--event must be a JSON object with a type")
				}
				return request{method: "element.act", params: compact(append(base, "action", "dispatch", "event", event)...)}, nil
			}
			return request{}, usage("unknown element action: %s", action)
		})
	case "input":
		kind, err := a.positional(1, "input kind")
		if err != nil {
			return request{}, err
		}
		switch kind {
		case "pointer":
			phase, err := a.required("phase")
			if err != nil {
				return request{}, err
			}
			if button, ok := a.values["button"]; ok && button != "left" && button != "right" {
				return request{}, usage("--button must be left or right")
			}
			if a.flags["activate"] && phase != "move" {
				return request{}, usage("--activate applies to --phase move")
			}
			x, err := a.requiredNumber("x")
			if err != nil {
				return request{}, err
			}
			y, err := a.requiredNumber("y")
			if err != nil {
				return request{}, err
			}
			deltaX, err := a.number("delta-x")
			if err != nil {
				return request{}, err
			}
			deltaY, err := a.number("delta-y")
			if err != nil {
				return request{}, err
			}
			clicks, err := a.number("clicks")
			if err != nil {
				return request{}, err
			}
			var activate any
			if a.flags["activate"] {
				activate = true
			}
			return withWindow(func(w string) (request, error) {
				return request{method: "input.pointer", params: compact("window", w, "pointer", optional(a, "pointer"), "x", x, "y", y, "phase", phase,
					"button", optional(a, "button"), "deltaX", deltaX, "deltaY", deltaY, "clicks", clicks, "activate", activate)}, nil
			})
		case "gesture":
			return planGesture(a, withWindow)
		case "key":
			key, err := a.required("key")
			if err != nil {
				return request{}, err
			}
			phase, err := a.required("phase")
			if err != nil {
				return request{}, err
			}
			var modifiers any
			if text, ok := a.values["modifiers"]; ok {
				list := []string{}
				for _, item := range strings.Split(text, ",") {
					if item != "" {
						list = append(list, item)
					}
				}
				modifiers = list
			}
			return withWindow(func(w string) (request, error) {
				return request{method: "input.key", params: compact("window", w, "key", key, "phase", phase,
					"text", optional(a, "text"), "modifiers", modifiers)}, nil
			})
		case "virtual-end":
			reason, err := a.required("reason")
			if err != nil {
				return request{}, err
			}
			return withWindow(func(w string) (request, error) {
				return request{method: "input.virtual.end", params: compact("window", w, "reason", reason)}, nil
			})
		case "text":
			phase, err := a.required("phase")
			if err != nil {
				return request{}, err
			}
			selection, err := a.textRange("selection")
			if err != nil {
				return request{}, err
			}
			replacement, err := a.textRange("replacement")
			if err != nil {
				return request{}, err
			}
			return withWindow(func(w string) (request, error) {
				return request{method: "input.text", params: compact("window", w, "phase", phase, "text", optional(a, "text"),
					"selection", selection, "replacement", replacement)}, nil
			})
		}
		return request{}, usage("unknown input kind: %s", kind)
	}
	return request{}, usage("unknown command: %s", command)
}

// planGesture turns `input gesture` into its steps: down at the first point, a drag to each later point and up at the last
// point, so one point is a click (docs/spec/cli.md). The steps share one connection, so the end of the connection releases a
// press that a failed step left open (docs/spec/exposure.md#methods).
func planGesture(a arguments, withWindow func(func(string) (request, error)) (request, error)) (request, error) {
	text, err := a.required("points")
	if err != nil {
		return request{}, err
	}
	if button, ok := a.values["button"]; ok && button != "left" && button != "right" {
		return request{}, usage("--button must be left or right")
	}
	clicks, err := a.number("clicks")
	if err != nil {
		return request{}, err
	}
	type point struct{ x, y float64 }
	var points []point
	for _, item := range strings.Split(text, ";") {
		xText, yText, found := strings.Cut(item, ",")
		x, xErr := strconv.ParseFloat(strings.TrimSpace(xText), 64)
		y, yErr := strconv.ParseFloat(strings.TrimSpace(yText), 64)
		if !found || xErr != nil || yErr != nil || math.IsInf(x, 0) || math.IsNaN(x) || math.IsInf(y, 0) || math.IsNaN(y) {
			return request{}, usage("--points must be x,y pairs separated by ;")
		}
		points = append(points, point{x, y})
	}
	return withWindow(func(w string) (request, error) {
		step := func(phase string, at point, clicks any) request {
			return request{method: "input.pointer", params: compact("window", w, "pointer", optional(a, "pointer"), "x", at.x, "y", at.y,
				"phase", phase, "button", optional(a, "button"), "clicks", clicks)}
		}
		steps := []request{step("down", points[0], clicks)}
		for _, at := range points[1:] {
			steps = append(steps, step("drag", at, nil))
		}
		steps = append(steps, step("up", points[len(points)-1], clicks))
		return request{steps: steps}, nil
	})
}

// windowEntry is one window of the windows.list result.
type windowEntry struct {
	Window  string  `json:"window"`
	Project *string `json:"project"`
	Key     bool    `json:"key"`
}

// selectWindow chooses the window to request with --window, --project, the window of the surface that agent.surface answers for the
// process of this sok, or the only window (docs/spec/cli.md#windows).
func selectWindow(a arguments, client *Client) (string, error) {
	window, _, _, err := selectWindowHome(a, client)
	return window, err
}

// selectWindowHome is selectWindow with the home of the surface of this process, nil for a process of no surface; asked tells whether it
// asked agent.surface, which it does without --window and --project.
func selectWindowHome(a arguments, client *Client) (window string, home *surfaceHome, asked bool, err error) {
	name, byName := a.values["window"]
	project, byProject := a.values["project"]
	if byName && byProject {
		return "", nil, false, usage("--window and --project select the window in two ways; give one")
	}
	if byName {
		return name, nil, false, nil
	}
	if !byProject {
		if home, err = agentHome(client.Request); err != nil {
			return "", nil, true, err
		}
		if home != nil {
			return home.Window, home, true, nil
		}
	}
	windows, err := readWindows(client.Request)
	if err != nil {
		return "", home, !byProject, err
	}
	if byProject {
		window, err = projectWindow(windows, project)
		return window, nil, false, err
	}
	if len(windows) != 1 {
		return "", nil, true, usage("the application has %d windows (%s); select one with --window or --project", len(windows), strings.Join(windowNames(windows), ", "))
	}
	return windows[0].Window, nil, true, nil
}

// windowNames are the names of the windows in the order of their text.
func windowNames(windows []windowEntry) []string {
	names := make([]string, 0, len(windows))
	for _, entry := range windows {
		names = append(names, entry.Window)
	}
	sort.Strings(names)
	return names
}

// projectWindow is the window whose open project folder is the directory project, both resolved to canonical paths.
func projectWindow(windows []windowEntry, project string) (string, error) {
	target, err := filepath.EvalSymlinks(project)
	if err != nil {
		return "", fmt.Errorf("project directory %s: %w", project, err)
	}
	for _, entry := range windows {
		if entry.Project == nil {
			continue
		}
		if open, err := filepath.EvalSymlinks(*entry.Project); err == nil && open == target {
			return entry.Window, nil
		}
	}
	return "", fmt.Errorf("no window shows the project %s; windows: %s", target, strings.Join(windowNames(windows), ", "))
}

// indent indents JSON by two spaces and keeps the key order.
func indent(raw json.RawMessage) ([]byte, error) {
	var out bytes.Buffer
	if err := json.Indent(&out, raw, "", "  "); err != nil {
		return nil, fmt.Errorf("endpoint returned invalid JSON: %w", err)
	}
	out.WriteByte('\n')
	return out.Bytes(), nil
}

func compactLine(raw json.RawMessage) ([]byte, error) {
	var out bytes.Buffer
	if err := json.Compact(&out, raw); err != nil {
		return nil, fmt.Errorf("endpoint returned invalid JSON: %w", err)
	}
	out.WriteByte('\n')
	return out.Bytes(), nil
}

// recordStatusRead stores one status read that the command line tool sent with status.get, as sok.status.read. The record names the
// window, the status and the surface that the command named (null when it named none). A failed read is stored at the level warn
// with its error text cut to callTextBytes, and a read refused for the request itself at the level info with its reason.
func recordStatusRead(params map[string]any, started time.Time, err error) {
	log := runLog.Load()
	if log == nil {
		return
	}
	fields := map[string]any{"window": params["window"], "name": params["name"], "surface": params["surface"], "micros": time.Since(started).Microseconds(), "ok": err == nil}
	level := LevelDebug
	if err != nil {
		level = LevelWarn
		// A read that the application refused for the request itself is the answer to the requester, at info with its reason.
		if reason := RefusalReason(err); reason != "" {
			level = LevelInfo
			fields["reason"] = reason
		}
		text, cut := CutText(err.Error(), callTextBytes)
		fields["error"] = text
		if cut {
			fields["truncated"] = true
		}
	}
	log.Emit(level, "sok.status.read", fields)
}

// watch prints the status value and each later change, one per line. A status.ended of the watch ends it with the error
// `status <name> ended: <reason>`. On SIGINT or SIGTERM the routine that receives the signal closes the connection and
// ends the run itself (interrupted), so a command that waits in a write to its standard output ends too.
func watch(client *Client, params map[string]any, until *untilValue, stdout io.Writer) error {
	stopped := make(chan struct{})
	signals := make(chan os.Signal, 1)
	signal.Notify(signals, syscall.SIGINT, syscall.SIGTERM)
	defer signal.Stop(signals)
	// The goroutine that receives the interrupt signal sends the result of closing the connection. When the close fails,
	// watch ends with that error.
	closed := make(chan error, 1)
	Go("interrupt", func() {
		if _, ok := <-signals; ok {
			close(stopped)
			err := client.Close()
			closed <- err
			interrupted(err)
		}
	})
	matches := func(raw json.RawMessage) (json.RawMessage, bool, error) {
		var changed struct {
			Window  string          `json:"window"`
			Name    string          `json:"name"`
			Surface *string         `json:"surface"`
			Value   json.RawMessage `json:"value"`
		}
		if err := json.Unmarshal(raw, &changed); err != nil {
			return nil, false, fmt.Errorf("status.changed has unexpected params: %w", err)
		}
		// default: a watch without a surface is the page status and its surface is the empty string; the comparison below
		// masks it with nil.
		surface, _ := params["surface"].(string)
		same := changed.Window == params["window"] && changed.Name == params["name"] &&
			((changed.Surface == nil && params["surface"] == nil) || (changed.Surface != nil && *changed.Surface == surface))
		return changed.Value, same, nil
	}
	finish := func(err error) error {
		select {
		case <-stopped:
			return <-closed
		default:
			return err
		}
	}
	// reached is true once the watch printed the value of --until; the notifications that arrive after it are not printed.
	reached := false
	print := func(raw json.RawMessage) error {
		if reached {
			return nil
		}
		line, err := compactLine(raw)
		if err != nil {
			return err
		}
		if _, err = stdout.Write(line); err != nil {
			return err
		}
		reached = until != nil && until.equals(raw)
		return nil
	}
	// listening is true while the watch reads with Listen, which only an error of Notify ends; a request reads to its own answer.
	listening := false
	// end releases the watch of a watch that printed the value of --until and closes the connection: the status.unwatch tells the
	// application that the watch ended, so the close of the connection releases nothing more (docs/spec/cli.md).
	end := func() error {
		if _, err := client.Request("status.unwatch", params); err != nil {
			return finish(err)
		}
		return finish(client.Close())
	}
	client.Notify = func(method string, raw json.RawMessage) error {
		if method == "status.ended" {
			var ended struct {
				Reason string `json:"reason"`
			}
			if err := json.Unmarshal(raw, &ended); err != nil {
				return fmt.Errorf("status.ended has unexpected params: %w", err)
			}
			if _, same, err := matches(raw); err != nil || !same {
				return err
			}
			return fmt.Errorf("status %s ended: %s", params["name"], ended.Reason)
		}
		if method != "status.changed" {
			return nil
		}
		value, same, err := matches(raw)
		if err != nil || !same {
			return err
		}
		if err := print(value); err != nil {
			return err
		}
		if reached && listening {
			return errUntilReached
		}
		return nil
	}
	if _, err := client.Request("status.watch", params); err != nil {
		return finish(err)
	}
	target := map[string]any{"window": params["window"], "name": params["name"]}
	if surface, ok := params["surface"]; ok {
		target["surface"] = surface
	}
	started := time.Now()
	value, err := client.Request("status.get", target)
	recordStatusRead(target, started, err)
	if err != nil {
		return finish(err)
	}
	if err := print(value); err != nil {
		return err
	}
	// A change that arrived before the answer of status.get was printed first, and it can be the value of --until too.
	if reached {
		return end()
	}
	listening = true
	err = client.Listen()
	if errors.Is(err, errUntilReached) {
		return end()
	}
	return finish(err)
}

// errUntilReached ends the reading of a watch that printed the value of --until.
var errUntilReached = errors.New("the watch printed the value of --until")

// untilValue is the JSON value of --until.
type untilValue struct{ value any }

// untilOf reads --until of a status command, which needs --watch and a JSON value.
func untilOf(a arguments) (*untilValue, error) {
	text, given := a.values["until"]
	if !given {
		return nil, nil
	}
	if !a.flags["watch"] {
		return nil, usage("--until needs --watch")
	}
	var value any
	if err := json.Unmarshal([]byte(text), &value); err != nil {
		return nil, usage("--until must be a JSON value: %v", err)
	}
	return &untilValue{value}, nil
}

// equals tells whether raw is the value of --until as a JSON value: objects equal by their members, whatever their order, and
// numbers by their value.
func (u *untilValue) equals(raw json.RawMessage) bool {
	var value any
	if err := json.Unmarshal(raw, &value); err != nil {
		return false
	}
	return reflect.DeepEqual(value, u.value)
}

// Options are the application and the operating system slots that the command line belongs to.
type Options struct {
	// Identifier is the identifier of the application. It is the name of the configuration directory when --config-dir is
	// absent.
	Identifier string
	// CoreVersion is the core version used to choose plugins. The executable passes the CoreVersion of this Go package.
	CoreVersion string
}

// Run runs one command and returns the exit status.
func Run(args []string, stdout, stderr io.Writer, options Options) int {
	err := run(args, stdout, stderr, options)
	if err == nil {
		return 0
	}
	// When the error cannot be written to the standard error, there is no place to report it, so it is reported with exit
	// status 3 (docs/spec/cli.md).
	var invalid UsageError
	if errors.As(err, &invalid) {
		if _, writeErr := fmt.Fprintf(stderr, "sok: %s\n%s\n", err, Usage); writeErr != nil {
			return 3
		}
		return 2
	}
	// A command that the application refused for the request itself is stored at info with the reason (logged.go).
	runRefusal.Store(RefusalReason(err))
	if _, writeErr := fmt.Fprintf(stderr, "sok: %s\n", err); writeErr != nil {
		return 3
	}
	return 1
}

// connectTo finds the endpoint in --config-dir or the configuration directory of this application and connects to it.
func connectTo(values map[string]string, options Options) (*Client, error) {
	configDir, err := configDirOf(values, options)
	if err != nil {
		return nil, err
	}
	endpoint, err := ReadEndpoint(configDir)
	if err != nil {
		return nil, err
	}
	return Dial(endpoint)
}

func run(args []string, stdout, stderr io.Writer, options Options) (err error) {
	// The arguments after -- are those of the application that starts again, so the command parses its own.
	if len(args) > 0 && args[0] == "app" {
		return runApp(args[1:], stdout)
	}
	if len(args) > 0 && args[0] == "process" {
		return runProcess(args[1:], stdout)
	}
	// `sok session` relays requests from its standard input, and `sok diagnostics` takes a method name with a dot that is no
	// declared command (docs/spec/cli.md#session).
	if len(args) > 0 && args[0] == "session" {
		return runSession(args[1:], stdout, options)
	}
	if len(args) > 0 && args[0] == "diagnostics" {
		return runDiagnostics(args[1:], stdout, options)
	}
	// The arguments after the word are parsed by the command, which takes its own options (docs/spec/agent-conversation.md).
	if len(args) > 0 && args[0] == "conversation" {
		return runConversation(args[1:], stdout)
	}
	// The arguments after the word `message` are parsed by the message commands (docs/spec/cli.md#commands).
	if len(args) > 0 && args[0] == "message" {
		return runMessage(args[1:], stdout, options)
	}
	// `sok role identity` takes the mark of the session restart hook, which no other command takes (docs/spec/cli.md#commands).
	if len(args) > 0 && args[0] == "role" {
		return runRoleCommand(args[1:], stdout, options)
	}
	// `sok open <url>` takes its window from the process and no window option (docs/spec/cli.md#opening-an-address).
	if len(args) > 0 && args[0] == "open" {
		return runOpen(args[1:], stdout, options)
	}
	// A command word with a dot is a declared command (docs/spec/cli.md).
	if strings.Contains(commandWord(args), ".") {
		return runCommand(args, stdout, options)
	}
	a, err := parse(args)
	if err != nil {
		return err
	}
	if a.flags["help"] {
		_, err := fmt.Fprintln(stdout, Usage)
		return err
	}
	if len(a.positionals) > 1 && (a.positionals[0] == "plugin" || a.positionals[0] == "registry" && a.positionals[1] == "use") {
		return runPlugins(a, stdout, options)
	}
	if len(a.positionals) > 0 && a.positionals[0] == "registry" {
		return runRegistry(a, stdout)
	}
	if len(a.positionals) == 1 && a.positionals[0] == "plugin" {
		return usage("plugin action is required")
	}
	if len(a.positionals) > 0 && a.positionals[0] == "debug" {
		return runDebug(a, stdout, stderr, options)
	}
	if handled, err := runAgentSetup(a, stdout, options); handled {
		return err
	}
	if len(a.positionals) > 0 && a.positionals[0] == "mcp" && (len(a.positionals) == 1 || a.positionals[1] != "install" && a.positionals[1] != "remove") {
		return runMCP(a, stderr, options)
	}
	var client *Client
	connect := func() (*Client, error) {
		if client != nil {
			return client, nil
		}
		var err error
		client, err = connectTo(a.values, options)
		return client, err
	}
	// When the command succeeded, the result of closing the connection is also reported. When it failed, that failure is
	// the result.
	defer func() {
		if client != nil {
			if closeErr := client.Close(); closeErr != nil && err == nil {
				err = closeErr
			}
		}
	}()
	if handled, err := runAgentView(a, stdout, options, connect); handled {
		return err
	}
	req, err := plan(a, func() (string, error) {
		c, err := connect()
		if err != nil {
			return "", err
		}
		return selectWindow(a, c)
	})
	if err != nil {
		return err
	}
	c, err := connect()
	if err != nil {
		return err
	}
	if req.watch {
		return watch(c, req.params, req.until, stdout)
	}
	if req.covered != "" {
		return captureCovered(c, req.covered, func() (*Client, error) { return connectTo(a.values, options) }, stdout, stderr)
	}
	for n, step := range req.steps {
		if _, err := c.Request(step.method, step.params); err != nil {
			return fmt.Errorf("gesture step %d: %w", n+1, err)
		}
	}
	if req.steps != nil {
		return nil
	}
	var params any
	if req.params != nil {
		params = req.params
	}
	started := time.Now()
	result, err := c.Request(req.method, params)
	if req.method == "status.get" {
		recordStatusRead(req.params, started, err)
	}
	if err != nil {
		return err
	}
	if req.field != "" {
		var fields map[string]json.RawMessage
		if err := json.Unmarshal(result, &fields); err != nil || fields[req.field] == nil {
			return fmt.Errorf("%s returned no %s", req.method, req.field)
		}
		result = fields[req.field]
	}
	out, err := indent(result)
	if err != nil {
		return err
	}
	_, err = stdout.Write(out)
	return err
}

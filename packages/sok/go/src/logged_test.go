package sok

import (
	"bytes"
	"encoding/json"
	"io"
	"os"
	"path/filepath"
	"strings"
	"testing"

	_ "github.com/soksak-app/core/packages/sok/go/src/platform/darwin"
	_ "github.com/soksak-app/core/packages/sok/go/src/platform/linux"
)

// The configuration directory of a run is the value of --config-dir before an argument --, and otherwise the directory that
// SOKSAK_CONFIG_DIR names.
// contract: cli.run.targets-the-configuration-directory-of-its-arguments
func TestTheRunTargetsTheConfigurationDirectoryOfItsArguments(t *testing.T) {
	t.Setenv(ConfigDirVariable, "/env/config")
	cases := []struct {
		args []string
		want string
	}{
		{[]string{"plugin", "list", "--config-dir", "/a"}, "/a"},
		{[]string{"--config-dir=/b", "plugin", "list"}, "/b"},
		{[]string{"plugin", "--", "--config-dir", "/c"}, "/env/config"},
		{[]string{"plugin", "list", "--config-dir"}, "/env/config"},
	}
	for _, c := range cases {
		if got, err := targetConfigDir(c.args, Options{Identifier: "com.soksak.test"}); err != nil || got != c.want {
			t.Errorf("targetConfigDir(%q) = %q, %v; want %q", c.args, got, err, c.want)
		}
	}
}

// The standard error of a command passes to its stream whole, and the record keeps its first line.
// contract: cli.run.keeps-the-first-line-of-the-standard-error
func TestTheFirstLineOfTheStandardErrorIsKept(t *testing.T) {
	var stream bytes.Buffer
	captured := &firstLine{stream: &stream}
	for _, part := range []string{"sok: the window ", "is gone\nusage: sok", " <command>\n"} {
		if _, err := captured.Write([]byte(part)); err != nil {
			t.Fatal(err)
		}
	}
	if string(captured.text) != "sok: the window is gone" {
		t.Fatalf("first line = %q", captured.text)
	}
	if stream.String() != "sok: the window is gone\nusage: sok <command>\n" {
		t.Fatalf("stream = %q", stream.String())
	}
}

// The sok of the application of SOKSAK_CONFIG_DIR is the sok beside the executable of its endpoint.json: none without
// endpoint.json or without a sok in that folder, and an error for an endpoint.json without an executable.
// contract: cli.run.application-sok-is-beside-the-endpoint-executable
func TestTheApplicationSokIsTheSokBesideTheExecutableOfTheEndpoint(t *testing.T) {
	config := t.TempDir()
	if running, target, err := handoffTarget(config); err != nil || running != "" || target != "" {
		t.Fatalf("handoffTarget without endpoint.json = %q, %q, %v", running, target, err)
	}
	file := filepath.Join(config, "endpoint.json")
	if err := os.WriteFile(file, []byte(`{"transport":"unix"}`), 0o600); err != nil {
		t.Fatal(err)
	}
	if _, _, err := handoffTarget(config); err == nil || err.Error() != file+" has no executable" {
		t.Fatalf("handoffTarget without an executable = %v", err)
	}
	bin, err := filepath.EvalSymlinks(t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(file, []byte(`{"executable":`+jsonString(t, filepath.Join(bin, "soksak"))+`}`), 0o600); err != nil {
		t.Fatal(err)
	}
	if running, target, err := handoffTarget(config); err != nil || target != "" {
		t.Fatalf("handoffTarget without a sok = %q, %q, %v", running, target, err)
	}
	if err := os.WriteFile(filepath.Join(bin, "sok"), []byte("#!/bin/sh\n"), 0o700); err != nil {
		t.Fatal(err)
	}
	running, target, err := handoffTarget(config)
	if err != nil || target != filepath.Join(bin, "sok") || running == "" || running == target {
		t.Fatalf("handoffTarget = %q, %q, %v; want the running sok and %q", running, target, err, filepath.Join(bin, "sok"))
	}
	t.Setenv(ConfigDirVariable, config)
	if !configFromEnvironment([]string{"plugin", "list"}) {
		t.Fatal("a run without --config-dir does not take the directory of SOKSAK_CONFIG_DIR")
	}
	if configFromEnvironment([]string{"plugin", "list", "--config-dir", config}) {
		t.Fatal("a directory of --config-dir hands nothing to another sok")
	}
}

// commandEvents reads the sok.command events of the main event file that a run left in the logs folder of config; a command
// that ends with a status other than 0 is stored there at the level warn.
func commandEvents(t *testing.T, config string) []map[string]any {
	t.Helper()
	return eventsNamed(t, config, "sok.command")
}

// eventsNamed reads the fields of the events called name of the main event file that a run left in the logs folder of config.
func eventsNamed(t *testing.T, config, name string) []map[string]any {
	t.Helper()
	files, err := filepath.Glob(filepath.Join(config, "logs", "sok-*.jsonl"))
	if err != nil {
		t.Fatal(err)
	}
	var found []map[string]any
	for _, file := range files {
		if strings.HasSuffix(file, ".debug.jsonl") {
			continue
		}
		text, err := os.ReadFile(file)
		if err != nil {
			t.Fatal(err)
		}
		for _, line := range strings.Split(strings.TrimSuffix(string(text), "\n"), "\n") {
			var event struct {
				Event  string         `json:"event"`
				Fields map[string]any `json:"fields"`
			}
			if err := json.Unmarshal([]byte(line), &event); err != nil {
				t.Fatalf("%s: %q is not an event: %v", file, line, err)
			}
			if event.Event == name {
				found = append(found, event.Fields)
			}
		}
	}
	return found
}

// The routine of a signal ends the run while the command ends by itself, as a watch does after SIGTERM closed its connection
// (docs/spec/cli.md#event-log): the run stores its command once, flushes the event file once, and reports no failure of the
// flush, in either order of the two ends. A writer that ended before the run ended is still reported, once.
// contract: cli.log.an-interrupt-and-the-end-of-the-command-close-the-record-once
func TestAnInterruptAndTheEndOfTheCommandCloseTheRecordOnce(t *testing.T) {
	interrupt := func(t *testing.T) func(int, string) {
		record := interruptRecorder.Load()
		if record == nil {
			t.Fatal("the run installed no recorder of an interrupt")
		}
		return *record
	}
	for _, c := range []struct {
		name string
		// command runs as the command of the run; after returns the recorder that the routine of the signal calls after Logged
		// returned, or nil.
		command func(t *testing.T) (after func(int, string))
		stderr  string
	}{
		{
			// The routine of the signal took the recorder before the command ended and stores after the end of the command closed
			// the file.
			name: "interrupt after the end of the command",
			command: func(t *testing.T) func(int, string) {
				return interrupt(t)
			},
		},
		{
			// The routine of the signal closes the file while the command has not ended yet.
			name: "interrupt before the end of the command",
			command: func(t *testing.T) func(int, string) {
				interrupt(t)(1, "sok: the connection closed")
				return nil
			},
		},
		{
			// The writer ended before the run ended, which is a failure of the writer.
			name: "a writer that ended before the run",
			command: func(t *testing.T) func(int, string) {
				runLog.Load().Close()
				interrupt(t)(1, "sok: the connection closed")
				return nil
			},
			stderr: "sok: event log: the event writer ended before it answered the flush\n",
		},
	} {
		t.Run(c.name, func(t *testing.T) {
			config := t.TempDir()
			// The policy stores every level of every class, so the record of the command is in the file.
			policy := `{"schema":1,"classes":{"lifecycle":"trace","input":"trace","call":"trace","io":"trace","frame":"trace"}}`
			if err := os.WriteFile(filepath.Join(config, "log-policy.json"), []byte(policy), 0o600); err != nil {
				t.Fatal(err)
			}
			var after func(int, string)
			command := func([]string, io.Writer, io.Writer, Options) int {
				after = c.command(t)
				return 1
			}
			var stdout, stderr bytes.Buffer
			status := Logged([]string{"status", "host.window", "--watch", "--config-dir", config}, &stdout, &stderr,
				Options{Identifier: "com.soksak.test", CoreVersion: "0.0.2"}, command)
			if after != nil {
				after(1, "sok: the connection closed")
			}
			if status != 1 || stderr.String() != c.stderr {
				t.Fatalf("status %d stderr %q, want 1 and %q", status, stderr.String(), c.stderr)
			}
			if commands := commandEvents(t, config); c.stderr == "" && (len(commands) != 1 || commands[0]["status"] != float64(1)) {
				t.Fatalf("sok.command events %v, want one with the status 1", commands)
			}
		})
	}
}

// A panic of a routine ends the run while the command ends by itself (docs/spec/cli.md#event-log): a panic that the routine
// records before the end of the command stores sok.panic and sok.command with the status 4 once and reports no failure of the
// flush; a panic that the routine records after the end of the command closed the file reports that the panic was not stored,
// instead of a failure of the flush.
// contract: cli.log.a-panic-of-a-routine-and-the-end-of-the-command-close-the-record-once
func TestAPanicOfARoutineAndTheEndOfTheCommandCloseTheRecordOnce(t *testing.T) {
	broke := Panic{Name: "worker", Text: "the routine broke", Stack: "stack"}
	for _, c := range []struct {
		name string
		// after tells whether the routine records the panic after Logged returned, or while the command runs.
		after  bool
		stderr string
		// stored tells whether the file holds sok.panic and sok.command with the status 4.
		stored bool
	}{
		{name: "panic before the end of the command", stored: true},
		{name: "panic after the end of the command", after: true,
			stderr: "sok: event log: the panic of worker was not stored: the run had ended its event file\n"},
	} {
		t.Run(c.name, func(t *testing.T) {
			config := t.TempDir()
			policy := `{"schema":1,"classes":{"lifecycle":"trace","input":"trace","call":"trace","io":"trace","frame":"trace"}}`
			if err := os.WriteFile(filepath.Join(config, "log-policy.json"), []byte(policy), 0o600); err != nil {
				t.Fatal(err)
			}
			var record func(Panic)
			command := func([]string, io.Writer, io.Writer, Options) int {
				loaded := panicRecorder.Load()
				if loaded == nil {
					t.Fatal("the run installed no recorder of a panic")
				}
				record = *loaded
				if !c.after {
					record(broke)
				}
				return 0
			}
			var stdout, stderr bytes.Buffer
			Logged([]string{"windows", "--config-dir", config}, &stdout, &stderr,
				Options{Identifier: "com.soksak.test", CoreVersion: "0.0.2"}, command)
			if c.after {
				record(broke)
			}
			if stderr.String() != c.stderr {
				t.Fatalf("stderr %q, want %q", stderr.String(), c.stderr)
			}
			commands, panics := commandEvents(t, config), panicEvents(t, config)
			if c.stored && (len(commands) != 1 || commands[0]["status"] != float64(PanicStatus) || len(panics) != 1) {
				t.Fatalf("sok.command %v and sok.panic %v, want one each with the status %d", commands, panics, PanicStatus)
			}
		})
	}
}

// panicEvents reads the sok.panic events of the main event file of config.
func panicEvents(t *testing.T, config string) []map[string]any {
	t.Helper()
	return eventsNamed(t, config, "sok.panic")
}

// jsonString is text as a JSON string.
func jsonString(t *testing.T, text string) string {
	t.Helper()
	data, err := json.Marshal(text)
	if err != nil {
		t.Fatal(err)
	}
	return string(data)
}

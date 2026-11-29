package adapter_test

import (
	"bytes"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"github.com/soksak-app/core/packages/host/go/tests/pagewire"
)

// windowRecordingQuiet is the time without a call of the page after which the recording writes its next input or ends.
const windowRecordingQuiet = time.Second

// recordedEvent is one event of a window recording in its order: a call line of the child, or a change or notice step of the node case
// that the recording wrote to the child at that point.
type recordedEvent struct {
	call []byte
	step json.RawMessage
}

// recordedCallLine is a call line of the child with the reply that the host gave.
type recordedCallLine struct {
	Name    string          `json:"name"`
	Payload json.RawMessage `json:"payload"`
	Cids    []string        `json:"cids"`
	Result  json.RawMessage `json:"result"`
	Error   *string         `json:"error"`
}

// recordedCase returns the window case `windowed-<name>` of the events (docs/spec/cases/page-wire/README.md#producer-runs): each call line
// becomes a call step and its reply step, each change or notice step stays at its point, and each of the configuration directory paths
// of the child becomes the string variable `$temp-dir`. A call line that is not JSON is an error.
func recordedCase(name, description string, events []recordedEvent, configDirs []string) ([]byte, error) {
	steps := []any{}
	for i, event := range events {
		if event.step != nil {
			steps = append(steps, event.step)
			continue
		}
		var line recordedCallLine
		if err := json.Unmarshal(event.call, &line); err != nil {
			return nil, fmt.Errorf("event %d: the call line is not JSON: %w", i, err)
		}
		call := map[string]any{"name": line.Name}
		if len(bytes.TrimSpace(line.Payload)) > 0 && string(bytes.TrimSpace(line.Payload)) != "null" {
			call["payload"] = line.Payload
		}
		if len(line.Cids) > 0 {
			call["cids"] = line.Cids
		}
		reply := map[string]any{}
		if line.Error != nil {
			reply["error"] = *line.Error
		} else if len(bytes.TrimSpace(line.Result)) > 0 {
			reply["result"] = line.Result
		} else {
			reply["result"] = nil
		}
		steps = append(steps, map[string]any{"call": call}, map[string]any{"reply": reply})
	}
	kase := map[string]any{"name": "windowed-" + name, "description": description, "replay": true, "window": true, "steps": steps}
	data, err := json.MarshalIndent(kase, "", "  ")
	if err != nil {
		return nil, err
	}
	text := string(data)
	used := false
	for _, dir := range configDirs {
		if dir != "" && strings.Contains(text, dir) {
			text = strings.ReplaceAll(text, dir, "$temp-dir")
			used = true
		}
	}
	if !used {
		return []byte(text + "\n"), nil
	}
	// The members are written again in the order of the format, with the variable of the configuration directory.
	var ordered struct {
		Name        string          `json:"name"`
		Description string          `json:"description"`
		Replay      bool            `json:"replay"`
		Window      bool            `json:"window"`
		Variables   map[string]any  `json:"variables"`
		Steps       json.RawMessage `json:"steps"`
	}
	if err := json.Unmarshal([]byte(text), &ordered); err != nil {
		return nil, err
	}
	ordered.Variables = map[string]any{"temp-dir": map[string]any{"type": "string", "source": "host"}}
	data, err = json.MarshalIndent(ordered, "", "  ")
	if err != nil {
		return nil, err
	}
	return append(data, '\n'), nil
}

// TestARecordedCaseHoldsTheCallsTheirRepliesAndTheInputsAtTheirPoints builds a window case of two call lines and a notice between them.
func TestARecordedCaseHoldsTheCallsTheirRepliesAndTheInputsAtTheirPoints(t *testing.T) {
	events := []recordedEvent{
		{call: []byte(`{"name":"motion","payload":null,"result":{"reduce":null}}`)},
		{step: json.RawMessage(`{"notice":{"event":"workspace-changed"}}`)},
		{call: []byte(`{"name":"pluginsState","payload":null,"error":"/cfg/plugins/registry.json does not exist"}`)},
	}
	data, err := recordedCase("probe", "d", events, []string{"/cfg"})
	if err != nil {
		t.Fatal(err)
	}
	file := filepath.Join(t.TempDir(), "windowed-probe.json")
	if err := os.WriteFile(file, data, 0o600); err != nil {
		t.Fatal(err)
	}
	kase, err := pagewire.Read(file)
	if err != nil {
		t.Fatalf("the recorded case is not a case: %v\n%s", err, data)
	}
	if kase.Name != "windowed-probe" || kase.Replay == nil || !*kase.Replay || kase.Window == nil || !*kase.Window || kase.Start != nil {
		t.Fatalf("the members of the recorded case: %s", data)
	}
	if len(kase.Steps) != 5 || kase.Steps[0].Call.Name != "motion" || kase.Steps[2].Notice == nil || kase.Steps[3].Call.Name != "pluginsState" {
		t.Fatalf("the steps of the recorded case: %s", data)
	}
	if got := *kase.Steps[4].Reply.Error; got != "$temp-dir/plugins/registry.json does not exist" {
		t.Fatalf("the error of the reply is %q, want the configuration directory as $temp-dir", got)
	}
	if _, ok := kase.Variables["temp-dir"]; !ok {
		t.Fatalf("the recorded case declares no temp-dir variable: %s", data)
	}
}

// TestTheWindowRecordingWritesItsCase records the window case of the node case that PAGE_WIRE_RECORD_WINDOW names
// (docs/spec/cases/page-wire/README.md#producer-runs). It starts the windowed child with the workspace of the node case composed with its
// start case, waits until the page makes no call for windowRecordingQuiet, and writes each workspace change and notice of the node case in
// its order, waiting again after each. The case is written as windowed-<name>.json of the page-wire cases.
func TestTheWindowRecordingWritesItsCase(t *testing.T) {
	name := os.Getenv("PAGE_WIRE_RECORD_WINDOW")
	if name == "" {
		t.Skip("PAGE_WIRE_RECORD_WINDOW names no node case to record")
	}
	dir := filepath.Join("..", "..", "..", "docs", "spec", "cases", "page-wire")
	own, err := pagewire.Read(filepath.Join(dir, name+".json"))
	if err != nil {
		t.Fatal(err)
	}
	composed, err := pagewire.Compose(own, dir)
	if err != nil {
		t.Fatal(err)
	}
	input, lines, configDir := startWindowedChildIn(t, composed.Workspace)
	configDirs := []string{configDir}
	if real, err := filepath.EvalSymlinks(configDir); err == nil && real != configDir {
		configDirs = append(configDirs, real)
	}
	var events []recordedEvent
	collect := func() {
		deadline := time.After(windowedFirstCallLimit)
		for {
			select {
			case line, ok := <-lines:
				if !ok {
					t.Fatal("the child ended before the recording ended")
				}
				record, ok := strings.CutPrefix(line, "call ")
				if !ok {
					t.Fatalf("the line of the child is %q, want a call line", line)
				}
				events = append(events, recordedEvent{call: []byte(record)})
			case <-time.After(windowRecordingQuiet):
				return
			case <-deadline:
				t.Fatalf("the page did not end its calls within %v", windowedFirstCallLimit)
			}
		}
	}
	collect()
	for _, step := range own.Steps {
		workspace, isWorkspace, err := pagewire.WorkspaceChange(step.Change)
		if err != nil {
			t.Fatal(err)
		}
		if isWorkspace {
			writeWorkspace(t, configDir, workspace)
			raw, err := json.Marshal(map[string]json.RawMessage{"change": step.Change})
			if err != nil {
				t.Fatal(err)
			}
			events = append(events, recordedEvent{step: raw})
		}
		if step.Notice == nil {
			continue
		}
		notice := map[string]any{"event": step.Notice.Event}
		if len(step.Notice.Payload) > 0 {
			notice["payload"] = step.Notice.Payload
		}
		line, err := json.Marshal(notice)
		if err != nil {
			t.Fatal(err)
		}
		if _, err := fmt.Fprintf(input, "notice %s\n", line); err != nil {
			t.Fatal(err)
		}
		raw, err := json.Marshal(map[string]any{"notice": notice})
		if err != nil {
			t.Fatal(err)
		}
		events = append(events, recordedEvent{step: raw})
		collect()
	}
	description := own.Description + " The case is recorded from the window, where the page runs its whole start."
	data, err := recordedCase(name, description, events, configDirs)
	if err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(dir, "windowed-"+name+".json"), data, 0o644); err != nil {
		t.Fatal(err)
	}
}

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
// of the child becomes the string variable `$temp-dir`. The case starts with workspace, the stored documents that the child started with,
// and declares each variable of variables that its text names. A call line that is not JSON is an error.
func recordedCase(name, description string, workspace *pagewire.Workspace, variables map[string]pagewire.VariableSpec, events []recordedEvent,
	configDirs []string) ([]byte, error) {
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
	var body bytes.Buffer
	encoder := json.NewEncoder(&body)
	encoder.SetEscapeHTML(false)
	if err := encoder.Encode(map[string]any{"workspace": workspace, "steps": steps}); err != nil {
		return nil, err
	}
	text := string(body.Bytes())
	for _, dir := range configDirs {
		if dir != "" {
			text = strings.ReplaceAll(text, dir, "$temp-dir")
		}
	}
	var members struct {
		Workspace json.RawMessage `json:"workspace"`
		Steps     json.RawMessage `json:"steps"`
	}
	if err := json.Unmarshal([]byte(text), &members); err != nil {
		return nil, err
	}
	// A variable is written with its type, its example when it has one, and its source.
	type variableMember struct {
		Type    json.RawMessage `json:"type"`
		Example json.RawMessage `json:"example,omitempty"`
		Source  string          `json:"source"`
	}
	declared := map[string]variableMember{}
	if strings.Contains(text, "$temp-dir") {
		declared["temp-dir"] = variableMember{Type: json.RawMessage(`"string"`), Source: "host"}
	}
	for variable, spec := range variables {
		if strings.Contains(text, "$"+variable) {
			declared[variable] = variableMember{Type: spec.Type, Example: spec.Example, Source: spec.Source}
		}
	}
	// The members are written in the order of the format; a case without a workspace or a variable has no such member.
	type windowedCase struct {
		Name        string                    `json:"name"`
		Description string                    `json:"description"`
		Replay      bool                      `json:"replay"`
		Window      bool                      `json:"window"`
		Variables   map[string]variableMember `json:"variables,omitempty"`
		Workspace   json.RawMessage           `json:"workspace,omitempty"`
		Steps       json.RawMessage           `json:"steps"`
	}
	kase := windowedCase{Name: "windowed-" + name, Description: description, Replay: true, Window: true, Variables: declared, Steps: members.Steps}
	if workspace != nil {
		kase.Workspace = members.Workspace
	}
	// The layout is the layout of the node recorder (JSON.stringify with two spaces), which escapes no HTML character.
	var data bytes.Buffer
	encoder = json.NewEncoder(&data)
	encoder.SetEscapeHTML(false)
	encoder.SetIndent("", "  ")
	if err := encoder.Encode(kase); err != nil {
		return nil, err
	}
	return data.Bytes(), nil
}

// TestARecordedCaseHoldsTheCallsTheirRepliesAndTheInputsAtTheirPoints builds a window case of two call lines and a notice between them.
func TestARecordedCaseHoldsTheCallsTheirRepliesAndTheInputsAtTheirPoints(t *testing.T) {
	events := []recordedEvent{
		{call: []byte(`{"name":"motion","payload":null,"result":{"reduce":null,"text":"a <b> & c"}}`)},
		{step: json.RawMessage(`{"notice":{"event":"workspace-changed"}}`)},
		{call: []byte(`{"name":"pluginsState","payload":null,"error":"/cfg/plugins/registry.json does not exist"}`)},
	}
	workspace := &pagewire.Workspace{Projects: map[string]any{"format": 4, "projects": []any{map[string]any{"root": "$root"}}}}
	variables := map[string]pagewire.VariableSpec{"root": {Type: json.RawMessage(`"string"`), Source: "host"},
		"unused": {Type: json.RawMessage(`"string"`), Source: "host"}}
	data, err := recordedCase("probe", "d", workspace, variables, events, []string{"/cfg"})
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
	if !strings.Contains(string(data), `"a <b> & c"`) {
		t.Fatalf("the recorded case escapes the characters of its text, which the node recorder writes as they are: %s", data)
	}
	if kase.Workspace == nil || kase.Workspace.Projects == nil {
		t.Fatalf("the recorded case does not start with the workspace of the node case: %s", data)
	}
	if _, ok := kase.Variables["root"]; !ok {
		t.Fatalf("the recorded case does not declare the variable root that its workspace names: %s", data)
	}
	if _, ok := kase.Variables["unused"]; ok {
		t.Fatalf("the recorded case declares the variable unused that it does not name: %s", data)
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
	data, err := recordedCase(name, description, composed.Workspace, composed.Variables, events, configDirs)
	if err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(dir, "windowed-"+name+".json"), data, 0o644); err != nil {
		t.Fatal(err)
	}
}

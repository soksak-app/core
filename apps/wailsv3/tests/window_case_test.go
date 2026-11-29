package adapter_test

import (
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"
	"time"

	"github.com/soksak-app/core/packages/host/go/tests/pagewire"
)

// windowCaseQuietLimit is the time after the last step of a window case in which a call that the case does not record still fails it.
const windowCaseQuietLimit = time.Second

// windowCaseInput is one input of the runner, written before the step with the index before: a workspace change writes the stored
// files of the change into the configuration directory, and a line is written to the child when it is not empty.
type windowCaseInput struct {
	before    int
	workspace *pagewire.Workspace
	line      string
}

// windowCaseInputs returns the workspace changes, the notice steps and the commands of the case, in the order of their steps. A change
// and a notice are written at their step index and a command at its Before index; the inputs of equal index keep the order of the case.
func windowCaseInputs(t *testing.T, kase pagewire.Case) []windowCaseInput {
	var inputs []windowCaseInput
	for i, step := range kase.Steps {
		workspace, isWorkspace, err := pagewire.WorkspaceChange(step.Change)
		if err != nil {
			t.Fatal(err)
		}
		if isWorkspace {
			inputs = append(inputs, windowCaseInput{before: i, workspace: workspace})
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
		inputs = append(inputs, windowCaseInput{before: i, line: "notice " + string(line)})
	}
	for _, command := range kase.Commands {
		params := command.Params
		if len(params) == 0 {
			params = json.RawMessage("{}")
		}
		line, err := json.Marshal(map[string]any{"name": command.Name, "params": params})
		if err != nil {
			t.Fatal(err)
		}
		inputs = append(inputs, windowCaseInput{before: command.Before, line: "command " + string(line)})
	}
	slices.SortStableFunc(inputs, func(a, b windowCaseInput) int { return a.before - b.before })
	return inputs
}

// TestEachWindowCaseReplays replays each window case windowed-*.json of the page-wire cases on the windowed child
// (docs/spec/cases/page-wire/README.md#producer-runs). Each call line of the page is matched with the case by identity, and each command,
// workspace change and notice of the case is written to the child when every call step before its index is played.
func TestEachWindowCaseReplays(t *testing.T) {
	files, err := filepath.Glob(filepath.Join("..", "..", "..", "docs", "spec", "cases", "page-wire", "windowed-*.json"))
	if err != nil {
		t.Fatal(err)
	}
	if len(files) == 0 {
		t.Fatal("the page-wire cases hold no window case")
	}
	for _, file := range files {
		kase, err := pagewire.Read(file)
		if err != nil {
			t.Fatal(err)
		}
		t.Run(kase.Name, func(t *testing.T) { replayWindowCase(t, kase) })
	}
}

// replayWindowCase replays a case with a window on the windowed child: each call line of the page is matched with the case, and each
// workspace change and notice and command of the case is written when every call step before its index is played.
func replayWindowCase(t *testing.T, kase pagewire.Case) {
	t.Helper()
	matcher, err := pagewire.NewWindowMatcher(nil, kase)
	if err != nil {
		t.Fatal(err)
	}
	input, lines, configDir := startWindowedChildIn(t, kase.Workspace)
	pending := windowCaseInputs(t, kase)
	sendCommands := func() {
		for len(pending) > 0 && matcher.Ready(pending[0].before) {
			if pending[0].workspace != nil {
				writeWorkspace(t, configDir, pending[0].workspace)
			}
			if pending[0].line != "" {
				if _, err := fmt.Fprintf(input, "%s\n", pending[0].line); err != nil {
					t.Fatal(err)
				}
			}
			pending = pending[1:]
		}
	}
	sendCommands()
	deadline := time.After(windowedFirstCallLimit)
	var quiet <-chan time.Time
	for {
		select {
		case line, ok := <-lines:
			if !ok {
				t.Fatalf("the child ended before the case ended: %s", matcher.Finish())
			}
			record, ok := strings.CutPrefix(line, "call ")
			if !ok {
				t.Fatalf("the line of the child is %q, want a call line", line)
			}
			if difference := matcher.Check([]byte(record)); difference != "" {
				t.Fatalf("the call line of the page does not match the case: %s", difference)
			}
			sendCommands()
			if len(pending) == 0 && matcher.Finish() == "" && quiet == nil {
				quiet = time.After(windowCaseQuietLimit)
			}
		case <-quiet:
			return
		case <-deadline:
			t.Fatalf("the case did not end within %v: %s", windowedFirstCallLimit, matcher.Finish())
		}
	}
}

// TestTheWindowCaseWritesAWorkspaceChangeBeforeItsNotice reads a case with a workspace change and a notice: the runner writes the stored
// workspace of the change before the notice line, so the page reads the change when the notice reaches it.
func TestTheWindowCaseWritesAWorkspaceChangeBeforeItsNotice(t *testing.T) {
	text := `{"name": "change", "description": "d", "replay": true, "window": true, "steps": [
	  {"change": {"state": "workspace", "value": {"settings": {"format": 1, "gap": 9}}}},
	  {"notice": {"event": "workspace-changed"}}]}`
	file := filepath.Join(t.TempDir(), "case.json")
	if err := os.WriteFile(file, []byte(text), 0o600); err != nil {
		t.Fatal(err)
	}
	kase, err := pagewire.Read(file)
	if err != nil {
		t.Fatal(err)
	}
	inputs := windowCaseInputs(t, kase)
	if len(inputs) != 2 || !strings.HasPrefix(inputs[1].line, "notice ") {
		t.Fatalf("the runner writes %d inputs, want the workspace write and then the notice line", len(inputs))
	}
}

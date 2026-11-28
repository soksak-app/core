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

// windowCaseInput is one line that the runner writes to the child, and the index of the step before which it is written.
type windowCaseInput struct {
	before int
	line   string
}

// windowCaseInputs returns the notice steps and the commands of the case as lines of the child, in the order of their steps. A notice
// is written at its step index and a command at its Before index; the lines of equal index keep the order of the case.
func windowCaseInputs(t *testing.T, kase pagewire.Case) []windowCaseInput {
	var inputs []windowCaseInput
	for i, step := range kase.Steps {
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

// TestTheWindowCaseRunsItsCommands replays the window case window-command-toggle of the page-wire cases on the windowed child. Each call
// line of the page is matched with the case by identity (docs/spec/cases/page-wire/README.md#producer-runs), and each command of the case
// is written to the child when every call step before its index is played.
func TestTheWindowCaseRunsItsCommands(t *testing.T) {
	kase, err := pagewire.Read(filepath.Join("..", "..", "..", "docs", "spec", "cases", "page-wire", "window-command-toggle.json"))
	if err != nil {
		t.Fatal(err)
	}
	matcher, err := pagewire.NewWindowMatcher(nil, kase)
	if err != nil {
		t.Fatal(err)
	}
	input, lines := startWindowedChildWith(t, kase.Workspace)
	pending := windowCaseInputs(t, kase)
	sendCommands := func() {
		for len(pending) > 0 && matcher.Ready(pending[0].before) {
			if _, err := fmt.Fprintf(input, "%s\n", pending[0].line); err != nil {
				t.Fatal(err)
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

package adapter_test

import (
	"encoding/json"
	"fmt"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"github.com/soksak-app/core/packages/host/go/tests/pagewire"
)

// windowCaseQuietLimit is the time after the last step of a window case in which a call that the case does not record still fails it.
const windowCaseQuietLimit = time.Second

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
	input, lines := startWindowedChild(t)
	pending := append([]pagewire.Command(nil), kase.Commands...)
	sendCommands := func() {
		for len(pending) > 0 && matcher.Ready(pending[0].Before) {
			params := pending[0].Params
			if len(params) == 0 {
				params = json.RawMessage("{}")
			}
			line, err := json.Marshal(map[string]any{"name": pending[0].Name, "params": params})
			if err != nil {
				t.Fatal(err)
			}
			if _, err := fmt.Fprintf(input, "command %s\n", line); err != nil {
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

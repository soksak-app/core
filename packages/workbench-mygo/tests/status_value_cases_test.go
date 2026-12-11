package workbench_test

import (
	"encoding/json"
	"os"
	"testing"

	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// statusValueCase is one value of a core status that the specification records (docs/spec/cases/status-values.json): the scenario names
// the fixture of this package that produces the value, and value is the text that the status answers in that fixture.
type statusValueCase struct {
	Name     string `json:"name"`
	Status   string `json:"status"`
	Scenario string `json:"scenario"`
	Value    string `json:"value"`
}

// The recorded status values are the values that core answers in its own fixtures, so a plugin fixture that feeds them feeds the values
// that core sends (docs/spec/plugins.md#plugin-tests). core.chrome follows docs/spec/hosts.md#window-buttons.
// contract: status.values.sessions-recorded-in-the-fixtures, status.values.grid-recorded-in-the-fixtures, status.values.chrome-controls-width-is-the-window-button-end
func TestTheRecordedStatusValuesAreTheValuesCoreAnswers(t *testing.T) {
	text, err := os.ReadFile("../../../docs/spec/cases/status-values.json")
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Cases []statusValueCase `json:"cases"`
	}
	if err := json.Unmarshal(text, &file); err != nil {
		t.Fatal(err)
	}
	if len(file.Cases) == 0 {
		t.Fatal("the status value cases hold no case")
	}
	for _, kase := range file.Cases {
		var got string
		switch kase.Scenario {
		case "one-card":
			stored := &storedHost{projects: []map[string]any{gridProject(oneCard(tab("tab-a", "term")))}}
			if kase.Status == "core.chrome" {
				stored.controls = layout.Rect{X: 7, Y: 13, W: 52, H: 14}
				stored.common = map[string]any{"projectTabs": "top"}
			}
			f := newTabShell(t, stored)
			f.open(t)
			got = f.status(kase.Status)
		case "session-open-unshown":
			f, _ := sessionApplyShell(t)
			got = f.status(kase.Status)
		default:
			t.Fatalf("the case %s names the fixture %q, which this test does not build", kase.Name, kase.Scenario)
		}
		if got != kase.Value {
			t.Errorf("%s: core answers %s, the case records %s", kase.Name, got, kase.Value)
		}
	}
}

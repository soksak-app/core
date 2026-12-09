package workbench_test

import (
	"encoding/json"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

// sourceRefusalCases is the cases file of the error of a status value outside the form of a data component, which the settings tab of
// the web host runs too.
type sourceRefusalCases struct {
	Cases []struct {
		Name      string `json:"name"`
		Component string `json:"component"`
		Sent      string `json:"sent"`
		Error     string `json:"error"`
	} `json:"cases"`
}

// TestASourceRefusalWritesTheValueAsTheWebHostDoesForEachCase sends the JSON text of each case as the value of textprobe.state to a data
// component of the settings page of textprobe and finds the error of the case, which writes the value as JSON.stringify writes it
// (docs/spec/settings.md#declarations).
// contract: settings.source-refusals-by-the-shared-cases
func TestASourceRefusalWritesTheValueAsTheWebHostDoesForEachCase(t *testing.T) {
	text, err := os.ReadFile(filepath.Join("..", "..", "..", "docs", "spec", "cases", "source-refusals.json"))
	if err != nil {
		t.Fatal(err)
	}
	var file sourceRefusalCases
	if err := json.Unmarshal(text, &file); err != nil {
		t.Fatal(err)
	}
	if len(file.Cases) < 3 {
		t.Fatalf("source-refusals.json holds %d cases, fewer than three", len(file.Cases))
	}
	documents := map[string]func(*testing.T) string{"Badge": badgeDocument, "Chip": chipDocument, "Status": statusDocument}
	for _, each := range file.Cases {
		t.Run(each.Name, func(t *testing.T) {
			document := documents[each.Component]
			if document == nil {
				t.Fatalf("no test document declares a %s", each.Component)
			}
			r := newViewRelayWith(t, &surfaceHost{}, document(t))
			surface := r.surface()
			r.f.run("core.settings.open", nil)
			r.f.run("core.settings-tab.plugin", map[string]any{"plugin": "textprobe"})
			r.f.settle()
			r.watchState(surface)
			records := viewCallShowing(t, r.f, r.stored, surface, "runtime.native.call", stateChange(json.RawMessage(each.Sent)))
			want := "plugin textprobe status textprobe.state: " + each.Error
			for _, record := range records {
				if strings.Contains(record.text, want) {
					return
				}
			}
			t.Fatalf("no shown error %q in %+v", want, records)
		})
	}
}

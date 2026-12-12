// The shared cases of the tab error and the tab notices that a service gives a mounted spec surface of its plugin
// (docs/spec/cases/service-tab-reports.json, docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface), which the page and the
// gpuikit workbenches run as well.
package workbench_test

import (
	"encoding/json"
	"os"
	"reflect"
	"strings"
	"testing"
)

// serviceTabReportCases is the file of the shared cases of the tab reports of a service for its spec surface.
type serviceTabReportCases struct {
	Description string `json:"description"`
	Cases       []struct {
		Name  string `json:"name"`
		Steps []struct {
			Call    string          `json:"call"`
			Params  json.RawMessage `json:"params"`
			Result  json.RawMessage `json:"result"`
			Error   string          `json:"error"`
			Refused bool            `json:"refused"`
		} `json:"steps"`
		TabError *string `json:"tabError"`
		Notice   *struct {
			Kind  string `json:"kind"`
			Title string `json:"title"`
			Tab   string `json:"tab"`
		} `json:"notice"`
	} `json:"cases"`
}

// contract: service.serves-its-spec-surfaces
func TestTheServiceTabReportCases(t *testing.T) {
	text, err := os.ReadFile("../../../docs/spec/cases/service-tab-reports.json")
	if err != nil {
		t.Fatal(err)
	}
	decoder := json.NewDecoder(strings.NewReader(string(text)))
	decoder.DisallowUnknownFields()
	var file serviceTabReportCases
	if err := decoder.Decode(&file); err != nil {
		t.Fatalf("service-tab-reports.json: %v", err)
	}
	stored := &surfaceHost{}
	stored.tabs = specTabPorts(&clock{})
	w := newServiceWindowOf(t, stored, specHostDocument(t, t.TempDir()))
	tab := pluginTab(t, w.f, "boxprobe")
	for _, c := range file.Cases {
		var last string
		for at, step := range c.Steps {
			params := json.RawMessage(strings.ReplaceAll(string(step.Params), `"$spec"`, `"`+tab+`"`))
			// A tab error that appears writes its error line at the place of the tab error, as the error of a view does
			// (docs/spec/plugins.md#tab-reports); a notice of the kind error writes its line at the place of its card.
			var shown struct {
				Text  *string `json:"text"`
				Kind  string  `json:"kind"`
				Title string  `json:"title"`
			}
			if step.Error == "" && !step.Refused && json.Unmarshal(params, &shown) == nil {
				switch {
				case step.Call == "tab.error" && shown.Text != nil:
					w.f.declared = append(w.f.declared, shownRecord{"tab error " + tab, *shown.Text})
				case step.Call == "tab.notify" && shown.Kind == "error":
					// default: a notice without a text records its title.
					text := shown.Title
					if shown.Text != nil && *shown.Text != "" {
						text = *shown.Text
					}
					w.f.declared = append(w.f.declared, shownRecord{"card " + gridCardOf(t, w.f, tab), text})
				}
			}
			reply := w.callOf(boxService, "boxprobe", step.Call, params)
			failure, _ := reply["error"].(map[string]any)
			switch {
			case step.Error != "":
				want := strings.ReplaceAll(step.Error, "<plugin>", "boxprobe")
				if failure == nil || failure["message"] != want {
					t.Errorf("%s: step %d %s replied %v, want the error %q", c.Name, at, step.Call, reply, want)
				}
			case step.Refused:
				if failure == nil {
					t.Errorf("%s: step %d %s replied %v, want a refusal", c.Name, at, step.Call, reply)
				}
			case string(step.Result) == `"$id"`:
				id, _ := reply["result"].(string)
				if failure != nil || id == "" {
					t.Errorf("%s: step %d %s replied %v, want a notice id", c.Name, at, step.Call, reply)
				}
				last = id
			default:
				var want any
				if err := json.Unmarshal(step.Result, &want); err != nil {
					t.Fatalf("%s: step %d result: %v", c.Name, at, err)
				}
				if failure != nil || !reflect.DeepEqual(reply["result"], want) {
					t.Errorf("%s: step %d %s replied %v, want the result %v", c.Name, at, step.Call, reply, want)
				}
			}
		}
		if got := gridTabError(t, w.f, tab); !reflect.DeepEqual(got, c.TabError) {
			t.Errorf("%s: core.grid reports the error %q of the spec tab, want %q", c.Name, deref(got), deref(c.TabError))
		}
		if c.Notice == nil {
			continue
		}
		var notices struct {
			Entries []struct {
				ID     string `json:"id"`
				Kind   string `json:"kind"`
				Title  string `json:"title"`
				Source struct {
					Tab string `json:"tab"`
				} `json:"source"`
			} `json:"entries"`
		}
		if err := json.Unmarshal([]byte(w.f.status("core.notices")), &notices); err != nil {
			t.Fatal(err)
		}
		found := false
		for _, entry := range notices.Entries {
			if entry.ID == last {
				found = true
				want := strings.ReplaceAll(c.Notice.Tab, "$spec", tab)
				if entry.Kind != c.Notice.Kind || entry.Title != c.Notice.Title || entry.Source.Tab != want {
					t.Errorf("%s: the notice %s is %s %q of %s, want %s %q of %s", c.Name, last, entry.Kind, entry.Title, entry.Source.Tab,
						c.Notice.Kind, c.Notice.Title, want)
				}
			}
		}
		if !found {
			t.Errorf("%s: the notice center holds no notice %q", c.Name, last)
		}
	}
}

// gridTabError is the error that core.grid reports for the tab tab, nil for none.
func gridTabError(t *testing.T, f *shellFixture, tab string) *string {
	t.Helper()
	var grid struct {
		Cards []struct {
			Tabs []struct {
				Tab   string  `json:"tab"`
				Error *string `json:"error"`
			} `json:"tabs"`
		} `json:"cards"`
	}
	if err := json.Unmarshal([]byte(f.status("core.grid")), &grid); err != nil {
		t.Fatal(err)
	}
	for _, card := range grid.Cards {
		for _, held := range card.Tabs {
			if held.Tab == tab {
				return held.Error
			}
		}
	}
	t.Fatalf("core.grid holds no tab %s", tab)
	return nil
}

// gridCardOf is the content card of core.grid that holds the tab tab.
func gridCardOf(t *testing.T, f *shellFixture, tab string) string {
	t.Helper()
	var grid struct {
		Cards []struct {
			ID   string `json:"id"`
			Tabs []struct {
				Tab string `json:"tab"`
			} `json:"tabs"`
		} `json:"cards"`
	}
	if err := json.Unmarshal([]byte(f.status("core.grid")), &grid); err != nil {
		t.Fatal(err)
	}
	for _, card := range grid.Cards {
		for _, held := range card.Tabs {
			if held.Tab == tab {
				return card.ID
			}
		}
	}
	t.Fatalf("core.grid holds no tab %s", tab)
	return ""
}

// The shared cases of the hold of the timers of a shown notice by the pointer and the keyboard focus on its drawn toast or status line
// (docs/spec/cases/notice-holds.json, docs/spec/notifications.md#places), which the page and the gpuikit workbench run as well. The
// window draws one card with a tab of the plugin notes, which is the card a of the cases; its timers run on the clock of the fixture.
package workbench_test

import (
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"reflect"
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// noticeHoldCase is a case of docs/spec/cases/notice-holds.json.
type noticeHoldCase struct {
	Name  string `json:"name"`
	Steps []struct {
		Show *struct {
			Kind   string `json:"kind"`
			Title  string `json:"title"`
			Source string `json:"source"`
		} `json:"show"`
		Pointer string `json:"pointer"`
		Focus   string `json:"focus"`
		Place   string `json:"place"`
		At      int    `json:"at"`
		Advance int64  `json:"advance"`
	} `json:"steps"`
	Toasts []holdToast `json:"toasts"`
	Lines  []holdLine  `json:"lines"`
}

type holdToast struct {
	Kind      string `json:"kind"`
	Title     string `json:"title"`
	Count     int    `json:"count"`
	Remaining *int64 `json:"remaining"`
}

type holdLine struct {
	Card  string `json:"card"`
	Title string `json:"title"`
}

// contract: notice.holds.cases-hold-the-timers
func TestEachNoticeHoldCaseHoldsItsTimers(t *testing.T) {
	text, err := os.ReadFile(filepath.Join("..", "..", "..", "docs", "spec", "cases", "notice-holds.json"))
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Cases []noticeHoldCase `json:"cases"`
	}
	if err := json.Unmarshal(text, &file); err != nil {
		t.Fatal(err)
	}
	for _, each := range file.Cases {
		t.Run(each.Name, func(t *testing.T) {
			f := layoutShell(t, oneCard(tab("tab-aaaaaa", "notes")))
			card := f.tabbedCards()[0]
			ids := []string{}
			// lineID is the id of the notice that the status line of the card shows, or "" while it shows none.
			lineID := func() string {
				notice, _ := f.gridCards()[card]["notice"].(map[string]any) // silent: a card without a notice reports null.
				if notice == nil {
					return ""
				}
				return notice["id"].(string)
			}
			for _, step := range each.Steps {
				switch {
				case step.Show != nil:
					params := map[string]any{"kind": step.Show.Kind, "title": step.Show.Title}
					if step.Show.Source == "plugin" {
						params["plugin"] = "notes"
					} else {
						params["card"] = card
					}
					if err := f.finish("core.notices.add", params); err != nil {
						t.Fatal(err)
					}
					id := lineID()
					if step.Show.Source == "plugin" {
						id = f.toasts()[0].ID
					}
					ids = append(ids, id)
				case step.Pointer != "":
					name, item := "core.notices.close", ids[step.At]
					if step.Place == "line" {
						name, item = "core.card.notice", card
					}
					node, shown := exposedNode(f.tester.ElementTree(), name, item)
					switch {
					case step.Pointer == "on" && !shown:
						t.Fatalf("the %s of %s is not drawn when the pointer enters it", step.Place, ids[step.At])
					case step.Pointer == "on":
						f.tester.Move(node.Bounds.X+node.Bounds.W/2, node.Bounds.Y+node.Bounds.H/2)
					default:
						f.tester.Move(0, 0)
					}
					f.settle()
					ids = append(ids, "")
				case step.Focus != "":
					if step.Focus == "in" {
						f.run(t, "core.focus.set", fmt.Sprintf(`{"name":"core.notices.close","index":%d}`, closeIndex(t, f, ids[step.At])))
					} else {
						f.run(t, "core.focus.set", `{"name":"core.chrome.notices","index":0}`)
					}
					ids = append(ids, "")
				default:
					f.timers.tick(step.Advance)
					f.settle()
					ids = append(ids, "")
				}
			}
			toasts := []holdToast{}
			for _, toast := range f.toasts() {
				toasts = append(toasts, holdToast{Kind: toast.Kind, Title: toast.Title, Count: toast.Count, Remaining: toast.Remaining})
			}
			if !reflect.DeepEqual(toasts, each.Toasts) {
				t.Errorf("the toasts are %s, want %s", holdText(toasts), holdText(each.Toasts))
			}
			lines := []holdLine{}
			if notice, _ := f.gridCards()[card]["notice"].(map[string]any); notice != nil { // silent: a card without a notice reports null.
				lines = append(lines, holdLine{Card: "a", Title: notice["title"].(string)})
			}
			if !reflect.DeepEqual(lines, each.Lines) {
				t.Errorf("the lines are %s, want %s", holdText(lines), holdText(each.Lines))
			}
		})
	}
}

// closeIndex returns the index of the close control of the toast of the notice id among the elements core.notices.close of the window.
func closeIndex(t *testing.T, f *tabShell, id string) int {
	t.Helper()
	index := 0
	var walk func(nodes []ui.ElementNode) bool
	walk = func(nodes []ui.ElementNode) bool {
		for _, node := range nodes {
			if exposed, ok := node.Key.(workbench.Exposed); ok && exposed.Name == "core.notices.close" {
				if exposed.Item == id {
					return true
				}
				index++
			}
			if walk(node.Children) {
				return true
			}
		}
		return false
	}
	if !walk(f.tester.ElementTree()) {
		t.Fatalf("no close control of the notice %s is drawn", id)
	}
	return index
}

// holdText writes value as JSON for a failure message.
func holdText(value any) string {
	text, err := json.Marshal(value)
	if err != nil {
		return fmt.Sprint(value)
	}
	return string(text)
}

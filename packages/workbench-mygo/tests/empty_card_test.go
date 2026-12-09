// The empty state of an empty card: its line, its add button and the add menu that the button opens under it
// (docs/spec/example-model.md#empty-card). The page workbench and the gpuikit workbench run the same cases
// (docs/spec/cases/empty-card.json), so a case is one statement of the body that the three workbenches meet.
package workbench_test

import (
	"bytes"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"reflect"
	"slices"
	"strings"
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// emptyLine is the line of the empty state, which cardTools of workbench.json declares as empty.
const emptyLine = "열린 탭이 없습니다."

// contract: card.empty.cases-give-the-body
func TestEmptyCardCases(t *testing.T) {
	text, err := os.ReadFile(filepath.Join("..", "..", "..", "docs", "spec", "cases", "empty-card.json"))
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Description string `json:"description"`
		Cases       []struct {
			Name string `json:"name"`
			Card struct {
				Tabs       int  `json:"tabs"`
				Fullscreen bool `json:"fullscreen"`
			} `json:"card"`
			Returns *workbench.EmptyCardState `json:"returns"`
		} `json:"cases"`
	}
	decoder := json.NewDecoder(bytes.NewReader(text))
	decoder.DisallowUnknownFields()
	if err := decoder.Decode(&file); err != nil {
		t.Fatal(err)
	}
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	for _, kase := range file.Cases {
		t.Run(kase.Name, func(t *testing.T) {
			if got := workbench.EmptyCardBody(declared.CardTools, kase.Card.Tabs, kase.Card.Fullscreen); !reflect.DeepEqual(got, kase.Returns) {
				t.Fatalf("the body is %+v, want %+v", got, kase.Returns)
			}
		})
	}
}

// emptyNode is the card node id without tabs (docs/spec/projects.md#persistence).
func emptyNode(id string) map[string]any {
	return map[string]any{"card": id, "data": map[string]any{"tabs": []any{}, "activeId": nil}}
}

// draws tells whether the window draws the text.
func (f *tabShell) draws(text string) bool {
	return slices.Contains(f.tester.Texts(), text)
}

// The body of an empty card shows the line and the add button; the button opens the add menu of the card under it, and a pick adds
// the tab, which takes the place of the empty state. The command refuses a card that holds a tab.
func TestAnEmptyCardShowsItsEmptyStateWhoseButtonOpensTheAddMenu(t *testing.T) {
	f := layoutShell(t, oneCard(tab("tab-aaaaaa", "plain")))
	if f.has("core.card.empty-add", "main") || f.draws(emptyLine) {
		t.Fatalf("a card with a tab shows the empty state: %q", f.tester.Texts())
	}
	if _, err := f.apply("core.tab.close", `{"tab":"tab-aaaaaa"}`); err != nil {
		t.Fatal(err)
	}
	if !f.has("core.card.empty-add", "main") || !f.draws(emptyLine) {
		t.Fatalf("the empty card shows no empty state: %q", f.tester.Texts())
	}
	button := f.box("core.card.empty-add", "main")
	body := f.box("core.card", "main")
	if button.X < body.X || button.X+button.W > body.X+body.W || button.Y < body.Y || button.Y+button.H > body.Y+body.H {
		t.Fatalf("the button %+v stands outside the card %+v", button, body)
	}
	f.click("core.card.empty-add", "main")
	picker := f.read("core.picker")
	if picker["open"] != true || picker["title"] != "새 탭에 무엇을 띄울까" {
		t.Fatalf("the button opened %v", picker)
	}
	// The add menu stands under the button, not under the add tool of the head.
	menu := f.box("core.picker.item", "")
	if menu.Y < button.Y+button.H {
		t.Fatalf("the menu %+v does not stand under the button %+v", menu, button)
	}
	items := picker["items"].([]any)
	index := slices.IndexFunc(items, func(item any) bool { return item.(map[string]any)["name"] == "Plain" })
	if index < 0 {
		t.Fatalf("the add menu lists %v", items)
	}
	if _, err := f.apply("core.picker.pick", fmt.Sprintf(`{"index":%d}`, index)); err != nil {
		t.Fatal(err)
	}
	main, _ := f.layout().card("main")
	if len(main.Tabs) != 1 || main.Tabs[0].Plugin != "plain" {
		t.Fatalf("the pick left the tabs %+v", main.Tabs)
	}
	if f.has("core.card.empty-add", "main") || f.draws(emptyLine) {
		t.Fatalf("the card with a tab keeps the empty state: %q", f.tester.Texts())
	}
	if _, err := f.apply("core.card.empty-add", `{"card":"main"}`); err == nil || err.Error() != "card main is not empty" {
		t.Fatalf("core.card.empty-add on a card with a tab answered %v", err)
	}
}

// The Tab key stops at the button of an empty card, and Return or Space presses it.
func TestTheTabKeyReachesTheButtonOfAnEmptyCard(t *testing.T) {
	for name, key := range map[string]ui.Key{"Return": ui.KeyEnter, "Space": ui.KeySpace} {
		t.Run(name, func(t *testing.T) {
			f := layoutShell(t, treeSpace("spc-aaaaaa", emptyNode("main")))
			reached := false
			for range 40 {
				f.tester.Key(0, ui.KeyTab)
				f.settle()
				if reached = f.tester.Focused("탭 추가") && f.focusedName() == "core.card.empty-add"; reached {
					break
				}
			}
			if !reached {
				t.Fatalf("the Tab key does not reach the button of the empty card; the focus is %q", f.focusedName())
			}
			f.tester.Key(0, key)
			f.settle()
			if picker := f.read("core.picker"); picker["open"] != true || picker["title"] != "새 탭에 무엇을 띄울까" {
				t.Fatalf("%s on the button opened %v", name, picker)
			}
		})
	}
}

// focusedName is the element name of core.focus, or "" when no exposed element has the focus.
func (f *tabShell) focusedName() string {
	f.t.Helper()
	value, err := f.shell.Registry().Read("core.focus")
	if err != nil {
		f.t.Fatal(err)
	}
	focus, _ := jsonOf(f.t, value).(map[string]any) // silent: core.focus is null while no exposed element has the focus.
	name, _ := focus["name"].(string)
	return name
}

// A fullscreen empty card disables its button with the reason of the layout tools, as the add tool of its head.
func TestTheButtonOfAFullscreenEmptyCardIsDisabled(t *testing.T) {
	f := layoutShell(t, treeSpace("spc-aaaaaa", cutNode("x", kidNode(0.5, emptyNode("main")), kidNode(0.5, cardNode("other", tab("t2", "plain"))))))
	if _, err := f.apply("core.card.fullscreen", `{"card":"main"}`); err != nil {
		t.Fatal(err)
	}
	node, ok := exposedNode(f.tester.ElementTree(), "core.card.empty-add", "main")
	if !ok || !node.Disabled {
		t.Fatalf("the button of the fullscreen empty card is %+v", node)
	}
	if _, err := f.apply("core.card.empty-add", `{"card":"main"}`); err == nil || !strings.Contains(err.Error(), "fullscreen") {
		t.Fatalf("core.card.empty-add on a fullscreen card answered %v", err)
	}
}

// A card at the minimum size has a body too low for the line, the gap and the button, so the button stands alone inside the body, and a
// narrow card wraps the line inside its width.
func TestASmallEmptyCardKeepsItsButtonInsideItsBody(t *testing.T) {
	f := layoutShellOfWidth(t, 700, treeSpace("spc-aaaaaa", cutNode("x",
		kidNode(0.45, cutNode("y", kidNode(0.143, emptyNode("main")), kidNode(0.857, cardNode("below", tab("t2", "plain"))))),
		kidNode(0.55, cardNode("other", tab("t3", "plain"))))))
	card := f.box("core.card", "main")
	if card.H > 110 || card.W > 140 {
		t.Fatalf("the card main is %+v, not a small card", card)
	}
	button := f.box("core.card.empty-add", "main")
	if button.W == 0 || button.X < card.X || button.X+button.W > card.X+card.W || button.Y < card.Y || button.Y+button.H > card.Y+card.H {
		t.Fatalf("the button %+v does not stand inside the card %+v", button, card)
	}
	for _, node := range labelledNodes(f.tester.ElementTree(), emptyLine) {
		inside := node.Bounds.Y >= card.Y && node.Bounds.Y+node.Bounds.H <= card.Y+card.H && node.Bounds.X >= card.X && node.Bounds.X+node.Bounds.W <= card.X+card.W
		if inside && node.Bounds.W > 0 {
			t.Fatalf("the line %+v stands in the card %+v whose body is too low for it", node.Bounds, card)
		}
	}
}

// labelledNodes returns the elements whose label is text.
func labelledNodes(nodes []ui.ElementNode, text string) []ui.ElementNode {
	var found []ui.ElementNode
	for _, node := range nodes {
		if node.Label == text {
			found = append(found, node)
		}
		found = append(found, labelledNodes(node.Children, text)...)
	}
	return found
}

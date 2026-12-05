// The commands of the card head run as the page and the gpuikit workbench run them (docs/spec/example-model.md#card-tools,
// docs/spec/host-contract.md#workbench-cases): core.card.menu asks the plugin of a new tab under a tool, core.card.tools lists the
// tools that the head folds into ⋯, core.card.tab-list lists the tabs of a card, core.card.fullscreen presents a card across the plane,
// core.card.close closes a card, core.group.leader makes a card the leader of its level, and core.space.apps lists the tabs of the
// space by card while a card is fullscreen.
package workbench_test

import (
	"encoding/json"
	"fmt"
	"reflect"
	"slices"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// columnSpace is the space spc-aaaaaa whose plane holds a column of card-1, with the tabs t1 and t2, over card-3, with the tab t3, at
// the share share beside card-2, with the tab t4: card-1 and card-3 stand under two cuts and card-2 under one.
func columnSpace(share float64) map[string]any {
	return treeSpace("spc-aaaaaa", cutNode("x",
		kidNode(share, cutNode("y",
			kidNode(0.5, cardNode("card-1", tab("t1", "notes"), tab("t2", "notes"))),
			kidNode(0.5, cardNode("card-3", tab("t3", "notes"))))),
		kidNode(1-share, cardNode("card-2", tab("t4", "notes")))))
}

// heldText is the refusal of a change of the layout of the card id while the card shown is fullscreen.
func heldText(id, shown string) string {
	return fmt.Sprintf("card %s: the layout does not change while card %s is fullscreen; restore the arrangement first", id, shown)
}

// pickKey picks the item key of the open menu through core.picker.pick with its index.
func (f *tabShell) pickKey(key string) {
	f.t.Helper()
	index := slices.Index(f.menu().keys(), key)
	if index < 0 {
		f.t.Fatalf("the open menu %+v has no item %s", f.menu(), key)
	}
	if _, err := f.apply("core.picker.pick", fmt.Sprintf(`{"index": %d}`, index)); err != nil {
		f.t.Fatal(err)
	}
}

// refusedWith applies name with params and fails the test unless it fails with text.
func (f *tabShell) refusedWith(name, params, text string) {
	f.t.Helper()
	if _, err := f.apply(name, params); err == nil || err.Error() != text {
		f.t.Fatalf("%s %s failed with %v, not %q", name, params, err, text)
	}
}

// mustApply applies name with params and fails the test on its error.
func (f *tabShell) mustApply(name, params string) string {
	f.t.Helper()
	answer, err := f.apply(name, params)
	if err != nil {
		f.t.Fatalf("%s %s: %v", name, params, err)
	}
	return answer
}

// storedText is the stored layout as JSON.
func (f *tabShell) storedText() string {
	f.t.Helper()
	text, err := json.Marshal(f.storedLayout())
	if err != nil {
		f.t.Fatal(err)
	}
	return string(text)
}

// actsOf is the acts of the card id in core.grid.
func (f *tabShell) actsOf(id string) map[string]any {
	f.t.Helper()
	card := f.gridCards()[id]
	if card == nil {
		f.t.Fatalf("core.grid reports no card %s", id)
	}
	acts, _ := card["acts"].(map[string]any)
	return acts
}

// contract: card.menu.asks-the-plugin-of-the-new-card
func TestTheMenuOfAToolAsksThePluginOfTheNewTabAndRefusesADisabledTool(t *testing.T) {
	f := layoutShell(t, columnSpace(0.5))
	before := f.storedText()
	f.mustApply("core.card.menu", `{"card": "card-2", "menu": "add"}`)
	if menu := f.menu(); !menu.Open || menu.Title != "새 탭에 무엇을 띄울까" || !slices.Equal(menu.keys(), []string{"notes", "plain"}) {
		t.Fatalf("the add menu is %+v", menu)
	}
	if f.storedText() != before {
		t.Fatal("the menu changed the layout")
	}
	f.mustApply("core.card.menu", `{"card": "card-2", "menu": "add"}`)
	if f.menu().Open {
		t.Fatal("the same command left the menu open")
	}
	for _, menu := range []string{"split-x", "split-y", "group-x", "group-y"} {
		f.mustApply("core.card.menu", fmt.Sprintf(`{"card": "card-2", "menu": %q}`, menu))
		if open := f.menu(); open.Title != "새 위치에 무엇을 띄울까" || !slices.Equal(open.keys(), []string{"notes", "plain"}) {
			t.Fatalf("the %s menu is %+v", menu, open)
		}
	}
	f.mustApply("core.picker.close", `{}`)
	f.mustApply("core.card.fullscreen", `{"card": "card-2"}`)
	f.refusedWith("core.card.menu", `{"card": "card-2", "menu": "add"}`, heldText("card-2", "card-2"))
	if f.menu().Open {
		t.Fatal("a refused menu opened")
	}

	// The low card-2 below card-1 cannot split stacked, and its wide head shows every tool.
	low := layoutShell(t, treeSpace("spc-aaaaaa", cutNode("y",
		kidNode(0.85, cardNode("card-1", tab("t1", "notes"))),
		kidNode(0.15, cardNode("card-2", tab("t4", "notes"))))))
	if acts := low.actsOf("card-2")["split-y"].(map[string]any); acts["enabled"] != false || acts["hidden"] != false {
		t.Fatalf("the low card-2 shows split-y as %v", acts)
	}
	stored := low.storedText()
	low.refusedWith("core.card.menu", `{"card": "card-2", "menu": "split-y"}`, "card card-2 cannot split-y")
	if low.menu().Open || low.storedText() != stored {
		t.Fatal("the refused menu opened or changed the layout")
	}
}

// contract: card.tools.lists-the-folded-tools
func TestTheToolMenuListsTheEnabledToolsThatTheHeadFolds(t *testing.T) {
	f := layoutShell(t, columnSpace(0.7))
	acts := f.actsOf("card-2")
	if acts["tools"] != "menu" {
		t.Fatalf("the head of card-2 does not fold its tools: %v", acts)
	}
	var keys, names []string
	for _, tool := range [][2]string{{"add", "add"}, {"split-x", "x"}, {"split-y", "y"}, {"group-x", "gx"}, {"group-y", "gy"},
		{"leader", "leader"}, {"fullscreen", "fullscreen"}, {"close", "close"}} {
		if state, ok := acts[tool[0]].(map[string]any); ok && state["enabled"] == true && state["hidden"] == true {
			keys, names = append(keys, tool[1]), append(names, state["title"].(string))
		}
	}
	if !slices.Contains(keys, "add") {
		t.Fatalf("the head does not fold the add tool: %v", acts)
	}
	f.mustApply("core.card.tools", `{"card": "card-2"}`)
	menu := f.menu()
	var shown []string
	for _, item := range menu.Items {
		shown = append(shown, item.Name)
	}
	if menu.Title != "카드 도구" || !slices.Equal(menu.keys(), keys) || !slices.Equal(shown, names) {
		t.Fatalf("the tool menu is %+v, not the keys %v", menu, keys)
	}
	if slices.Contains(menu.keys(), "fullscreen") {
		t.Fatal("the tool menu holds the fullscreen toggle that the head keeps")
	}
	f.mustApply("core.card.tools", `{"card": "card-2"}`)
	if f.menu().Open {
		t.Fatal("the same command left the menu open")
	}
	f.mustApply("core.card.tools", `{"card": "card-2"}`)
	f.pickKey("add")
	if menu := f.menu(); !menu.Open || menu.Title != "새 탭에 무엇을 띄울까" {
		t.Fatalf("the add item opened %+v", menu)
	}
}

// contract: card.tab-list.selects-a-tab
func TestTheTabListSelectsAPickedTab(t *testing.T) {
	f := layoutShell(t, columnSpace(0.5))
	f.mustApply("core.card.tab-list", `{"card": "card-1"}`)
	menu := f.menu()
	if menu.Title != "탭 2개" || !slices.Equal(menu.keys(), []string{"t1", "t2"}) || !menu.Items[0].Active || menu.Items[1].Active {
		t.Fatalf("the tab list is %+v", menu)
	}
	f.mustApply("core.card.tab-list", `{"card": "card-1"}`)
	if f.menu().Open {
		t.Fatal("the same command left the list open")
	}
	f.mustApply("core.card.tab-list", `{"card": "card-1"}`)
	f.pickKey("t2")
	if f.menu().Open || f.activeOf("card-1") != "t2" {
		t.Fatalf("the pick left the list open %v and the tab %s", f.menu().Open, f.activeOf("card-1"))
	}
}

// contract: card.fullscreen.toggles-the-presentation
func TestFullscreenPresentsTheCardAndTheSameCommandRestoresIt(t *testing.T) {
	f := layoutShell(t, columnSpace(0.5))
	before := f.storedText()
	f.mustApply("core.card.fullscreen", `{"card": "card-1"}`)
	if grid := f.read("core.grid"); grid["fullscreen"] != "card-1" {
		t.Fatalf("core.grid reports the fullscreen card %v", grid["fullscreen"])
	}
	cards := f.gridCards()
	if cards["card-1"]["fullscreen"] != true || cards["card-1"]["pane"] != 0.0 {
		t.Fatalf("card-1 reports %v", cards["card-1"])
	}
	if cards["card-2"]["fullscreen"] != false || cards["card-2"]["acts"] != nil || cards["card-2"]["pane"] != nil {
		t.Fatalf("the hidden card-2 reports %v", cards["card-2"])
	}
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	acts := f.actsOf("card-1")
	whole, closing := acts["fullscreen"].(map[string]any), acts["close"].(map[string]any)
	if whole["title"] != declared.CardTools["restore"] || closing["enabled"] != false || closing["title"] != declared.CardTools["layout-held"] {
		t.Fatalf("the toggle is %v and the close %v", whole, closing)
	}
	if !f.has("core.card.space-apps", "card-1") || f.has("core.card.tab-list", "card-1") {
		t.Fatal("the head of card-1 does not show the space apps button in place of the tab list")
	}
	if f.storedText() != before {
		t.Fatal("fullscreen changed the stored layout")
	}
	f.mustApply("core.card.fullscreen", `{"card": "card-1"}`)
	if grid := f.read("core.grid"); grid["fullscreen"] != nil || f.storedText() != before {
		t.Fatalf("the same command left %v", grid["fullscreen"])
	}
}

// contract: card.close.closes-or-refuses
func TestCloseClosesTheCardOrRefusesIt(t *testing.T) {
	f := layoutShell(t, columnSpace(0.5))
	f.mustApply("core.card.focus", `{"card": "card-1"}`)
	f.mustApply("core.card.fullscreen", `{"card": "card-1"}`)
	before := f.storedText()
	f.refusedWith("core.card.close", `{"card": "card-2"}`, heldText("card-2", "card-1"))
	if f.storedText() != before {
		t.Fatal("a refused close changed the layout")
	}
	f.mustApply("core.card.fullscreen", `{"card": "card-1"}`)
	if answer := f.mustApply("core.card.close", `{"card": "card-1"}`); answer != `{"closed":true}` {
		t.Fatalf("core.card.close answered %s", answer)
	}
	cards := f.gridCards()
	if cards["card-1"] != nil {
		t.Fatal("card-1 stays in the plane")
	}
	for id, card := range cards {
		if card["focused"] == true {
			t.Fatalf("card %s took the focus of the closed card-1", id)
		}
	}
	f.mustApply("core.card.close", `{"card": "card-3"}`)
	after := f.storedText()
	f.refusedWith("core.card.close", `{"card": "card-2"}`, "card card-2 cannot close")
	if f.storedText() != after {
		t.Fatal("a refused close changed the layout")
	}
}

// contract: group.leader.makes-the-card-lead
func TestTheLeaderCommandMakesTheCardLeadItsLevel(t *testing.T) {
	f := layoutShell(t, treeSpace("spc-aaaaaa", cutNode("x",
		kidNode(0.75, boxNode("card-4", "그룹 1", "card-1", cutNode("x",
			kidNode(0.5, cardNode("card-1", tab("t1", "notes"))),
			kidNode(0.5, cardNode("card-2", tab("t2", "notes")))))),
		kidNode(0.25, cardNode("card-3", tab("t3", "notes"))))),
		treeSpace("spc-bbbbbb", cardNode("card-8", tab("t8", "notes"))))
	if answer := f.mustApply("core.group.leader", `{"card": "card-2"}`); answer != `{"card":"card-2","group":"card-4"}` {
		t.Fatalf("core.group.leader answered %s", answer)
	}
	after := f.storedText()
	if answer := f.mustApply("core.group.leader", `{"card": "card-2"}`); answer != `{"card":"card-2","group":"card-4"}` || f.storedText() != after {
		t.Fatalf("a second application answered %s or changed the layout", answer)
	}
	if group := f.gridCards()["card-4"]["group"].(map[string]any); group["leader"] != "card-2" {
		t.Fatalf("the group record is %v", group)
	}
	if answer := f.mustApply("core.group.leader", `{"card": "card-3"}`); answer != `{"card":"card-3","group":null}` {
		t.Fatalf("core.group.leader of the root level answered %s", answer)
	}
	f.refusedWith("core.group.leader", `{"card": "card-99"}`, "card card-99 is not in the layout of window main")
	f.refusedWith("core.group.leader", `{"card": "card-8"}`, "card card-8 is in space spc-bbbbbb, which is not active")
}

// contract: space.apps.lists-the-tabs-by-card
func TestTheSpaceAppsListTheTabsByCardAndTheirPickMovesFullscreen(t *testing.T) {
	f := layoutShell(t, columnSpace(0.5))
	f.refusedWith("core.space.apps", `{"card": "card-1"}`, "card card-1 is not fullscreen")
	f.mustApply("core.card.fullscreen", `{"card": "card-1"}`)
	f.mustApply("core.space.apps", `{"card": "card-1"}`)
	menu := f.menu()
	type group struct {
		ID, Name string
		Depth    int
	}
	var groups []group
	for _, heading := range menu.Groups {
		groups = append(groups, group{heading.ID, heading.Name, heading.Depth})
	}
	if menu.Title != "스페이스 앱 4개" || !reflect.DeepEqual(groups, []group{{"card-1", "카드 1", 1}, {"card-3", "카드 2", 1}, {"card-2", "카드 3", 0}}) {
		t.Fatalf("the list is %+v", menu)
	}
	if !slices.Equal(menu.keys(), []string{"card-1/t1", "card-1/t2", "card-3/t3", "card-2/t4"}) {
		t.Fatalf("the items are %v", menu.keys())
	}
	for index, item := range menu.Items {
		if item.Group == nil || *item.Group != []string{"card-1", "card-1", "card-3", "card-2"}[index] || item.Active != (index == 0) {
			t.Fatalf("item %d is %+v", index, item)
		}
	}
	f.mustApply("core.space.apps", `{"card": "card-1"}`)
	if f.menu().Open {
		t.Fatal("the same command left the list open")
	}
	f.mustApply("core.space.apps", `{"card": "card-1"}`)
	f.pickKey("card-3/t3")
	if grid := f.read("core.grid"); grid["fullscreen"] != "card-3" {
		t.Fatalf("the pick left the full screen on %v", grid["fullscreen"])
	}
	f.mustApply("core.space.apps", `{"card": "card-3"}`)
	f.pickKey("card-1/t2")
	if grid := f.read("core.grid"); grid["fullscreen"] != "card-1" || f.activeOf("card-1") != "t2" {
		t.Fatalf("the pick left the full screen on %v with the tab %s", grid["fullscreen"], f.activeOf("card-1"))
	}
}

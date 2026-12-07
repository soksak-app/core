// The commands of the card head run as the page and the gpuikit workbench run them (docs/spec/example-model.md#card-tools,
// docs/spec/host-contract.md#workbench-cases): core.card.menu asks the plugin of a new tab under a tool, core.card.tools lists the
// tools that the head folds into ⋯, core.card.tab-list lists the tabs of a card, core.card.fullscreen presents a card across the plane,
// core.card.close closes a card, core.group.leader makes a card the leader of its level, and core.space.apps lists the tabs of the
// space by card while a card is fullscreen.
package workbench_test

import (
	"encoding/json"
	"fmt"
	"maps"
	"reflect"
	"slices"
	"strings"
	"testing"

	"github.com/egoist/mygo/ui"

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
	// A head in the stage bar shows its tools and no ⋯, so the command of ⋯ is refused (docs/spec/example-model.md#card-tools).
	if wide := f.actsOf("card-1"); wide["tools"] != "bar" {
		t.Fatalf("the head of card-1 does not show its tools: %v", wide)
	}
	if _, err := f.apply("core.card.tools", `{"card": "card-1"}`); err == nil || err.Error() != "card card-1 has no tool menu button" {
		t.Fatalf("core.card.tools of a head in the stage bar answered %v", err)
	}
	if f.menu().Open {
		t.Fatal("the refused command opened a menu")
	}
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

// groupedSpaces are the space spc-aaaaaa, whose plane holds the group card card-4 of card-1 and card-2 beside card-3, and the space
// spc-bbbbbb with the card card-8.
func groupedSpaces() []map[string]any {
	return []map[string]any{
		treeSpace("spc-aaaaaa", cutNode("x",
			kidNode(0.75, boxNode("card-4", "그룹 1", "card-1", cutNode("x",
				kidNode(0.5, cardNode("card-1", tab("t1", "plain"))),
				kidNode(0.5, cardNode("card-2", tab("t2", "plain")))))),
			kidNode(0.25, cardNode("card-3", tab("t3", "plain"))))),
		treeSpace("spc-bbbbbb", cardNode("card-8", tab("t8", "plain"))),
	}
}

// tabRows is the tab, the plugin and the title of each tab of the card in core.grid, and its active tab.
func (f *tabShell) tabRows(card string) ([][3]string, string) {
	f.t.Helper()
	entry := f.gridCards()[card]
	if entry == nil {
		f.t.Fatalf("core.grid reports no card %s", card)
	}
	var rows [][3]string
	for _, held := range entry["tabs"].([]any) {
		row := held.(map[string]any)
		rows = append(rows, [3]string{row["tab"].(string), row["plugin"].(string), row["title"].(string)})
	}
	active, _ := entry["active"].(string) // silent: a card without an active tab reports null.
	return rows, active
}

// focusedCard is the card that core.grid reports focused, or "".
func (f *tabShell) focusedCard() string {
	f.t.Helper()
	for id, card := range f.gridCards() {
		if card["focused"] == true {
			return id
		}
	}
	return ""
}

// parentOf is the group card that holds the card in core.grid, or "" in the root level.
func (f *tabShell) parentOf(card string) string {
	f.t.Helper()
	parent, _ := f.gridCards()[card]["parent"].(string) // silent: a card of the root level reports the parent null.
	return parent
}

// answerOf applies name with params and decodes its answer.
func (f *tabShell) answerOf(name, params string) map[string]string {
	f.t.Helper()
	var answer map[string]string
	if err := json.Unmarshal([]byte(f.mustApply(name, params)), &answer); err != nil {
		f.t.Fatal(err)
	}
	return answer
}

// contract: card.add-tab.adds-a-tab
func TestAddTabAddsANamedTabToTheCardOrACardToTheGroup(t *testing.T) {
	f := layoutShell(t, groupedSpaces()...)
	added := f.answerOf("core.card.add-tab", `{"card": "card-3", "plugin": "plain"}`)
	rows, active := f.tabRows("card-3")
	if !reflect.DeepEqual(rows, [][3]string{{"t3", "plain", "t3"}, {added["tab"], "plain", "탭 1"}}) || active != added["tab"] {
		t.Fatalf("card-3 holds %v with the active tab %s after the add of %s", rows, active, added["tab"])
	}
	if focused := f.focusedCard(); focused != "card-3" {
		t.Fatalf("the add focused %q", focused)
	}
	again := f.answerOf("core.card.add-tab", `{"card": "card-3", "plugin": "plain"}`)
	if rows, _ := f.tabRows("card-3"); len(rows) != 3 || rows[2] != [3]string{again["tab"], "plain", "탭 2"} {
		t.Fatalf("a second application left %v", rows)
	}
	grouped := f.answerOf("core.card.add-tab", `{"card": "card-4", "plugin": "plain"}`)
	if rows, _ := f.tabRows("card-5"); !reflect.DeepEqual(rows, [][3]string{{grouped["tab"], "plain", "탭 3"}}) {
		t.Fatalf("the new card card-5 holds %v", rows)
	}
	if parent, focused := f.parentOf("card-5"), f.focusedCard(); parent != "card-4" || focused != "card-5" {
		t.Fatalf("the new card card-5 stands in %q and the focus is on %q", parent, focused)
	}
	before := f.storedText()
	f.refusedWith("core.card.add-tab", `{"card": "card-3", "plugin": "gone"}`, "unknown plugin gone")
	f.refusedWith("core.card.add-tab", `{"card": "card-3", "plugin": "plain", "params": {"path": "a"}}`, "plugin plain declares no tab params")
	f.mustApply("core.card.fullscreen", `{"card": "card-1"}`)
	f.refusedWith("core.card.add-tab", `{"card": "card-3", "plugin": "plain"}`, heldText("card-3", "card-1"))
	f.mustApply("core.card.fullscreen", `{"card": "card-1"}`)
	if f.storedText() != before {
		t.Fatal("a refused add changed the layout")
	}
}

// contract: card.split.puts-a-new-card-beside-the-card
func TestSplitPutsANewCardWithATabBesideTheCardOrTheGroup(t *testing.T) {
	f := layoutShell(t, groupedSpaces()...)
	made := f.answerOf("core.card.split", `{"card": "card-3", "side": "bottom", "plugin": "plain"}`)
	if made["card"] != "card-5" {
		t.Fatalf("the split made %v", made)
	}
	if rows, _ := f.tabRows("card-5"); !reflect.DeepEqual(rows, [][3]string{{made["tab"], "plain", "탭 1"}}) {
		t.Fatalf("the new card card-5 holds %v", rows)
	}
	cards := f.gridCards()
	if below, above := cards["card-5"], cards["card-3"]; below["c0"] != above["c0"] || below["r0"] != above["r1"] {
		t.Fatalf("card-5 %v does not stand below card-3 %v", below, above)
	}
	if focused := f.focusedCard(); focused != "card-5" {
		t.Fatalf("the split focused %q", focused)
	}
	if again := f.answerOf("core.card.split", `{"card": "card-3", "side": "bottom", "plugin": "plain"}`); again["card"] != "card-6" {
		t.Fatalf("a second application made %v", again)
	}
	beside := f.answerOf("core.card.split", `{"card": "card-4", "side": "bottom", "plugin": "plain"}`)
	if beside["card"] != "card-7" || f.parentOf("card-7") != "" {
		t.Fatalf("the split of the group card made %v in %q", beside, f.parentOf("card-7"))
	}
	before := f.storedText()
	f.refusedWith("core.card.split", `{"card": "card-3", "side": "bottom", "plugin": "gone"}`, "unknown plugin gone")
	f.mustApply("core.card.fullscreen", `{"card": "card-1"}`)
	f.refusedWith("core.card.split", `{"card": "card-3", "side": "bottom", "plugin": "plain"}`, heldText("card-3", "card-1"))
	f.mustApply("core.card.fullscreen", `{"card": "card-1"}`)
	if f.storedText() != before {
		t.Fatal("a refused split changed the layout")
	}
}

// contract: group.create.groups-the-card-with-a-new-card
func TestGroupCreateGroupsTheCardOnceAndAgainForANewRequest(t *testing.T) {
	f := layoutShell(t, columnSpace(0.5), treeSpace("spc-bbbbbb", cardNode("card-8", tab("t8", "plain"))))
	params := `{"card": "card-1", "side": "bottom", "plugin": "plain"}`
	made := f.answerOf("core.group.create", params)
	if made["group"] != "card-4" || made["card"] != "card-5" {
		t.Fatalf("core.group.create answered %v", made)
	}
	cards := f.gridCards()
	group := cards["card-4"]["group"].(map[string]any)
	if group["name"] != "그룹 1" || group["leader"] != "card-1" || f.parentOf("card-1") != "card-4" || f.parentOf("card-5") != "card-4" {
		t.Fatalf("the group card is %v", cards["card-4"])
	}
	if rows, _ := f.tabRows("card-5"); !reflect.DeepEqual(rows, [][3]string{{made["tab"], "plain", "탭 1"}}) {
		t.Fatalf("the new card card-5 holds %v", rows)
	}
	if cards["card-4"]["leader"] != true || f.focusedCard() != "card-5" {
		t.Fatalf("the group card leads %v and the focus is on %q", cards["card-4"]["leader"], f.focusedCard())
	}
	after := f.storedText()
	if again := f.answerOf("core.group.create", params); !reflect.DeepEqual(again, made) || f.storedText() != after {
		t.Fatalf("a second application answered %v or changed the layout", again)
	}
	request := `{"card": "card-1", "side": "right", "plugin": "plain", "request": "r1"}`
	first := f.answerOf("core.group.create", request)
	if first["group"] != "card-6" || first["card"] != "card-7" {
		t.Fatalf("the new request answered %v", first)
	}
	regrouped := f.storedText()
	if again := f.answerOf("core.group.create", request); !reflect.DeepEqual(again, first) || f.storedText() != regrouped {
		t.Fatalf("the answered request answered %v or changed the layout", again)
	}
	f.refusedWith("core.group.create", `{"card": "card-2", "side": "bottom", "plugin": "plain", "request": ""}`,
		"core.group.create: request must be a string of 1 to 128 characters")
	f.refusedWith("core.group.create", `{"card": "card-2", "side": "bottom", "plugin": "gone"}`, "unknown plugin gone")
	f.refusedWith("core.group.create", `{"card": "card-99", "side": "bottom", "plugin": "plain"}`, "card card-99 is not in the layout of window main")
	f.refusedWith("core.group.create", `{"card": "card-8", "side": "bottom", "plugin": "plain"}`, "card card-8 is in space spc-bbbbbb, which is not active")
	f.mustApply("core.card.fullscreen", `{"card": "card-2"}`)
	f.refusedWith("core.group.create", `{"card": "card-2", "side": "bottom", "plugin": "plain"}`, heldText("card-2", "card-2"))
	f.mustApply("core.card.fullscreen", `{"card": "card-2"}`)
	if f.storedText() != regrouped {
		t.Fatal("a refused group changed the layout")
	}
}

// contract: tab.close.new-tabs-take-other-ids
func TestANewTabTakesNoIdentifierOfAClosedTab(t *testing.T) {
	f := layoutShell(t, treeSpace("spc-aaaaaa", cutNode("x",
		kidNode(0.5, cardNode("card-1", tab("tab-ffffff", "plain"), tab("tab-cccccc", "plain"))),
		kidNode(0.5, cardNode("card-2", tab("tab-dddddd", "plain"))))))
	if answer := f.mustApply("core.tab.close", `{"tab": "tab-cccccc"}`); answer != `{"closed":true}` {
		t.Fatalf("the tab close answered %s", answer)
	}
	if answer := f.mustApply("core.card.close", `{"card": "card-2"}`); answer != `{"closed":true}` {
		t.Fatalf("the card close answered %s", answer)
	}
	// The source gives the bytes of tab-cccccc, then of tab-dddddd, then of tab-eeeeee.
	f.ids.queued = []byte{2, 2, 2, 2, 2, 2, 3, 3, 3, 3, 3, 3, 4, 4, 4, 4, 4, 4}
	added := f.answerOf("core.card.add-tab", `{"card": "card-1", "plugin": "plain"}`)
	if added["tab"] != "tab-eeeeee" || len(f.ids.queued) != 0 {
		t.Fatalf("the new tab is %s, and %d queued bytes were not drawn", added["tab"], len(f.ids.queued))
	}
}

// contract: card.commands.refuse-a-plugin-without-a-surface
func TestCardCommandsRefuseALoadedPluginWithoutASurfaceAsAnUnknownPlugin(t *testing.T) {
	f := layoutShell(t, groupedSpaces()...)
	before := f.storedText()
	// fieldprobe declares sections and no surface, so it has no tab.
	for command, params := range map[string]string{
		"core.card.add-tab": `{"card": "card-3", "plugin": "fieldprobe"}`,
		"core.card.split":   `{"card": "card-3", "side": "right", "plugin": "fieldprobe"}`,
		"core.group.create": `{"card": "card-3", "side": "bottom", "plugin": "fieldprobe"}`,
	} {
		f.refusedWith(command, params, "unknown plugin fieldprobe")
	}
	if f.storedText() != before {
		t.Fatal("a refused command changed the layout")
	}
}

// contract: picker.items.draw-their-icons
func TestEachItemOfTheMenusOfTheCardHeadDrawsItsIcon(t *testing.T) {
	f := layoutShell(t, columnSpace(0.7))
	icons := func() map[string]bool {
		drawn := map[string]bool{}
		for _, item := range f.menu().Items {
			drawn[item.Key] = item.Icon
		}
		return drawn
	}
	f.mustApply("core.card.menu", `{"card": "card-1", "menu": "add"}`)
	if drawn := icons(); !reflect.DeepEqual(drawn, map[string]bool{"notes": true, "plain": true}) {
		t.Fatalf("the add menu draws the icons %v", drawn)
	}
	f.mustApply("core.card.tab-list", `{"card": "card-1"}`)
	if drawn := icons(); !reflect.DeepEqual(drawn, map[string]bool{"t1": true, "t2": true}) {
		t.Fatalf("the tab list draws the icons %v", drawn)
	}
	f.mustApply("core.card.tools", `{"card": "card-2"}`)
	if drawn := icons(); len(drawn) == 0 || slices.Contains(slices.Collect(maps.Values(drawn)), false) {
		t.Fatalf("the tool menu draws the icons %v", drawn)
	}
	f.mustApply("core.picker.close", `{}`)
	f.mustApply("core.card.fullscreen", `{"card": "card-1"}`)
	f.mustApply("core.space.apps", `{"card": "card-1"}`)
	if drawn := icons(); len(drawn) != 4 || slices.Contains(slices.Collect(maps.Values(drawn)), false) {
		t.Fatalf("the space apps draw the icons %v", drawn)
	}
}

// contract: picker.escape-closes-the-layer
func TestEachKeyOfThePickerCloseClosesTheMenuOfTheCardHead(t *testing.T) {
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	keys := []string{}
	for _, row := range declared.Shortcuts {
		if row.Owner == "workbench" && row.Command == "core.picker.close" {
			keys = append(keys, row.Key)
		}
	}
	if len(keys) == 0 {
		t.Fatal("the shortcut table binds no key to core.picker.close")
	}
	for _, key := range keys {
		mods, code, err := workbench.ParseShortcut(key)
		if err != nil {
			t.Fatal(err)
		}
		f := layoutShell(t, columnSpace(0.5))
		before := f.storedText()
		f.mustApply("core.card.tab-list", `{"card": "card-1"}`)
		if !f.menu().Open {
			t.Fatal("the tab list did not open")
		}
		f.tester.Key(mods, code)
		f.settle()
		if f.menu().Open || f.storedText() != before {
			t.Fatalf("%s left the menu open %v or changed the layout", key, f.menu().Open)
		}
	}
}

// contract: picker.arrows-move-between-the-items
func TestTheArrowKeysMoveTheFocusBetweenTheItemsOfTheMenu(t *testing.T) {
	f := layoutShell(t, columnSpace(0.5))
	before := f.storedText()
	f.mustApply("core.card.tab-list", `{"card": "card-1"}`)
	f.settle()
	menu := f.menu()
	count := len(menu.Items)
	if count < 2 {
		t.Fatalf("the tab list holds %d items", count)
	}
	active := -1
	for index, item := range menu.Items {
		if item.Active {
			active = index
		}
	}
	focused := func() int {
		menu := f.menu()
		if menu.Focused == nil {
			t.Fatal("no item of the menu holds the focus")
		}
		return *menu.Focused
	}
	if got := focused(); got != active {
		t.Fatalf("the menu opens with the focus on %d, not on the shown tab %d", got, active)
	}
	key := func(key ui.Key) int {
		f.tester.Key(0, key)
		f.settle()
		return focused()
	}
	if got := key(ui.KeyDown); got != (active+1)%count {
		t.Fatalf("ArrowDown focused %d", got)
	}
	if got := key(ui.KeyUp); got != active {
		t.Fatalf("ArrowUp focused %d", got)
	}
	if got := key(ui.KeyUp); got != (active-1+count)%count {
		t.Fatalf("ArrowUp from the first item focused %d", got)
	}
	if got := key(ui.KeyDown); got != active {
		t.Fatalf("ArrowDown from the last item focused %d", got)
	}
	if !f.menu().Open || f.storedText() != before {
		t.Fatalf("the arrow keys closed the menu %v or changed the layout", f.menu().Open)
	}
}

// contract: picker.enter-and-space-pick-the-focused-item
func TestEnterAndSpacePickTheFocusedItemOfTheMenu(t *testing.T) {
	for _, key := range []ui.Key{ui.KeyEnter, ui.KeySpace} {
		f := layoutShell(t, columnSpace(0.5))
		f.mustApply("core.card.tab-list", `{"card": "card-1"}`)
		f.settle()
		f.tester.Key(0, ui.KeyDown)
		f.settle()
		menu := f.menu()
		if menu.Focused == nil {
			t.Fatal("no item of the menu holds the focus")
		}
		want := menu.Items[*menu.Focused].Key
		f.tester.Key(0, key)
		f.settle()
		if f.menu().Open || f.activeOf("card-1") != want {
			t.Fatalf("key %v left the menu open %v and the tab %s, not %s", key, f.menu().Open, f.activeOf("card-1"), want)
		}
	}
}

// contract: card.focus.restores-the-arrangement
func TestAFocusOfAHiddenCardRestoresTheArrangement(t *testing.T) {
	f := layoutShell(t, columnSpace(0.5))
	focused := func() []string {
		ids := []string{}
		for id, card := range f.gridCards() {
			if card["focused"] == true {
				ids = append(ids, id)
			}
		}
		return ids
	}
	fullscreen := func() any { return f.read("core.grid")["fullscreen"] }
	f.mustApply("core.card.fullscreen", `{"card": "card-1"}`)
	f.mustApply("core.card.focus", `{"card": "card-1"}`)
	if fullscreen() != "card-1" || !slices.Equal(focused(), []string{"card-1"}) {
		t.Fatalf("a focus of the fullscreen card left %v focused %v", fullscreen(), focused())
	}
	f.mustApply("core.card.focus", `{"card": null}`)
	if fullscreen() != "card-1" || len(focused()) != 0 {
		t.Fatalf("a focus of no card left %v focused %v", fullscreen(), focused())
	}
	f.mustApply("core.card.focus", `{"card": "card-2"}`)
	if fullscreen() != nil || !slices.Equal(focused(), []string{"card-2"}) {
		t.Fatalf("a focus of the hidden card-2 left %v focused %v", fullscreen(), focused())
	}
}

// contract: card.commands.refuse-an-unknown-card
func TestTheCommandsOfACardRefuseAnUnknownCard(t *testing.T) {
	f := layoutShell(t, columnSpace(0.5))
	before := f.storedText()
	for _, command := range []struct{ name, params string }{
		{"core.card.focus", `{"card": "card-9"}`},
		{"core.card.menu", `{"card": "card-9", "menu": "add"}`},
		{"core.card.tools", `{"card": "card-9"}`},
		{"core.card.tab-list", `{"card": "card-9"}`},
		{"core.space.apps", `{"card": "card-9"}`},
		{"core.card.fullscreen", `{"card": "card-9"}`},
		{"core.card.close", `{"card": "card-9"}`},
		{"core.card.add-tab", `{"card": "card-9", "plugin": "notes"}`},
		{"core.card.split", `{"card": "card-9", "side": "right", "plugin": "notes"}`},
	} {
		if _, err := f.apply(command.name, command.params); err == nil || err.Error() != "no card card-9" {
			t.Errorf("%s %s failed with %v, not %q", command.name, command.params, err, "no card card-9")
		}
	}
	if f.storedText() != before {
		t.Fatal("a refused command changed the layout")
	}
}

// contract: grid.focused.reports-the-focused-card
func TestTheGridReportsTheFocusedCard(t *testing.T) {
	f := layoutShell(t, treeSpace("spc-aaaaaa", cutNode("x",
		kidNode(0.75, boxNode("card-4", "그룹 1", "card-1", cutNode("x",
			kidNode(0.5, cardNode("card-1", tab("t1", "notes"))),
			kidNode(0.5, cardNode("card-2", tab("t2", "notes")))))),
		kidNode(0.25, cardNode("card-3", tab("t3", "notes"))))))
	focused := func() []string {
		ids := []string{}
		for id, card := range f.gridCards() {
			if card["focused"] == true {
				ids = append(ids, id)
			}
		}
		slices.Sort(ids)
		return ids
	}
	for _, step := range []struct{ card, want string }{{`"card-3"`, "card-3"}, {`"card-4"`, "card-1"}, {"null", ""}} {
		f.mustApply("core.card.focus", `{"card": `+step.card+`}`)
		want := []string{}
		if step.want != "" {
			want = append(want, step.want)
		}
		if !slices.Equal(focused(), want) {
			t.Fatalf("after core.card.focus of %s core.grid reports %v focused, not %v", step.card, focused(), want)
		}
	}
}

// contract: grid.minimum.holds-the-minimum-card-width
func TestTheGridKeepsEachCardAtLeastTheMinimumCardWidth(t *testing.T) {
	f := layoutShell(t, columnSpace(0.5))
	if minimum := f.read("core.grid")["minimum"]; !reflect.DeepEqual(minimum, map[string]any{"width": 127.0, "height": 96.0}) {
		t.Fatalf("core.grid reports the minimum %v, not 127x96", minimum)
	}
	split := `{"card": "card-2", "side": "right", "plugin": "notes"}`
	// Each split toward right adds a card to the row of card-2, so the cards of the row narrow until a split is refused.
	var refusal error
	for step := 0; step < 20 && refusal == nil; step++ {
		_, refusal = f.apply("core.card.split", split)
	}
	if refusal == nil || !strings.HasSuffix(refusal.Error(), "below its minimum 127x96") {
		t.Fatalf("the split of card-2 is refused with %v, not the minimum card width", refusal)
	}
	before := f.storedText()
	if _, err := f.apply("core.card.split", split); err == nil {
		t.Fatal("the split is not refused again")
	}
	if f.storedText() != before {
		t.Fatal("a refused split changed the layout")
	}
}

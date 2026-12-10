// The owner of a group (docs/spec/groups.md#owned-groups): core.layout.apply with owner true records the calling tab in the box of the
// group card, and the group is released when its owner goes. The page runs the same statements in test/layout-operations.test.mjs.
package workbench_test

import (
	"context"
	"encoding/json"
	"math"
	"os"
	"reflect"
	"strings"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// applyAs runs the command name with params as a view call of the tab surface, whose caller is that surface
// (docs/spec/exposure.md#the-caller-of-a-command), and returns its answer as JSON, nil for an answer null, or its error.
func (f *tabShell) applyAs(surface, name, params string) (map[string]any, error) {
	f.t.Helper()
	var value any
	var failure error
	answered := false
	f.shell.Registry().RunLaterOn(name, json.RawMessage(params), surface, func(held any, err error) { value, failure, answered = held, err, true })
	f.settle()
	if !answered {
		f.t.Fatalf("%s %s did not answer", name, params)
	}
	if failure != nil {
		return nil, failure
	}
	// A command that answers null, such as core.card.badge, answers no object.
	answer := jsonOf(f.t, value)
	if answer == nil {
		return nil, nil
	}
	held, ok := answer.(map[string]any)
	if !ok {
		f.t.Fatalf("%s %s answered %v, not an object", name, params, answer)
	}
	return held, nil
}

// boxData is the data of the box of the group card id in the stored layout of core.layout, or nil when no box has that identifier.
func (f *tabShell) boxData(id string) map[string]any {
	f.t.Helper()
	var find func(node map[string]any) map[string]any
	find = func(node map[string]any) map[string]any {
		if node == nil {
			return nil
		}
		if node["box"] == id {
			data, _ := node["data"].(map[string]any)
			return data
		}
		if inner, ok := node["inner"].(map[string]any); ok {
			return find(inner)
		}
		kids, _ := node["kids"].([]any)
		for _, kid := range kids {
			child, _ := kid.(map[string]any)["node"].(map[string]any)
			if found := find(child); found != nil {
				return found
			}
		}
		return nil
	}
	state, _ := f.storedLayout()["state"].(map[string]any)
	root, _ := state["root"].(map[string]any)
	return find(root)
}

// ownedRoom is a window of card a with the owner tab tab-aaaaaa beside card b with tab-bbbbbb, in which tab-aaaaaa arranges card b
// and a new card as the group Room with owner true; it returns the shell and the answer of the apply.
func ownedRoom(t *testing.T) (*tabShell, map[string]any) {
	t.Helper()
	f := layoutShell(t, treeSpace("spc-aaaaaa", cutNode("x", kidNode(0.3, cardNode("a", tab("tab-aaaaaa", "plain"))),
		kidNode(0.7, cardNode("b", tab("tab-bbbbbb", "plain"))))))
	tree := `{"direction":"column","children":[{"tabs":[{"tab":"tab-bbbbbb"}]},{"tabs":[{"plugin":"notes"}]}]}`
	applied, err := f.applyAs("tab-aaaaaa", "core.layout.apply", `{"group":{"name":"Room","card":"b"},"tree":`+tree+`,"owner":true}`)
	if err != nil {
		t.Fatal(err)
	}
	return f, applied
}

// contract: layout.apply.group-owner
func TestALayoutApplyWithOwnerRecordsTheCallingTabAsTheOwnerOfTheGroup(t *testing.T) {
	f, applied := ownedRoom(t)
	room, _ := applied["group"].(string)
	data := f.boxData(room)
	if data["name"] != "Room" || data["owner"] != "tab-aaaaaa" || len(data) != 3 {
		t.Fatalf("the box of the group holds %v, want {name: Room, leader, owner: tab-aaaaaa}", data)
	}
	tree, _ := json.Marshal(applied["tree"])
	request := `{"group":"` + room + `","tree":` + string(tree)
	// The owner applies again, with or without owner, and keeps its record; the plan takes the member and changes nothing.
	if _, err := f.applyAs("tab-aaaaaa", "core.layout.apply", request+`,"owner":true}`); err != nil {
		t.Fatal(err)
	}
	if _, err := f.applyAs("tab-aaaaaa", "core.layout.apply", request+`}`); err != nil {
		t.Fatal(err)
	}
	if got := f.boxData(room)["owner"]; got != "tab-aaaaaa" {
		t.Fatalf("a repeated apply of the owner left the owner %v", got)
	}
	before := f.storedLayout()
	if plan, err := f.applyAs("tab-aaaaaa", "core.layout.plan", request+`,"owner":true}`); err != nil || plan["feasible"] != true {
		t.Fatalf("the plan of the owner answered %v, %v", plan, err)
	}
	if !reflect.DeepEqual(f.storedLayout(), before) {
		t.Fatal("the plan with owner changed the layout")
	}
	// The refusals of owned groups, the same for the plan and the apply.
	for _, refusal := range []struct{ command, params, caller, want string }{
		{"core.layout.plan", request + `,"owner":"yes"}`, "tab-aaaaaa", "owner yes is not a tab"},
		{"core.layout.apply", request + `,"owner":false}`, "tab-aaaaaa", "owner must be true or a tab identifier"},
		{"core.layout.apply", request + `,"owner":""}`, "tab-aaaaaa", "owner must be true or a tab identifier"},
		{"core.layout.apply", `{"tree":` + string(tree) + `,"owner":true}`, "tab-aaaaaa", "owner needs group"},
		{"core.layout.plan", `{"tree":` + string(tree) + `,"owner":true}`, "tab-aaaaaa", "owner needs group"},
		{"core.layout.apply", request + `,"owner":true}`, "tab-zzzzzz", "owner needs a caller tab; tab-zzzzzz is not a tab"},
		{"core.layout.apply", request + `,"owner":true}`, "tab-bbbbbb", "group " + room + " is owned by tab-aaaaaa"},
		{"core.layout.plan", request + `,"owner":true}`, "tab-bbbbbb", "group " + room + " is owned by tab-aaaaaa"},
	} {
		if _, err := f.applyAs(refusal.caller, refusal.command, refusal.params); err == nil || err.Error() != refusal.want {
			t.Fatalf("%s %s from %s failed with %v, want %s", refusal.command, refusal.params, refusal.caller, err, refusal.want)
		}
		if !reflect.DeepEqual(f.storedLayout(), before) {
			t.Fatalf("the refused %s changed the layout", refusal.want)
		}
	}
	// A caller that is no surface names its kind.
	if _, err := f.apply("core.layout.apply", request+`,"owner":true}`); err == nil || err.Error() != "owner needs a caller tab; core is not a tab" {
		t.Fatalf("the apply of core failed with %v", err)
	}
}

// plainService is the service surface of the plugin plain in layoutServicePlugins.
const plainService = "service/" + windowName + "/plain"

// layoutServicePlugins is layoutPlugins in which plain also runs a service (docs/spec/plugins.md#services).
var layoutServicePlugins = strings.Replace(layoutPlugins, `"surface": {"composition": {"kind": "view", "page": "ui/plain.html"}}`,
	`"service": {"page": "ui/service.html"}, "surface": {"composition": {"kind": "view", "page": "ui/plain.html"}}`, 1)

// contract: layout.apply.group-owner-for-tab
func TestALayoutApplyWithOwnerNamingATabRecordsThatTabForACallerOfItsPlugin(t *testing.T) {
	if layoutServicePlugins == layoutPlugins {
		t.Fatal("the plugin plain declares no service")
	}
	stored := &storedHost{installed: layoutServicePlugins, projects: []map[string]any{gridProject(treeSpace("spc-aaaaaa",
		cutNode("x", kidNode(0.3, cardNode("a", tab("tab-aaaaaa", "plain"))), kidNode(0.4, cardNode("b", tab("tab-bbbbbb", "plain"))),
			kidNode(0.3, cardNode("c", tab("tab-cccccc", "notes"))))))}}
	stored.extra = map[string]workbench.HostCall{"viewReload": func(context.Context, json.RawMessage) (any, error) { return nil, nil }}
	f := newTabShell(t, stored)
	f.open(t)
	if kind := f.status("core.surfaces"); !strings.Contains(kind, plainService) {
		t.Fatalf("the window holds no service of plain: %s", kind)
	}
	tree := `{"direction":"column","children":[{"tabs":[{"tab":"tab-bbbbbb"}]},{"tabs":[{"plugin":"notes"}]}]}`
	request := func(owner string) string {
		return `{"group":{"name":"Room","card":"b"},"tree":` + tree + `,"owner":` + owner + `}`
	}
	before := f.storedLayout()
	// The refusals of a named owner, the same for the plan and the apply; none changes the layout.
	for _, refusal := range []struct{ command, owner, caller, want string }{
		{"core.layout.apply", `"tab-zzzzzz"`, plainService, "owner tab-zzzzzz is not a tab"},
		{"core.layout.plan", `"tab-zzzzzz"`, plainService, "owner tab-zzzzzz is not a tab"},
		{"core.layout.apply", `"tab-cccccc"`, plainService, "owner tab-cccccc is a tab of plugin notes, not of the caller plugin plain"},
		{"core.layout.plan", `"tab-aaaaaa"`, "tab-cccccc", "owner tab-aaaaaa is a tab of plugin plain, not of the caller plugin notes"},
		{"core.layout.apply", `true`, plainService, "owner needs a caller tab; " + plainService + " is not a tab"},
	} {
		if _, err := f.applyAs(refusal.caller, refusal.command, request(refusal.owner)); err == nil || err.Error() != refusal.want {
			t.Fatalf("%s owner %s from %s failed with %v, want %s", refusal.command, refusal.owner, refusal.caller, err, refusal.want)
		}
		if !reflect.DeepEqual(f.storedLayout(), before) {
			t.Fatalf("the refused %s changed the layout", refusal.want)
		}
	}
	// A caller that is no surface of a plugin cannot ask for a tab.
	if _, err := f.apply("core.layout.apply", request(`"tab-aaaaaa"`)); err == nil || err.Error() != "owner tab-aaaaaa needs a caller surface of its plugin" {
		t.Fatalf("the apply of core for a tab failed with %v", err)
	}
	// The plan of the service takes the named owner and changes nothing; the apply records the named tab.
	if plan, err := f.applyAs(plainService, "core.layout.plan", request(`"tab-aaaaaa"`)); err != nil || plan["feasible"] != true {
		t.Fatalf("the plan of the service answered %v, %v", plan, err)
	}
	if !reflect.DeepEqual(f.storedLayout(), before) {
		t.Fatal("the plan with a named owner changed the layout")
	}
	applied, err := f.applyAs(plainService, "core.layout.apply", request(`"tab-aaaaaa"`))
	if err != nil {
		t.Fatal(err)
	}
	room, _ := applied["group"].(string)
	if data := f.boxData(room); data["name"] != "Room" || data["owner"] != "tab-aaaaaa" || len(data) != 3 {
		t.Fatalf("the box of the group holds %v, want {name: Room, leader, owner: tab-aaaaaa}", data)
	}
	// The service applies again for its owner tab, and a tab may name itself; another tab of the plugin is refused as another owner.
	appliedTree, _ := json.Marshal(applied["tree"])
	again := `{"group":"` + room + `","tree":` + string(appliedTree) + `,"owner":`
	for _, caller := range []string{plainService, "tab-aaaaaa"} {
		if _, err := f.applyAs(caller, "core.layout.apply", again+`"tab-aaaaaa"}`); err != nil {
			t.Fatalf("the apply of %s for its owner tab failed with %v", caller, err)
		}
	}
	owned := f.storedLayout()
	if _, err := f.applyAs(plainService, "core.layout.apply", again+`"tab-bbbbbb"}`); err == nil || err.Error() != "group "+room+" is owned by tab-aaaaaa" {
		t.Fatalf("the apply for another owner failed with %v", err)
	}
	if !reflect.DeepEqual(f.storedLayout(), owned) {
		t.Fatal("the refused apply for another owner changed the layout")
	}
	// The named owner ends with its tab as any owner does.
	f.run(t, "core.tab.close", `{"tab":"tab-aaaaaa"}`)
	if got := f.groupOwner(room); got != "" {
		t.Fatalf("the group keeps the owner %q after its tab closed", got)
	}
}

// contract: layout.group-owner.release
func TestAGroupIsReleasedWhenItsOwnerTabClosesAndKeepsItsNameAndLeader(t *testing.T) {
	f, applied := ownedRoom(t)
	room, _ := applied["group"].(string)
	leader := f.boxData(room)["leader"]
	if menu := f.groupOwner(room); menu != "tab-aaaaaa" {
		t.Fatalf("the owner of the group is %q", menu)
	}
	f.run(t, "core.tab.close", `{"tab":"tab-aaaaaa"}`)
	if got := f.boxData(room); !reflect.DeepEqual(got, map[string]any{"name": "Room", "leader": leader}) {
		t.Fatalf("the box of the released group holds %v", got)
	}
	if menu := f.groupOwner(room); menu != "" {
		t.Fatalf("the released group keeps the owner %q", menu)
	}
}

// ownedSpace is a stored space whose root is the group grp-aaaaaa owned by owner, with tools, choices and choice, over the cards c and
// d, whose tab tab-dddddd is of plugin.
func ownedSpace(owner, plugin string) map[string]any {
	box := boxNode("grp-aaaaaa", "Room", "c", cutNode("y", kidNode(0.5, cardNode("c", tab("tab-cccccc", "plain"))),
		kidNode(0.5, cardNode("d", tab("tab-dddddd", plugin)))))
	data := box["data"].(map[string]any)
	data["owner"], data["tools"], data["choices"], data["choice"] = owner, []any{"fullscreen"}, []any{"a", "b"}, "a"
	return treeSpace("spc-aaaaaa", box)
}

// contract: layout.group-owner.release
func TestAStoredGroupWhoseOwnerIsAbsentOrNotLoadedOpensReleased(t *testing.T) {
	kept := layoutShell(t, ownedSpace("tab-dddddd", "plain"))
	if got := kept.boxData("grp-aaaaaa"); got["owner"] != "tab-dddddd" || len(got) != 6 {
		t.Fatalf("a stored group whose owner holds opens with %v", got)
	}
	for _, space := range []map[string]any{ownedSpace("tab-gone00", "plain"), ownedSpace("tab-dddddd", "gone")} {
		f := layoutShell(t, space)
		if got := f.boxData("grp-aaaaaa"); !reflect.DeepEqual(got, map[string]any{"name": "Room", "leader": "c"}) {
			t.Fatalf("a stored group whose owner does not hold opens with %v", got)
		}
	}
}

// groupOwner is the owner of the group card id that the close menu of the workbench reads, "" for a group of the person.
func (f *tabShell) groupOwner(id string) string {
	f.t.Helper()
	return f.shell.GroupOwner(id)
}

// badgeOf is the badge that core.grid reports on the content card id: {text, tone}, or nil for none.
func (f *tabShell) badgeOf(id string) any {
	f.t.Helper()
	cards, _ := f.read("core.grid")["cards"].([]any)
	for _, entry := range cards {
		card, _ := entry.(map[string]any)
		if card["id"] == id {
			badge, held := card["badge"]
			if !held {
				f.t.Fatalf("core.grid reports no member badge on card %s", id)
			}
			return badge
		}
	}
	f.t.Fatalf("core.grid reports no card %s", id)
	return nil
}

// contract: layout.card-badge.owner
func TestTheOwnerPutsABadgeOnAMemberCardAndOnlyTheOwnerMay(t *testing.T) {
	f, applied := ownedRoom(t)
	room, _ := applied["group"].(string)
	cards, _ := applied["cards"].([]any)
	member, _ := cards[0].(map[string]any)["card"].(string)
	if got := f.badgeOf(member); got != nil {
		t.Fatalf("a new member card has the badge %v", got)
	}
	set := func(caller, params string) error {
		_, err := f.applyAs(caller, "core.card.badge", params)
		return err
	}
	if err := set("tab-aaaaaa", `{"card":"`+member+`","text":" 2/4 "}`); err != nil {
		t.Fatal(err)
	}
	if got := f.badgeOf(member); !reflect.DeepEqual(got, map[string]any{"text": "2/4", "tone": "acc"}) {
		t.Fatalf("the badge is %v", got)
	}
	shown := map[string]any{"text": "확인 필요", "tone": "warn"}
	if err := set("tab-aaaaaa", `{"card":"`+member+`","text":"확인 필요","tone":"warn"}`); err != nil {
		t.Fatal(err)
	}
	// The refusals of owned groups, in their order (docs/spec/groups.md#owned-groups); none changes the badge.
	for _, refusal := range []struct{ caller, params, want string }{
		{"tab-aaaaaa", `{"card":"card-zzz","text":"x"}`, "no card card-zzz"},
		{"tab-aaaaaa", `{"card":"a","text":"x"}`, "card a is in no owned group"},
		{"tab-bbbbbb", `{"card":"` + member + `","text":"x"}`, "card " + member + " belongs to the group " + room + " of tab-aaaaaa; only its owner changes it"},
		{"tab-aaaaaa", `{"card":"` + member + `","text":"   "}`, "badge text must be 1 to 12 characters"},
		{"tab-aaaaaa", `{"card":"` + member + `","text":"1234567890123"}`, "badge text must be 1 to 12 characters"},
		{"tab-aaaaaa", `{"card":"` + member + `","text":3}`, "badge text must be 1 to 12 characters"},
		{"tab-aaaaaa", `{"card":"` + member + `","text":"x","tone":"blue"}`, "badge tone must be ok, warn, err, acc or neutral"},
	} {
		if err := set(refusal.caller, refusal.params); err == nil || err.Error() != refusal.want {
			t.Fatalf("%s from %s failed with %v, want %s", refusal.params, refusal.caller, err, refusal.want)
		}
		if got := f.badgeOf(member); !reflect.DeepEqual(got, shown) {
			t.Fatalf("the refused %s left the badge %v", refusal.want, got)
		}
	}
	// The head draws the badge.
	if !f.draws("확인 필요") {
		t.Fatalf("the window does not draw the badge; it shows %q", f.tester.Texts())
	}
	// null removes it, and the release of the group drops a badge that stands.
	if err := set("tab-aaaaaa", `{"card":"`+member+`","text":null}`); err != nil {
		t.Fatal(err)
	}
	if got := f.badgeOf(member); got != nil {
		t.Fatalf("null left the badge %v", got)
	}
	if err := set("tab-aaaaaa", `{"card":"`+member+`","text":"1/3"}`); err != nil {
		t.Fatal(err)
	}
	f.run(t, "core.tab.close", `{"tab":"tab-aaaaaa"}`)
	if got := f.badgeOf(member); got != nil {
		t.Fatalf("the released group left the badge %v", got)
	}
}

// parentOfTab is the group card that holds the content card of the tab id, as core.grid reports it, or nil in the root level.
func (f *tabShell) parentOfTab(id string) any {
	f.t.Helper()
	cards, _ := f.read("core.grid")["cards"].([]any)
	for _, entry := range cards {
		card, _ := entry.(map[string]any)
		tabs, _ := card["tabs"].([]any)
		for _, held := range tabs {
			if held.(map[string]any)["tab"] == id {
				return card["parent"]
			}
		}
	}
	f.t.Fatalf("core.grid reports no card of the tab %s", id)
	return nil
}

// contract: layout.apply.owned-one-card
func TestAnOwnedGroupHoldsOneCardAndAGroupOfThePersonKeepsTwoOrMore(t *testing.T) {
	f, made := ownedRoom(t)
	room, _ := made["group"].(string)
	one := `{"group":"` + room + `","tree":{"tabs":[{"tab":"tab-bbbbbb"}]}}`
	if plan, err := f.applyAs("tab-aaaaaa", "core.layout.plan", one); err != nil || plan["feasible"] != true {
		t.Fatalf("the plan of one card answered %v, %v", plan, err)
	}
	applied, err := f.applyAs("tab-aaaaaa", "core.layout.apply", one)
	if err != nil {
		t.Fatal(err)
	}
	if got := applied["tree"]; oneCardFirst(got) != "tab-bbbbbb" {
		t.Fatalf("the apply of one card answered the tree %v", got)
	}
	if got := f.boxData(room)["owner"]; got != "tab-aaaaaa" {
		t.Fatalf("the group of one card holds the owner %v", got)
	}
	if got := f.parentOfTab("tab-bbbbbb"); got != room {
		t.Fatalf("the card of tab-bbbbbb stands in %v", got)
	}
	members := 0
	cards, _ := f.read("core.grid")["cards"].([]any)
	for _, entry := range cards {
		if entry.(map[string]any)["parent"] == room {
			members++
		}
	}
	if members != 1 {
		t.Fatalf("the group holds %d cards", members)
	}
	after := f.storedLayout()
	if _, err := f.applyAs("tab-aaaaaa", "core.layout.apply", one); err != nil || !reflect.DeepEqual(f.storedLayout(), after) {
		t.Fatalf("a repeat answered %v or changed the layout", err)
	}
	// The release of the owner replaces the group of one member with its member.
	f.run(t, "core.tab.close", `{"tab":"tab-aaaaaa"}`)
	if got := f.boxData(room); got != nil {
		t.Fatalf("the released group of one card stays with %v", got)
	}
	if got := f.parentOfTab("tab-bbbbbb"); got != nil {
		t.Fatalf("the member of the released group stands in %v", got)
	}
	// A group of the person refuses a tree of one card.
	g := layoutShell(t, treeSpace("spc-aaaaaa", cutNode("x", kidNode(0.3, cardNode("a", tab("tab-aaaaaa", "plain"))),
		kidNode(0.7, cardNode("b", tab("tab-bbbbbb", "plain"))))))
	before := g.storedLayout()
	_, err = g.applyAs("tab-aaaaaa", "core.layout.apply", `{"group":{"name":"Room","card":"b"},"tree":{"tabs":[{"tab":"tab-bbbbbb"}]}}`)
	if err == nil || err.Error() != "a group of the tree holds at least two cards" || !reflect.DeepEqual(g.storedLayout(), before) {
		t.Fatalf("a group of the person took one card: %v", err)
	}
}

// oneCardFirst is the first tab of the tree of a plan answer when that tree is one card, or "" for a split or no tree.
func oneCardFirst(tree any) string {
	node, _ := tree.(map[string]any)
	if _, split := node["direction"]; split {
		return ""
	}
	tabs, _ := node["tabs"].([]any)
	if len(tabs) == 0 {
		return ""
	}
	first, _ := tabs[0].(map[string]any)
	id, _ := first["tab"].(string)
	return id
}

// contract: layout.apply.owned-one-card.new-owner
func TestOwnerTrueOnAGroupOfThePersonTakesATreeOfOneCardAndRecordsTheOwner(t *testing.T) {
	f := layoutShell(t, treeSpace("spc-aaaaaa", cutNode("x", kidNode(0.3, cardNode("a", tab("tab-aaaaaa", "plain"))),
		kidNode(0.7, cardNode("b", tab("tab-bbbbbb", "plain"))))))
	tree := `{"direction":"column","children":[{"tabs":[{"tab":"tab-bbbbbb"}]},{"tabs":[{"plugin":"notes"}]}]}`
	made, err := f.applyAs("tab-aaaaaa", "core.layout.apply", `{"group":{"name":"Room","card":"b"},"tree":`+tree+`}`)
	if err != nil {
		t.Fatal(err)
	}
	room, _ := made["group"].(string)
	if got := f.boxData(room)["owner"]; got != nil {
		t.Fatalf("a group made without owner records %v", got)
	}
	one := `{"group":"` + room + `","tree":{"tabs":[{"tab":"tab-bbbbbb"}]}`
	// Without owner the group stays a group of the person, which keeps two or more.
	before := f.storedLayout()
	if _, err := f.applyAs("tab-aaaaaa", "core.layout.apply", one+`}`); err == nil || err.Error() != "a group of the tree holds at least two cards" ||
		!reflect.DeepEqual(f.storedLayout(), before) {
		t.Fatalf("a group of the person took one card: %v", err)
	}
	// The plan with owner is feasible and records nothing.
	if plan, err := f.applyAs("tab-aaaaaa", "core.layout.plan", one+`,"owner":true}`); err != nil || plan["feasible"] != true ||
		!reflect.DeepEqual(f.storedLayout(), before) {
		t.Fatalf("the plan with owner answered %v, %v or changed the layout", plan, err)
	}
	// The apply records the owner before the group of one member is judged, so the group card stays around its one card.
	applied, err := f.applyAs("tab-aaaaaa", "core.layout.apply", one+`,"owner":true}`)
	if err != nil {
		t.Fatal(err)
	}
	if applied["group"] != room || oneCardFirst(applied["tree"]) != "tab-bbbbbb" {
		t.Fatalf("the apply answered %v", applied)
	}
	if cards, _ := applied["cards"].([]any); len(cards) != 1 {
		t.Fatalf("the apply answered the cards %v", applied["cards"])
	}
	if got := f.boxData(room)["owner"]; got != "tab-aaaaaa" {
		t.Fatalf("the group of one card holds the owner %v", got)
	}
	if got := f.parentOfTab("tab-bbbbbb"); got != room {
		t.Fatalf("the card of tab-bbbbbb stands in %v", got)
	}
}

// contract: layout.apply.owned-one-card.new-group
func TestOwnerTrueMakesANewGroupCardOfOneCardInThePlaceOfTheCard(t *testing.T) {
	f := layoutShell(t, treeSpace("spc-aaaaaa", cutNode("x", kidNode(0.3, cardNode("a", tab("tab-aaaaaa", "plain"))),
		kidNode(0.7, cardNode("b", tab("tab-bbbbbb", "plain"))))))
	one := `{"group":{"name":"Room","card":"b"},"tree":{"tabs":[{"tab":"tab-bbbbbb"}]}`
	before := f.storedLayout()
	if _, err := f.applyAs("tab-aaaaaa", "core.layout.apply", one+`}`); err == nil || err.Error() != "a group of the tree holds at least two cards" ||
		!reflect.DeepEqual(f.storedLayout(), before) {
		t.Fatalf("a new group of the person took one card: %v", err)
	}
	if plan, err := f.applyAs("tab-aaaaaa", "core.layout.plan", one+`,"owner":true}`); err != nil || plan["feasible"] != true ||
		!reflect.DeepEqual(f.storedLayout(), before) {
		t.Fatalf("the plan with owner answered %v, %v or changed the layout", plan, err)
	}
	applied, err := f.applyAs("tab-aaaaaa", "core.layout.apply", one+`,"owner":true}`)
	if err != nil {
		t.Fatal(err)
	}
	room, _ := applied["group"].(string)
	if room == "" || oneCardFirst(applied["tree"]) != "tab-bbbbbb" {
		t.Fatalf("the apply answered %v", applied)
	}
	if got := f.boxData(room); got["name"] != "Room" || got["owner"] != "tab-aaaaaa" {
		t.Fatalf("the new group card holds %v", got)
	}
	if got := f.parentOfTab("tab-bbbbbb"); got != room {
		t.Fatalf("the card of tab-bbbbbb stands in %v", got)
	}
	members := 0
	cards, _ := f.read("core.grid")["cards"].([]any)
	for _, entry := range cards {
		if entry.(map[string]any)["parent"] == room {
			members++
		}
	}
	if members != 1 {
		t.Fatalf("the group holds %d cards", members)
	}
	// A repeat with the group card changes nothing.
	after := f.storedLayout()
	tree, err := json.Marshal(applied["tree"])
	if err != nil {
		t.Fatal(err)
	}
	if _, err := f.applyAs("tab-aaaaaa", "core.layout.apply", `{"group":"`+room+`","tree":`+string(tree)+`,"owner":true}`); err != nil ||
		!reflect.DeepEqual(f.storedLayout(), after) {
		t.Fatalf("a repeat answered %v or changed the layout", err)
	}
}

// appliedNode is the stored node n as docs/spec/cases/group-apply.json states it: each card and box by its id, each share rounded to
// four decimals.
func appliedNode(n any) any {
	node, _ := n.(map[string]any)
	if kids, ok := node["kids"].([]any); ok {
		out := []any{}
		for _, entry := range kids {
			kid, _ := entry.(map[string]any)
			share, _ := kid["share"].(float64)
			out = append(out, map[string]any{"share": math.Round(share*1e4) / 1e4, "node": appliedNode(kid["node"])})
		}
		return map[string]any{"cut": node["cut"], "kids": out}
	}
	if id, ok := node["box"]; ok {
		return map[string]any{"box": id, "inner": appliedNode(node["inner"])}
	}
	return node["card"]
}

// appliedEntry is the tree node n of a case of docs/spec/cases/group-apply.json with its tabs named for this fixture.
func appliedEntry(n any) any {
	node, _ := n.(map[string]any)
	out := map[string]any{}
	for key, value := range node {
		out[key] = value
	}
	if children, ok := node["children"].([]any); ok {
		mapped := []any{}
		for _, child := range children {
			mapped = append(mapped, appliedEntry(child))
		}
		out["children"] = mapped
	}
	if inner, ok := node["tree"]; ok {
		out["tree"] = appliedEntry(inner)
	}
	if tabs, ok := node["tabs"].([]any); ok {
		names := map[string]string{"t1": "tab-aaaaaa", "t2": "tab-bbbbbb", "t3": "tab-cccccc"}
		mapped := []any{}
		for _, entry := range tabs {
			held, _ := entry.(map[string]any)
			if held["new"] == true {
				mapped = append(mapped, map[string]any{"plugin": "notes"})
				continue
			}
			name, _ := held["tab"].(string)
			mapped = append(mapped, map[string]any{"tab": names[name]})
		}
		out["tabs"] = mapped
	}
	return out
}

// contract: layout.apply.group-by-the-library, group-apply.every-case
func TestAnApplyWithGroupStoresTheTreeOfTheSharedCases(t *testing.T) {
	text, err := os.ReadFile("../../../docs/spec/cases/group-apply.json")
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Cases []struct {
			Name           string   `json:"name"`
			WindowSidebars []string `json:"windowSidebars"`
			Steps          []struct {
				Apply  map[string]any `json:"apply"`
				Stored any            `json:"stored"`
			} `json:"steps"`
		} `json:"cases"`
	}
	if err := json.Unmarshal(text, &file); err != nil {
		t.Fatal(err)
	}
	for _, kase := range file.Cases {
		// A case without windowSidebars shows no window sidebar; the environment of layoutShell shows the left and the right one,
		// as a person who turned them on.
		space := treeSpace("spc-aaaaaa", cutNode("x", kidNode(0.3, cardNode("a", tab("tab-aaaaaa", "plain"))),
			kidNode(0.7, cardNode("b", tab("tab-bbbbbb", "plain"), tab("tab-cccccc", "plain")))))
		var f *tabShell
		switch {
		case len(kase.WindowSidebars) == 0:
			f = noSidebarShell(t, space)
		case reflect.DeepEqual(kase.WindowSidebars, []string{"left", "right"}):
			f = layoutShell(t, space)
		default:
			t.Fatalf("%s: the fixture shows no window sidebars %v", kase.Name, kase.WindowSidebars)
		}
		var group any
		for index, step := range kase.Steps {
			request := map[string]any{"group": step.Apply["group"], "tree": appliedEntry(step.Apply["tree"])}
			if request["group"] == "$group" {
				request["group"] = group
			}
			encoded, err := json.Marshal(request)
			if err != nil {
				t.Fatal(err)
			}
			answer, _ := jsonOf(t, f.run(t, "core.layout.apply", string(encoded))).(map[string]any)
			group = answer["group"]
			state, _ := f.storedLayout()["state"].(map[string]any)
			if got := appliedNode(state["root"]); !reflect.DeepEqual(got, jsonOf(t, step.Stored)) {
				t.Fatalf("%s: step %d stored %v, want %v", kase.Name, index+1, got, step.Stored)
			}
		}
	}
}

// contract: layout.group-owner.release-one-card
func TestAStoredOwnedGroupOfOneCardOpensAsItsMemberWhenItsOwnerIsAbsent(t *testing.T) {
	space := func(owner string) map[string]any {
		box := boxNode("grp-aaaaaa", "Room", "d", cardNode("d", tab("tab-dddddd", "plain")))
		box["data"].(map[string]any)["owner"] = owner
		return treeSpace("spc-aaaaaa", cutNode("x", kidNode(0.5, cardNode("c", tab("tab-cccccc", "plain"))), kidNode(0.5, box)))
	}
	kept := layoutShell(t, space("tab-cccccc"))
	if got := kept.boxData("grp-aaaaaa"); !reflect.DeepEqual(got, map[string]any{"name": "Room", "leader": "d", "owner": "tab-cccccc"}) {
		t.Fatalf("a stored owned group of one card opens with %v", got)
	}
	f := layoutShell(t, space("tab-gone00"))
	if got := f.boxData("grp-aaaaaa"); got != nil {
		t.Fatalf("a stored group of one card whose owner is absent opens with %v", got)
	}
	if got := f.parentOfTab("tab-dddddd"); got != nil {
		t.Fatalf("its member stands in %v", got)
	}
}

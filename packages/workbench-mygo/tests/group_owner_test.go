// The owner of a group (docs/spec/groups.md#owned-groups): core.layout.apply with owner true records the calling tab in the box of the
// group card, and the group is released when its owner goes. The page runs the same statements in test/layout-operations.test.mjs.
package workbench_test

import (
	"encoding/json"
	"reflect"
	"testing"
)

// applyAs runs the command name with params as a view call of the tab surface, whose caller is that surface
// (docs/spec/exposure.md#the-caller-of-a-command), and returns its answer as JSON or its error.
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
	return jsonOf(f.t, value).(map[string]any), nil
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
		{"core.layout.plan", request + `,"owner":"yes"}`, "tab-aaaaaa", "owner must be true"},
		{"core.layout.apply", request + `,"owner":false}`, "tab-aaaaaa", "owner must be true"},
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

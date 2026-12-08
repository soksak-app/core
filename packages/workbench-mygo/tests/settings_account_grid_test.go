package workbench_test

import (
	"math"
	"testing"

	"github.com/egoist/mygo/ui"
)

// nearLength tells whether two lengths of the layout are the same within half a point.
func nearLength(a, b float32) bool {
	return math.Abs(float64(a-b)) <= 0.5
}

// The group Accounts of a plugin page is one wide row, as the design's .acct (wide:['accounts']): the account list across the whole row,
// each account one line of the grid .acct-row (110px 70px minmax(0,1fr) auto, gap 10, padding 6 6 6 10) with the identifier, the CLI,
// the login state and the remove button, and under the list the line .acct-add: the identifier field takes the room that the select of
// 110 px and the button Add leave, 6 apart (docs/spec/settings.md#plugin-page).
func TestTheAccountGroupDrawsTheDesignGridAcrossTheRow(t *testing.T) {
	const until = `{"login":true,"source":null,"until":"2026-12-01T09:00:00+09:00","usage":[]}`
	host := &accountsHost{runs: []accountAnswer{{stdout: until}}}
	f := accountsShell(t, host, []map[string]any{{"id": "work", "kind": "claude"}})
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.nav", map[string]any{"page": "installed"})
	f.run("core.settings-tab.plugin", map[string]any{"plugin": "agents"})
	f.settle()
	nodes := f.tester.ElementTree()
	find := func(name, item string) ui.Rect {
		t.Helper()
		node, ok := exposedNode(nodes, name, item)
		if !ok || node.Bounds.W == 0 {
			t.Fatalf("the plugin page draws no %s %s", name, item)
		}
		return node.Bounds
	}
	row := find("core.settings-tab.account", "")
	remove := find("core.settings-tab.account-remove", "")
	state := find("core.settings-tab.account-state", "")
	field := find("core.settings-tab.account-id", "")
	kind := find("core.settings-tab.account-kind", "")
	add := find("core.settings-tab.account-add", "")
	text := func(label string) ui.Rect {
		t.Helper()
		node, ok := textNodeOf(nodes, label)
		if !ok {
			t.Fatalf("the plugin page draws no text %q", label)
		}
		return node.Bounds
	}
	id, cli := text("work"), text("claude")

	// The wide row: the list and the new-account line span the same width across the row; the account row stands inside the 1-point
	// border of the list (.acct-list).
	if !nearLength(row.X, field.X+1) || !nearLength(row.X+row.W, add.X+add.W-1) {
		t.Errorf("the account row spans %v..%v and the new-account line %v..%v, want the row inside the border of the same span", row.X, row.X+row.W, field.X, add.X+add.W)
	}
	if row.W < 600 {
		t.Errorf("the account row is %v wide, want the width of the wide row", row.W)
	}
	// One line: the parts of the row stand in the middle of the same line.
	middle := row.Y + row.H/2
	for name, part := range map[string]ui.Rect{"identifier": id, "CLI": cli, "state": state, "remove": remove} {
		if !nearLength(part.Y+part.H/2, middle) {
			t.Errorf("the %s stands at the middle %v, want the middle of its row %v", name, part.Y+part.H/2, middle)
		}
	}
	// The four columns of the grid: 110 and 70 wide, 10 apart, after the padding 10, and the remove button 6 before the end.
	if want := row.X + 10; !nearLength(id.X, want) {
		t.Errorf("the identifier starts at %v, want %v", id.X, want)
	}
	if want := row.X + 10 + 110 + 10; !nearLength(cli.X, want) {
		t.Errorf("the CLI starts at %v, want %v", cli.X, want)
	}
	if want := row.X + 10 + 110 + 10 + 70 + 10; !nearLength(state.X, want) {
		t.Errorf("the login state starts at %v, want %v", state.X, want)
	}
	if want := row.X + row.W - 6; !nearLength(remove.X+remove.W, want) {
		t.Errorf("the remove button ends at %v, want %v", remove.X+remove.W, want)
	}
	// The new-account line: the select is 110 wide, the field takes the rest, the three 6 apart in one line.
	if !nearLength(kind.W, 110) {
		t.Errorf("the kind select is %v wide, want 110", kind.W)
	}
	if !nearLength(kind.X, field.X+field.W+6) || !nearLength(add.X, kind.X+kind.W+6) {
		t.Errorf("the field ends at %v, the select spans %v..%v and the button starts at %v, want them 6 apart", field.X+field.W, kind.X, kind.X+kind.W, add.X)
	}
	if !nearLength(field.Y, kind.Y) || !nearLength(field.Y+field.H/2, add.Y+add.H/2) {
		t.Errorf("the field at y %v, the select at %v and the button at %v do not stand in one line", field.Y, kind.Y, add.Y)
	}
	f.audit()
}

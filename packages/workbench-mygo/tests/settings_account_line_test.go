package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"
)

// The new-account line keeps its measures while the list above it comes and goes: after an account is added and removed again the
// identifier field takes the room that the kind select of 110 and the button Add leave, 6 apart, and the empty field shows its
// placeholder, as on the first draw (docs/spec/settings.md#plugin-page).
func TestTheNewAccountLineKeepsItsMeasuresAfterAnAccountIsAddedAndRemoved(t *testing.T) {
	host := &accountsHost{runs: []accountAnswer{{stdout: loggedOut}, {stdout: loggedOut}, {stdout: loggedOut}, {}, {stdout: loggedOut}, {stdout: loggedOut}}}
	f := accountsShell(t, host, []map[string]any{})
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.nav", map[string]any{"page": "installed"})
	f.run("core.settings-tab.plugin", map[string]any{"plugin": "agents"})
	f.settle()
	type line struct{ field, kind, add ui.Rect }
	measure := func(when string) line {
		t.Helper()
		got := line{f.box("core.settings-tab.account-id", ""), f.box("core.settings-tab.account-kind", ""), f.box("core.settings-tab.account-add", "")}
		if !nearLength(got.kind.W, 110) {
			t.Errorf("%s the kind select is %v wide, want 110", when, got.kind.W)
		}
		if !nearLength(got.kind.X, got.field.X+got.field.W+6) || !nearLength(got.add.X, got.kind.X+got.kind.W+6) {
			t.Errorf("%s the field spans %v..%v, the select %v..%v and the button starts at %v, want the field up to 6 before the select",
				when, got.field.X, got.field.X+got.field.W, got.kind.X, got.kind.X+got.kind.W, got.add.X)
		}
		// The placeholder stands in the empty field after the padding set-input-pad: some pixel there differs from the fill near the end.
		fill := f.pixelOf(got.field.X+got.field.W-4, got.field.Y+got.field.H/2)
		painted := false
		for x := got.field.X + 10; x < got.field.X+80 && !painted; x += .5 {
			for y := got.field.Y + got.field.H/2 - 3; y <= got.field.Y+got.field.H/2+3; y++ {
				if f.pixelOf(x, y) != fill {
					painted = true
					break
				}
			}
		}
		if !painted {
			t.Errorf("%s the empty field shows no placeholder", when)
		}
		return got
	}
	first := measure("on the first draw")

	f.run("core.settings-tab.account-id", map[string]any{"plugin": "agents", "id": "personal"})
	f.run("core.accounts.add", map[string]any{"plugin": "agents", "id": "personal", "kind": "claude"})
	f.settle()
	if _, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.account", ""); !ok {
		t.Fatal("the added account draws no row")
	}
	f.run("core.accounts.remove", map[string]any{"plugin": "agents", "id": "personal"})
	f.settle()
	if _, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.account", ""); ok {
		t.Fatal("the removed account still draws a row")
	}
	again := measure("after an add and a remove")
	if !nearLength(again.field.X, first.field.X) || !nearLength(again.field.W, first.field.W) {
		t.Errorf("after an add and a remove the field spans %v..%v, want %v..%v of the first draw",
			again.field.X, again.field.X+again.field.W, first.field.X, first.field.X+first.field.W)
	}
	f.audit()
}

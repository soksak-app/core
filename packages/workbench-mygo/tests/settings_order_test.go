package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// sideKeysOf returns the keys of the link selects and the side switches of the controls, in order.
func sideKeysOf(f *shellFixture, name string) []string {
	var keys []string
	for _, control := range f.modal().Controls {
		if control.Name == name && control.Key != nil {
			keys = append(keys, *control.Key)
		}
	}
	return keys
}

// The list of the item sidebarOrder is one Order card: its four rows sit in the card, and the shortcut line of the design's .lay-cap
// stands u-4 under the card: each key of core.sidebar.toggle in a key box and its side name, in the fixed order left, right, top,
// bottom, set-keys-gap-x apart (docs/spec/settings.md#order-rows).
func TestTheWorkspaceOrderDrawsItsRowsInOneCardWithTheShortcutsBelow(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "workspace"})
	group, ok := labelNodeOf(f.tester.ElementTree(), "사이드바")
	if !ok {
		t.Fatalf("the workspace page has no group 사이드바, texts %q", f.tester.Texts())
	}
	card, ok := labelNodeOf(group.Children, "사이드바 카드")
	if !ok {
		t.Fatal("the group 사이드바 holds no card of its rows")
	}
	for _, side := range []string{"왼쪽", "오른쪽", "위", "아래"} {
		if !containsTextOf(card, side) {
			t.Fatalf("the card of the workspace order does not hold the side %s", side)
		}
	}
	pairs := [][2]string{{platformKey("⌘B", "Ctrl+B"), " 왼쪽"}, {platformKey("⌥⌘B", "Ctrl+Alt+B"), " 오른쪽"}, {platformKey("⇧⌘J", "Ctrl+Shift+J"), " 위"},
		{platformKey("⌘J", "Ctrl+J"), " 아래"}}
	bottom := card.Bounds.Y + card.Bounds.H
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	pad, _ := declared.Metric("u-2")
	keyPad, border := float32(pad), f.palette().BorderWidth
	var previous ui.Rect
	for index, pair := range pairs {
		key, ok := textNodeOf(group.Children, pair[0])
		if !ok || containsTextOf(card, pair[0]) {
			t.Fatalf("the key %s is not drawn under the card of the workspace order", pair[0])
		}
		label, ok := textNodeOf(group.Children, pair[1])
		if !ok {
			t.Fatalf("the label %q of the key %s is not drawn", pair[1], pair[0])
		}
		// The key is the text inside its box (controlsKeyBox of docs/spec/components/controls.json, the design .lay-cap kbd): the box pads
		// it by u-2 inside a border of bw on each side, and the label starts right after the box.
		boxEnd := key.Bounds.X + key.Bounds.W + keyPad + border
		if label.Bounds.X != boxEnd {
			t.Fatalf("the label of %s starts at %v, want right after its key box at %v", pair[0], label.Bounds.X, boxEnd)
		}
		if index == 0 {
			// The key box, the tallest item of the line, is its top: its border of bw stands above the key text.
			if got := key.Bounds.Y - border - bottom; got != 8 {
				t.Fatalf("the key box of the shortcut line is %v under the card, want u-4 (8)", got)
			}
		} else if got := key.Bounds.X - keyPad - border - (previous.X + previous.W); got != 14 {
			t.Fatalf("the key box of %s is %v after the previous pair, want set-keys-gap-x (14)", pair[0], got)
		}
		previous = ui.Rect{X: label.Bounds.X, Y: label.Bounds.Y, W: label.Bounds.W, H: label.Bounds.H}
	}
}

// The window sidebar of a plugin page is one Order card whose rows carry the set select of window- and no switch (docs/spec/settings.md#plugin-page).
func TestTheWindowOrderRowsCarryTheWindowSelectAndNoSwitch(t *testing.T) {
	f := sideGroupPage(t)
	keys := sideKeysOf(f, "core.settings-tab.link")
	want := []string{"link:window-top:acme", "link:window-right:acme", "link:window-bottom:acme", "link:window-left:acme"}
	for _, key := range want {
		if !orderHas(keys, key) {
			t.Fatalf("the window order has no select %s; the selects are %q", key, keys)
		}
	}
	if switches := sideKeysOf(f, "core.settings-tab.side"); len(switches) != 0 {
		t.Fatalf("the window order draws side switches %q, want none", switches)
	}
}

// The card sidebar of a plugin page is one Order card whose rows carry the set select of card- and no switch (docs/spec/settings.md#plugin-page).
func TestTheCardOrderRowsCarryTheCardSelectAndNoSwitch(t *testing.T) {
	f := sideGroupPage(t)
	group, ok := labelNodeOf(f.tester.ElementTree(), "카드 사이드바")
	if !ok {
		t.Fatalf("the plugin page has no group 카드 사이드바, texts %q", f.tester.Texts())
	}
	if _, ok := labelNodeOf(group.Children, "카드 사이드바 카드"); !ok {
		t.Fatal("the group 카드 사이드바 holds no card of its rows")
	}
	keys := sideKeysOf(f, "core.settings-tab.link")
	for _, key := range []string{"link:card-top:acme", "link:card-right:acme", "link:card-bottom:acme", "link:card-left:acme"} {
		if !orderHas(keys, key) {
			t.Fatalf("the card order has no select %s; the selects are %q", key, keys)
		}
	}
}

func orderHas(values []string, want string) bool {
	for _, value := range values {
		if value == want {
			return true
		}
	}
	return false
}

// The set select of an Order row is set-order-select-w wide, the width of .set-order-row .select-field in packages/workbench/settings.css
// (docs/spec/settings.md#order-rows).
func TestTheSetSelectOfAnOrderRowIsTheOrderSelectWidth(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "workspace"})
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	want, ok := declared.Metric("set-order-select-w")
	if !ok {
		t.Fatal("workbench.json declares no metric set-order-select-w")
	}
	for _, side := range []string{"left", "right", "top", "bottom"} {
		node, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.link", "link:"+side+":")
		if !ok {
			t.Fatalf("the workspace order has no set select of %s", side)
		}
		if node.Bounds.W != float32(want) {
			t.Errorf("the set select of %s is %v wide, want set-order-select-w %v", side, node.Bounds.W, want)
		}
	}
}

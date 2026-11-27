package workbench_test

import (
	"testing"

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

// The workspace list of the page 사이드바 is one Order card: its four rows sit in the card, and the shortcut line stays under it
// (docs/spec/settings.md#order-rows).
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
	const shortcuts = "⌘B 왼쪽 · ⌥⌘B 오른쪽 · ⇧⌘J 위 · ⌘J 아래"
	if containsTextOf(card, shortcuts) {
		t.Fatal("the shortcut line sits inside the card, want it under the card")
	}
	if _, ok := textNodeOf(group.Children, shortcuts); !ok {
		t.Fatal("the shortcut line is not drawn under the card of the workspace order")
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

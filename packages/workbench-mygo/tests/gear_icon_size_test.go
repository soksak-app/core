package workbench_test

import (
	"testing"
)

// The gear of the notice center is noticeSettingsButton of the spec: the settings icon of the title bar gear at its size and stroke in
// the box notice-icon-box of the other buttons of the head, as the page draws it (docs/spec/notifications.md#notice-center, F1987-7.65).
func TestTheNoticeCenterGearHasTheBoxOfTheHeadButtons(t *testing.T) {
	f := noticeShell(t, nil)
	if err := f.finish("core.notices.toggle", nil); err != nil {
		t.Fatalf("core.notices.toggle answered %v", err)
	}
	f.settle()
	tree := f.tester.ElementTree()
	close, ok := exposedNode(tree, "core.notices.toggle", "")
	if !ok {
		t.Fatal("the notice center has no close button")
	}
	center, ok := exposedNode(tree, "core.notices.settings", "")
	if !ok {
		t.Fatal("the notice center has no gear")
	}
	if center.Bounds.W != close.Bounds.W || center.Bounds.H != close.Bounds.H {
		t.Fatalf("the notice center gear is %.1f×%.1f and its close button %.1f×%.1f, want one box", center.Bounds.W, center.Bounds.H, close.Bounds.W, close.Bounds.H)
	}
}

// The settings tab chip names the tab by its title beside the settings icon, not beside a gear character of the text
// (docs/spec/settings.md#opening-and-closing).
func TestTheSettingsChipDrawsTheGearAsTheSettingsIcon(t *testing.T) {
	f := noticeShell(t, nil)
	if err := f.finish("core.settings.open", nil); err != nil {
		t.Fatalf("core.settings.open answered %v", err)
	}
	f.settle()
	if f.tester.HasText("⚙ 설정") {
		t.Fatal("the chip draws the gear as a character of its text")
	}
	if !f.tester.HasText("설정") {
		t.Fatalf("the chip does not name the tab 설정: %q", f.tester.Texts())
	}
}

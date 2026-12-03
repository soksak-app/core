package workbench_test

import "testing"

// The selected filter of the notice center is the segment choice of the design (docs/design/settings-projects-plugins.html, .c-seg-b.on: the accent soft
// fill, not the accent in full). Its fill is not the full rail, and an unselected filter draws no fill.
func TestTheSelectedNoticeFilterIsASegmentChoice(t *testing.T) {
	f := noticeShell(t, nil)
	if err := f.finish("core.settings.theme", map[string]any{"name": "midnight", "mode": "dark"}); err != nil {
		t.Fatalf("core.settings.theme answered %v", err)
	}
	if err := f.finish("core.notices.toggle", nil); err != nil {
		t.Fatalf("core.notices.toggle answered %v", err)
	}
	f.settle()
	tree := f.tester.ElementTree()
	selected, ok := exposedNode(tree, "core.notices.filter", "all")
	if !ok {
		t.Fatal("the notice center has no filter all")
	}
	rail := themeToken(t, "midnight", "dark", "rail")
	b := selected.Bounds
	if fill := f.pixelOf(b.X+3, b.Y+b.H/2); closeTo(fill, rail, 2) {
		t.Errorf("the selected filter is filled with the full accent %v, want the segment choice fill", fill)
	}
}

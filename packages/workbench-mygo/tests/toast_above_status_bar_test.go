package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"
	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// The toasts end toast-bottom (10 px) above the status bar, whose height is fixed, at every frame text factor, so no toast covers the
// status bar (docs/spec/notifications.md#toasts).
func TestToastsEndAboveTheStatusBarAtEveryTextSize(t *testing.T) {
	for _, factor := range []float64{1, 1.5} {
		f := noticeShell(t, map[string]any{"textSize": factor}, "first failed")
		tree := f.tester.ElementTree()
		bar, ok := groupLabeled(tree, "core.statusbar")
		if !ok {
			t.Fatal("the status bar is not drawn")
		}
		toast, ok := firstExposed(tree, "core.notices.close")
		if !ok {
			t.Fatal("the error toast is not drawn")
		}
		if bottom := toast.Bounds.Y + toast.Bounds.H; bottom > bar.Bounds.Y-10 || toast.Bounds.Y < bar.Bounds.Y/2 {
			t.Fatalf("at factor %v the toast close control spans y %v to %v, want the lower half of the window ending 10 px above the status bar at y %v",
				factor, toast.Bounds.Y, bottom, bar.Bounds.Y)
		}
	}
}

// firstExposed returns the first drawn node of the element name, whatever its item.
func firstExposed(nodes []ui.ElementNode, name string) (ui.ElementNode, bool) {
	for _, node := range nodes {
		if key, ok := node.Key.(workbench.Exposed); ok && key.Name == name {
			return node, true
		}
		if found, ok := firstExposed(node.Children, name); ok {
			return found, true
		}
	}
	return ui.ElementNode{}, false
}

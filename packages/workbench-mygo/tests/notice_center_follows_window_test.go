package workbench_test

import (
	"testing"
)

// The open notice center follows the window and the frame text factor (F1987-42.11, docs/spec/notifications.md#notice-center): after a
// resize of the window and a change of the text size while the center is open, the popover and the drawer still start below the drawn
// title bar row, the drawer ends at the bottom of the window and the popover inside it.
func TestTheOpenNoticeCenterFollowsTheWindowAndTheTextSize(t *testing.T) {
	for _, style := range []string{"popover", "drawer"} {
		t.Run(style, func(t *testing.T) {
			f := noticeShell(t, map[string]any{"noticeCenterStyle": style})
			if err := f.finish("core.notices.toggle", nil); err != nil {
				t.Fatalf("core.notices.toggle answered %v", err)
			}
			f.settle()
			const height = 520
			f.tester.SetSize(900, height)
			f.settle()
			if err := f.finish("core.settings.set", map[string]any{"patch": map[string]any{"textSize": 2}, "scope": "common"}); err != nil {
				t.Fatalf("core.settings.set answered %v", err)
			}
			f.settle()
			tree := f.tester.ElementTree()
			bell, ok := exposedNode(tree, "core.chrome.notices", "")
			if !ok {
				t.Fatal("the title bar has no bell")
			}
			panel, ok := exposedNode(tree, "core.notices.panel", "")
			if !ok {
				t.Fatal("the open center draws no panel")
			}
			b := panel.Bounds
			if b.Y < bell.Bounds.Y+bell.Bounds.H {
				t.Errorf("the %s starts at %v, above the bottom %v of the bell of the grown title bar row", style, b.Y, bell.Bounds.Y+bell.Bounds.H)
			}
			if style == "drawer" && (b.Y+b.H < height-0.5 || b.Y+b.H > height+0.5) {
				t.Errorf("the drawer ends at %v, the window at %v", b.Y+b.H, height)
			}
			if b.Y+b.H > height+0.5 {
				t.Errorf("the %s ends at %v, below the window at %v", style, b.Y+b.H, height)
			}
		})
	}
}

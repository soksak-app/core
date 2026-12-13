package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"
)

// The ring of a progress entry turns at each display frame for as long as its work runs, so the window with the open center asks for
// frames; with reduced motion the ring stands still and the window comes to rest while the work runs
// (docs/spec/notifications.md#notices, docs/spec/exposure.md#host-entries).
func TestAnOpenCenterWithAProgressEntryRestsWhenTheMotionIsReduced(t *testing.T) {
	f, stored := centerShell(t, nil)
	readyViews(t, f, stored)
	if err := f.finish("core.notices.add", map[string]any{"plugin": "fieldprobe", "kind": "progress", "title": "Running"}); err != nil {
		t.Fatal(err)
	}
	if err := f.finish("core.notices.toggle", map[string]any{}); err != nil {
		t.Fatal(err)
	}
	rests := func() bool {
		f.settle()
		f.tester.Frame()
		f.settle()
		return !f.tester.FramePending()
	}
	if rests() {
		t.Fatal("the ring of the running progress entry asks for no display frame")
	}
	f.tester.SetPreferences(ui.Preferences{ReduceMotion: true})
	if !rests() {
		t.Fatal("the window asks for a display frame while the ring stands still")
	}
}

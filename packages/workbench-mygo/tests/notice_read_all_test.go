package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"
)

// The read-all control of the notice center takes no press while no notice is unread, and takes one while a notice is unread,
// as the Button component's disabled state (docs/spec/notifications.md#notice-center).
func TestReadAllIsDisabledWhileNoNoticeIsUnread(t *testing.T) {
	f, _ := centerShell(t, nil)
	if !noticesOf(t, f).Open {
		if err := f.finish("core.notices.toggle", map[string]any{}); err != nil {
			t.Fatal(err)
		}
	}
	if err := f.finish("core.notices.add", map[string]any{"plugin": "fieldprobe", "kind": "info", "title": "First"}); err != nil {
		t.Fatal(err)
	}
	readAll := func() ui.ElementNode {
		t.Helper()
		f.settle()
		node, ok := exposedNode(f.tester.ElementTree(), "core.notices.read-all", "")
		if !ok {
			t.Fatal("the read-all control is not drawn in the open notice center")
		}
		return node
	}
	if readAll().Disabled {
		t.Fatal("read-all is disabled while a notice is unread")
	}
	if err := f.finish("core.notices.read-all", map[string]any{}); err != nil {
		t.Fatal(err)
	}
	if !readAll().Disabled {
		t.Fatal("read-all takes a press while no notice is unread")
	}
}

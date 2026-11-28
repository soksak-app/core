package workbench_test

import (
	"reflect"
	"testing"
)

// A notice of a plugin whose action names a command that the plugin declares draws the action on its toast and in the notice center, and a
// press runs the command on the surface of the plugin that registered it (docs/spec/notifications.md#plugin-notices).
func TestANoticeActionOfAPluginCommandIsDrawnAndRunsOnItsSurface(t *testing.T) {
	r := newViewRelay(t)
	surface := r.surface()
	r.call(surface, "runtime.command.register", map[string]any{"name": "textprobe.drop"})
	r.f.run("core.notices.add", map[string]any{"plugin": "textprobe", "kind": "warning", "title": "the drop waits",
		"action": map[string]any{"label": "버리기", "command": "textprobe.drop", "params": map[string]any{"what": "all"}}})
	r.f.settle()
	id := r.f.noticeFor("the drop waits")
	if _, ok := exposedNode(r.f.tester.ElementTree(), "core.notices.action", id); !ok {
		t.Fatalf("the toast of the notice draws no action 버리기: %q", r.f.tester.Texts())
	}
	r.f.click("core.notices.action", id)
	request := r.request(0)
	if request["command"] != "textprobe.drop" || request["surface"] != surface || !reflect.DeepEqual(request["params"], map[string]any{"what": "all"}) {
		t.Fatalf("the action sent %v", request)
	}
}

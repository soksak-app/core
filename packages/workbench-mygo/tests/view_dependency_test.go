// A view follows the declared statuses of a plugin that its plugin lists in dependencies, on a shell of the native workbench
// (docs/spec/native-surfaces.md#view-surfaces, docs/spec/plugins.md#pluginjson).
package workbench_test

import (
	"strings"
	"testing"
)

// A view follows the declared statuses of a plugin that its plugin lists in dependencies, and no other status of that plugin.
func TestAViewFollowsAStatusOfADependency(t *testing.T) {
	document := strings.Replace(installedDocument, `"dependencies": {"@scope/sidecar-probe": "^1.0.0"}`, `"dependencies": {"@scope/sidecar-probe": "^1.0.0", "@scope/plugin-boxprobe": "^1.0.0"}`, 1)
	document = strings.Replace(document, `"surface": {"composition": {"kind": "view", "page": "ui/index.html"}}, "sections"`, `"exposes": {"status": [{"name": "boxprobe.page", "description": "the page", "schema": {"type": "string"}}]}, "surface": {"composition": {"kind": "view", "page": "ui/index.html"}}, "sections"`, 1)
	r := newViewRelayWith(t, &surfaceHost{}, document)
	surface := r.surface()
	reply := viewCall(t, r.f, r.stored, surface, "runtime.status.watch", map[string]any{"name": "boxprobe.page"})
	if reply["error"] != nil {
		t.Fatalf("the reply is %v", reply)
	}
	reply = viewCall(t, r.f, r.stored, surface, "runtime.status.watch", map[string]any{"name": "boxprobe.other"})
	if failure, _ := reply["error"].(map[string]any); failure == nil || failure["message"] != "view call runtime.status.watch boxprobe.other is not a declared status" {
		t.Fatalf("the reply is %v", reply)
	}
}

// A view runs a command that a plugin in its dependencies declares, under the owner check of that plugin: while no surface of the
// dependency has registered it, the call is refused with the refusal of exposure. A name of the dependency that it does not declare as
// a command is refused, and a name of a plugin that is no dependency keeps the refusal of another owner.
func TestAViewRunsACommandOfADependencyUnderItsOwner(t *testing.T) {
	document := strings.Replace(installedDocument, `"dependencies": {"@scope/sidecar-probe": "^1.0.0"}`, `"dependencies": {"@scope/sidecar-probe": "^1.0.0", "@scope/plugin-boxprobe": "^1.0.0"}`, 1)
	document = strings.Replace(document, `"surface": {"composition": {"kind": "view", "page": "ui/index.html"}}, "sections"`, `"exposes": {"commands": [{"name": "boxprobe.open", "description": "opens", "params": {"type": "object", "properties": {}}, "result": {"type": "null"}}]}, "surface": {"composition": {"kind": "view", "page": "ui/index.html"}}, "sections"`, 1)
	r := newViewRelayWith(t, &surfaceHost{}, document)
	surface := r.surface()
	for _, step := range []struct{ name, message string }{
		{"boxprobe.open", "owner boxprobe has not registered command boxprobe.open"},
		{"boxprobe.other", "view call boxprobe.other is not a declared command"},
		{"sidecarprobe.open", "command sidecarprobe.open belongs to sidecarprobe, not textprobe"},
	} {
		reply := viewCall(t, r.f, r.stored, surface, step.name, map[string]any{})
		if failure, _ := reply["error"].(map[string]any); failure == nil || failure["message"] != step.message {
			t.Errorf("%s: the reply is %v; want the error %q", step.name, reply, step.message)
		}
	}
}

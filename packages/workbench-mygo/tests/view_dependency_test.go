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

// chosenTerminalDocument is installedDocument in which textprobe has the setting terminalPlugin of the category terminal and boxprobe,
// the one terminal plugin of the window, declares the members given, so the setting names boxprobe while no value is stored.
func chosenTerminalDocument(exposes string) string {
	document := strings.Replace(installedDocument, `{"component":"Text","label":"셸","key":"shell","kind":"text","default":"login","maxLength":64}`,
		`{"component":"Text","label":"셸","key":"shell","kind":"text","default":"login","maxLength":64},{"component":"Select","label":"터미널","key":"terminalPlugin","category":"terminal"}`, 1)
	return strings.Replace(document, `"surface": {"composition": {"kind": "view", "page": "ui/index.html"}}, "sections"`, `"categories": ["terminal"], `+exposes+`, "surface": {"composition": {"kind": "view", "page": "ui/index.html"}}, "sections"`, 1)
}

// A view follows the declared statuses and runs the declared commands of the plugin that a category setting of its plugin names, as
// those of a dependency: a command that no surface of that plugin has registered is refused with the refusal of exposure, and a name
// that the plugin does not declare is refused (docs/spec/native-surfaces.md#view-surfaces, docs/spec/plugins.md#plugin-categories).
func TestAViewUsesThePluginThatACategorySettingOfItsPluginNames(t *testing.T) {
	r := newViewRelayWith(t, &surfaceHost{}, chosenTerminalDocument(`"exposes": {"status": [{"name": "boxprobe.page", "description": "the page", "schema": {"type": "string"}}], `+
		`"commands": [{"name": "boxprobe.open", "description": "opens", "params": {"type": "object", "properties": {}}, "result": {"type": "null"}}]}`))
	surface := r.surface()
	if reply := viewCall(t, r.f, r.stored, surface, "runtime.status.watch", map[string]any{"name": "boxprobe.page"}); reply["error"] != nil {
		t.Fatalf("the watch of boxprobe.page is %v", reply)
	}
	for _, step := range []struct{ command, name, message string }{
		{"runtime.status.watch", "boxprobe.other", "view call runtime.status.watch boxprobe.other is not a declared status"},
		{"boxprobe.open", "", "owner boxprobe has not registered command boxprobe.open"},
		{"boxprobe.other", "", "view call boxprobe.other is not a declared command"},
		{"sidecarprobe.open", "", "command sidecarprobe.open belongs to sidecarprobe, not textprobe"},
	} {
		params := map[string]any{}
		if step.name != "" {
			params["name"] = step.name
		}
		reply := viewCall(t, r.f, r.stored, surface, step.command, params)
		if failure, _ := reply["error"].(map[string]any); failure == nil || failure["message"] != step.message {
			t.Errorf("%s %s: the reply is %v; want the error %q", step.command, step.name, reply, step.message)
		}
	}
}

// A view runs a declared command of the plugin that a category setting of its plugin names on a named surface of that plugin, and
// follows a declared status of it there; a surface of another plugin is refused (docs/spec/native-surfaces.md#view-surfaces).
func TestAViewNamesASurfaceOfThePluginThatACategorySettingNames(t *testing.T) {
	r := newViewRelayWith(t, &surfaceHost{}, chosenTerminalDocument(`"exposes": {"status": [{"name": "boxprobe.page", "description": "the page", "schema": {"type": "string"}}], `+
		`"commands": [{"name": "boxprobe.open", "description": "opens", "params": {"type": "object", "properties": {}}, "result": {"type": "null"}}]}`))
	surface := r.surface()
	box := ""
	for id, entry := range r.stored.lastSurfaces(t) {
		if entry["plugin"] == "boxprobe" {
			box = id
		}
	}
	if box == "" {
		t.Fatalf("no surface of boxprobe in %v", r.stored.lastSurfaces(t))
	}
	for _, step := range []struct {
		command string
		params  map[string]any
		message string
	}{
		{"runtime.command.run", map[string]any{"name": "boxprobe.open", "params": map[string]any{}, "surface": box}, "surface " + box + " has not registered command boxprobe.open"},
		{"runtime.command.run", map[string]any{"name": "boxprobe.open", "surface": surface}, "view call runtime.command.run surface " + surface + " is not a surface of boxprobe"},
		{"runtime.command.run", map[string]any{"name": "boxprobe.other", "surface": box}, "view call runtime.command.run boxprobe.other is not a declared command"},
		{"runtime.status.watch", map[string]any{"name": "boxprobe.page", "surface": surface}, "view call runtime.status.watch surface " + surface + " is not a surface of boxprobe"},
	} {
		reply := viewCall(t, r.f, r.stored, surface, step.command, step.params)
		if failure, _ := reply["error"].(map[string]any); failure == nil || failure["message"] != step.message {
			t.Errorf("%s %v: the reply is %v; want the error %q", step.command, step.params, reply, step.message)
		}
	}
	if reply := viewCall(t, r.f, r.stored, surface, "runtime.status.watch", map[string]any{"name": "boxprobe.page", "surface": box}); reply["error"] != nil {
		t.Fatalf("the watch of boxprobe.page on %s is %v", box, reply)
	}
}

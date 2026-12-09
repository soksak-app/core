package workbench_test

import (
	"encoding/json"
	"fmt"
	"os"
	"slices"
	"strings"
	"testing"
)

// The dialog of the window (docs/spec/plugins.md#dialogs): a view opens a declared dialog of its plugin, the window places the dialog
// surface over its content and holds one dialog at a time, the open call replies with the result of the close of the dialog view, and
// every other end of the call removes the dialog.

// dialogSurfaceID is the dialog edit of textprobe in the window of the fixture: two windows may show the same dialog at once, and
// the host keys a surface across the windows, so the id names the window.
const dialogSurfaceID = "dialog/" + windowName + "/textprobe/edit"

// dialogShell is a shell whose plugin textprobe declares the dialog edit, with the surface of the first textprobe tab.
func dialogShell(t *testing.T) (*shellFixture, *surfaceHost, string) {
	t.Helper()
	document := strings.Replace(installedDocument, `"surface": {"menu": [{"title": "닫기"`,
		`"dialogs": {"edit": {"page": "ui/edit.html"}}, "surface": {"menu": [{"title": "닫기"`, 1)
	if document == installedDocument {
		t.Fatal("the installed document holds no textprobe surface to declare the dialog beside")
	}
	f, stored := surfaceShellOf(t, document)
	return f, stored, pluginSurface(t, stored, "textprobe")
}

// dialogCall delivers the view call id of surface and settles the frames that follow it.
func dialogCall(f *shellFixture, surface string, id int, command string, params any) {
	f.shell.Event("view-call", []any{map[string]any{"surface": surface, "plugin": "textprobe", "generation": 1, "id": id, "command": command, "params": params}})
	f.settle()
}

// errorOf returns the message of the error of reply, or "" when it replied without an error.
func errorOf(reply map[string]any) string {
	failure, _ := reply["error"].(map[string]any)
	message, _ := failure["message"].(string)
	return message
}

// replyOf returns the reply of the call id of surface, or nil when it has none.
func replyOf(stored *surfaceHost, surface string, id int) map[string]any {
	for _, reply := range stored.replies {
		if reply["surface"] == surface && reply["id"] == float64(id) {
			return reply
		}
	}
	return nil
}

// contract: surfaces.dialog-row
func TestADialogOpensOverTheWindowAndRepliesWithTheResultOfItsClose(t *testing.T) {
	f, stored, opener := dialogShell(t)
	dialogCall(f, opener, 5, "runtime.dialog.open", map[string]any{"name": "edit", "params": map[string]any{"row": 3}})
	if reply := replyOf(stored, opener, 5); reply != nil {
		t.Fatalf("the open call replied before the dialog closed: %v", reply)
	}
	placed := stored.lastSurfaces(t)[dialogSurfaceID]
	if placed == nil || placed["visible"] != true {
		t.Fatalf("the dialog surface is not placed visible: %v", placed)
	}
	start, _ := json.Marshal(placed["start"].(map[string]any)["dialog"])
	params, _ := json.Marshal(placed["start"].(map[string]any)["params"])
	if string(start) != fmt.Sprintf(`{"name":"edit","opener":%q}`, opener) || string(params) != `{"row":3}` {
		t.Fatalf("the dialog starts with the dialog %s and the params %s", start, params)
	}
	if got, want := f.status("core.modal"), fmt.Sprintf(`{"id":%q,"mode":"dialog","document":null,"plugin":"textprobe"}`, dialogSurfaceID); got != want {
		t.Fatalf("core.modal is %s, want %s", got, want)
	}
	// The workbench blurs its own drawing behind the dialog.
	if !strings.Contains(f.status("core.window.workbench"), `"background":true`) {
		t.Fatalf("the workbench behind the dialog is not blurred: %s", f.status("core.window.workbench"))
	}
	if !strings.Contains(f.status("core.surfaces"), fmt.Sprintf(`"kind":"dialog","sidebar":null,"dialog":{"name":"edit","opener":%q}`, opener)) {
		t.Fatalf("core.surfaces does not list the dialog: %s", f.status("core.surfaces"))
	}
	dialogCall(f, dialogSurfaceID, 6, "runtime.dialog.close", map[string]any{"result": map[string]any{"saved": true}})
	closed := replyOf(stored, dialogSurfaceID, 6)
	if closed == nil || closed["error"] != nil {
		t.Fatalf("the close call replied %v", closed)
	}
	reply := replyOf(stored, opener, 5)
	result, _ := json.Marshal(reply["result"])
	if reply == nil || reply["error"] != nil || string(result) != `{"saved":true}` {
		t.Fatalf("the open call replied %v", reply)
	}
	if _, placed := stored.lastSurfaces(t)[dialogSurfaceID]; placed {
		t.Fatal("the closed dialog surface is still placed")
	}
	if f.status("core.modal") != "null" {
		t.Fatalf("core.modal after the close is %s", f.status("core.modal"))
	}
}

func TestAnUndeclaredDialogASecondDialogAndACloseOfAnotherViewAreRefused(t *testing.T) {
	f, stored, opener := dialogShell(t)
	dialogCall(f, opener, 5, "runtime.dialog.open", map[string]any{"name": "other"})
	if reply := replyOf(stored, opener, 5); reply == nil || errorOf(reply) != "view call runtime.dialog.open other is not a dialog of textprobe" {
		t.Fatalf("the open of an undeclared dialog replied %v", reply)
	}
	dialogCall(f, opener, 6, "runtime.dialog.open", map[string]any{"name": "edit"})
	dialogCall(f, opener, 7, "runtime.dialog.open", map[string]any{"name": "edit"})
	if reply := replyOf(stored, opener, 7); reply == nil || errorOf(reply) != "view call runtime.dialog.open: the window shows the dialog edit of textprobe" {
		t.Fatalf("the second open replied %v", reply)
	}
	dialogCall(f, opener, 8, "runtime.dialog.close", map[string]any{"result": nil})
	if reply := replyOf(stored, opener, 8); reply == nil || errorOf(reply) != "view call runtime.dialog.close is served only to a dialog" {
		t.Fatalf("the close of the opener replied %v", reply)
	}
	if _, placed := stored.lastSurfaces(t)[dialogSurfaceID]; !placed {
		t.Fatal("a refused close removed the dialog")
	}
}

func TestTheCancelOfTheOpenCallRemovesTheDialog(t *testing.T) {
	f, stored, opener := dialogShell(t)
	dialogCall(f, opener, 5, "runtime.dialog.open", map[string]any{"name": "edit"})
	f.shell.Event("view-call", []any{map[string]any{"surface": opener, "plugin": "textprobe", "generation": 1, "id": 5, "command": "runtime.dialog.open", "cancel": true}})
	f.settle()
	if reply := replyOf(stored, opener, 5); reply == nil || errorOf(reply) != "cancelled" {
		t.Fatalf("the cancelled open call replied %v", reply)
	}
	if _, placed := stored.lastSurfaces(t)[dialogSurfaceID]; placed {
		t.Fatal("the dialog of a cancelled open call is still placed")
	}
}

func TestAModalOfTheWorkbenchIsRefusedWhileADialogIsOpen(t *testing.T) {
	f, _, opener := dialogShell(t)
	dialogCall(f, opener, 5, "runtime.dialog.open", map[string]any{"name": "edit"})
	if err := f.later("core.settings.open", map[string]any{}); err == nil || err.Error() != "the window shows the dialog edit of textprobe" {
		t.Fatalf("the settings opened beside the dialog: %v", err)
	}
	if !strings.Contains(f.status("core.modal"), dialogSurfaceID) {
		t.Fatalf("core.modal is %s", f.status("core.modal"))
	}
}

// A dialog surface has the composition of its declaration, with the document regions that the dialog page shows.
func TestADialogSurfaceHasTheRegionsOfItsDeclaration(t *testing.T) {
	document := strings.Replace(installedDocument, `"surface": {"menu": [{"title": "닫기"`,
		`"dialogs": {"edit": {"page": "ui/edit.html", "regions": [{"name": "page", "kind": "document", "input": "native"}]}}, "surface": {"menu": [{"title": "닫기"`, 1)
	f, stored := surfaceShellOf(t, document)
	opener := pluginSurface(t, stored, "textprobe")
	dialogCall(f, opener, 5, "runtime.dialog.open", map[string]any{"name": "edit", "params": nil})
	placed := stored.lastSurfaces(t)[dialogSurfaceID]
	got, _ := json.Marshal(placed["composition"])
	if want := `{"kind":"view","page":"ui/edit.html","regions":[{"input":"native","kind":"document","name":"page"}]}`; string(got) != want {
		t.Fatalf("the dialog surface has the composition %s, want %s", got, want)
	}
}

// The view of a dialog reads the composition of the dialog, not the one of the tab surface of its plugin, so the document regions that
// the dialog declares can be created in the dialog page.
func TestTheViewOfADialogReadsTheCompositionOfTheDialog(t *testing.T) {
	document := strings.Replace(installedDocument, `"surface": {"menu": [{"title": "닫기"`,
		`"dialogs": {"edit": {"page": "ui/edit.html", "regions": [{"name": "page", "kind": "document", "input": "native"}]}}, "surface": {"menu": [{"title": "닫기"`, 1)
	f, stored := surfaceShellOf(t, document)
	opener := pluginSurface(t, stored, "textprobe")
	dialogCall(f, opener, 5, "runtime.dialog.open", map[string]any{"name": "edit", "params": nil})
	dialogCall(f, dialogSurfaceID, 6, "composition.declaration", nil)
	reply := replyOf(stored, dialogSurfaceID, 6)
	got, _ := json.Marshal(reply["result"])
	if want := `{"kind":"view","overlays":[],"regions":[{"input":"native","kind":"document","name":"page"}]}`; reply == nil || reply["error"] != nil || string(got) != want {
		t.Fatalf("the dialog view read the composition %v %s, want %s", reply, got, want)
	}
}

// inertCommand is a command of the declaration file whose declaration carries inert, with its params schema.
type inertCommand struct {
	Name   string         `json:"name"`
	Params map[string]any `json:"params"`
	Inert  bool           `json:"inert"`
}

// inertCommands returns the commands of the declaration copy of the workbench that carry inert true, in the order of the file.
func inertCommands(t *testing.T) []inertCommand {
	t.Helper()
	text, err := os.ReadFile("../src/exposure.json")
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Exposes struct {
			Commands []inertCommand `json:"commands"`
		} `json:"exposes"`
	}
	if err := json.Unmarshal(text, &file); err != nil {
		t.Fatal(err)
	}
	var marked []inertCommand
	for _, command := range file.Exposes.Commands {
		if command.Inert {
			marked = append(marked, command)
		}
	}
	return marked
}

// sampleOf returns a value that the schema takes: its first enum value, or a value of its first type, an object holding each
// required member.
func sampleOf(schema map[string]any) any {
	if values, ok := schema["enum"].([]any); ok && len(values) > 0 {
		return values[0]
	}
	kind := schema["type"]
	if kinds, ok := kind.([]any); ok && len(kinds) > 0 {
		kind = kinds[0]
	}
	switch kind {
	case "object":
		value := map[string]any{}
		properties, _ := schema["properties"].(map[string]any)
		required, _ := schema["required"].([]any)
		for _, member := range required {
			name, _ := member.(string)
			property, _ := properties[name].(map[string]any)
			value[name] = sampleOf(property)
		}
		return value
	case "array":
		return []any{}
	case "string":
		return "x"
	case "number", "integer":
		return 0
	case "boolean":
		return false
	}
	return nil
}

// contract: dialog.inert-commands-refused
func TestEveryInertCommandIsRefusedWhileADialogIsOpen(t *testing.T) {
	f, _, opener := dialogShell(t)
	marked := inertCommands(t)
	for _, name := range []string{"core.settings.open", "core.settings-tab.nav", "core.plugins.browse", "core.plugins.show-updates", "core.debug.open", "core.card.menu"} {
		if !slices.ContainsFunc(marked, func(command inertCommand) bool { return command.Name == name }) {
			t.Fatalf("%s is not marked inert", name)
		}
	}
	dialogCall(f, opener, 5, "runtime.dialog.open", map[string]any{"name": "edit"})
	// A declared command that the workbench does not register is a gap of its own, which the run refuses as unregistered.
	registered, _ := f.shell.Registry().Names()
	for _, command := range marked {
		if !slices.Contains(registered, command.Name) {
			continue
		}
		if err := f.later(command.Name, sampleOf(command.Params)); err == nil || err.Error() != "the window shows the dialog edit of textprobe" {
			t.Errorf("%s ran behind the dialog: %v", command.Name, err)
		}
	}
	if err := f.later("core.settings-tab.nav", map[string]any{"unknown": 1}); err == nil || err.Error() != "command core.settings-tab.nav: unknown parameter unknown" {
		t.Errorf("the parameters are not checked before the refusal: %v", err)
	}
	if !strings.Contains(f.status("core.modal"), dialogSurfaceID) {
		t.Fatalf("core.modal is %s", f.status("core.modal"))
	}
}

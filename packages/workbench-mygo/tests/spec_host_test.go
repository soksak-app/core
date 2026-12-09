// The host of the spec surfaces (docs/spec/plugin-ui.md#messages, docs/spec/spec-renderer.md): the window mounts a spec tab of a plugin
// from its surface spec, serves the messages of its service at the next frame, draws the tree with the generated components and runs
// the events of its elements on the service with the drawn revision.
package workbench_test

import (
	"os"
	"path/filepath"
	"reflect"
	"strings"
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// specHostSpec is the surface spec main of boxprobe: a status text of the title of the state and a status button that opens it.
const specHostSpec = `{"kind": "statusBar", "expose": "boxprobe.bar", "props": {"size": [400, 24]}, "children": [
  {"kind": "statusText", "expose": "boxprobe.title", "props": {"color": "fg", "text": "/title"}},
  {"kind": "statusButton", "expose": "boxprobe.go", "props": {"label": "go"}, "press": {"command": "boxprobe.open", "params": {"title": "/title"}}}
]}`

// specHostDocument is specServiceDocument whose boxprobe declares the spec surface main in the folder dir.
func specHostDocument(t *testing.T, dir string) string {
	t.Helper()
	document := specServiceDocument(t)
	for _, change := range []struct{ from, to string }{
		{`"composition": {"kind": "spec", "ui": "main"}}`, `"composition": {"kind": "spec", "ui": "main"}}, "ui": {"surfaces": {"main": {"spec": "ui/main.json"}}}`},
		{`"package": "@scope/plugin-boxprobe", "version": "1.0.0", "folder": "/installed/plugin"`,
			`"package": "@scope/plugin-boxprobe", "version": "1.0.0", "folder": ` + jsonText(dir)},
	} {
		changed := strings.Replace(document, change.from, change.to, 1)
		if changed == document {
			t.Fatalf("the spec service document holds no %s", change.from)
		}
		document = changed
	}
	if err := os.MkdirAll(filepath.Join(dir, "ui"), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(dir, "ui", "main.json"), []byte(specHostSpec), 0o644); err != nil {
		t.Fatal(err)
	}
	return document
}

// pushedOf returns the view events name pushed to surface so far.
func (r *viewRelay) pushedOf(surface, name string) []map[string]any {
	r.mu.Lock()
	defer r.mu.Unlock()
	var events []map[string]any
	for _, pushed := range r.pushed {
		if pushed["surface"] == surface && pushed["event"] == name {
			events = append(events, pushed)
		}
	}
	return events
}

func TestASpecSurfaceIsServedByItsServiceAndDrawnByTheGeneratedComponents(t *testing.T) {
	w := newServiceWindowOf(t, &surfaceHost{}, specHostDocument(t, t.TempDir()))
	tab := pluginTab(t, w.f, "boxprobe")
	if reply := w.callOf(tab, "boxprobe", "ui.state", map[string]any{"surface": tab, "revision": 1, "state": map[string]any{}}); reply["error"] == nil ||
		reply["error"].(map[string]any)["message"] != "view call ui.state is served only to a service" {
		t.Fatalf("a view other than the service was served ui.state: %v", reply)
	}
	w.mustCall(boxService, "boxprobe", "ui.on", map[string]any{})
	mounted := w.pushedOf(boxService, "ui.mounted")
	if len(mounted) != 1 {
		t.Fatalf("the service received ui.mounted %v, want one", mounted)
	}
	if data, _ := mounted[0]["data"].(map[string]any); data["surface"] != tab || data["ui"] != "main" || data["revision"] != float64(0) {
		t.Fatalf("ui.mounted carries %v", mounted[0]["data"])
	}
	reply := w.callOf(boxService, "boxprobe", "ui.state", map[string]any{"surface": tab, "revision": 1, "state": map[string]any{"title": "hello"}})
	if !reflect.DeepEqual(reply["result"], map[string]any{"outcome": "applied", "current": float64(1)}) {
		t.Fatalf("ui.state replied %v", reply)
	}
	if reply := w.callOf(boxService, "boxprobe", "ui.state", map[string]any{"surface": "tab-none", "revision": 1, "state": map[string]any{}}); reply["error"] == nil ||
		reply["error"].(map[string]any)["message"] != "ui tab-none: not a mounted spec surface of boxprobe" {
		t.Fatalf("ui.state of a surface that is not mounted replied %v", reply)
	}
	title, ok := findNode(w.f.elementTree(), func(node ui.ElementNode) bool {
		exposed, _ := node.Key.(workbench.Exposed)
		return exposed.Name == "boxprobe.title"
	})
	if !ok {
		t.Fatal("the window draws no element boxprobe.title of the spec surface")
	}
	if !strings.Contains(nodeText(title), "hello") {
		t.Fatalf("boxprobe.title draws %q, want the title of the state", nodeText(title))
	}
	w.mustCall(boxService, "boxprobe", "runtime.command.register", map[string]any{"name": "boxprobe.open"})
	button, ok := findNode(w.f.elementTree(), func(node ui.ElementNode) bool {
		exposed, _ := node.Key.(workbench.Exposed)
		return exposed.Name == "boxprobe.go"
	})
	if !ok {
		t.Fatal("the window draws no element boxprobe.go of the spec surface")
	}
	w.f.tester.ClickAt(button.Bounds.X+2, button.Bounds.Y+2)
	request := w.request(0)
	if request["surface"] != boxService || request["command"] != "boxprobe.open" || !reflect.DeepEqual(request["params"], map[string]any{"title": "hello"}) ||
		!reflect.DeepEqual(request["caller"], map[string]any{"kind": "surface", "surface": tab}) ||
		!reflect.DeepEqual(request["ui"], map[string]any{"surface": tab, "revision": float64(1)}) {
		t.Fatalf("the press of boxprobe.go ran %v", request)
	}
}

// nodeText is the label and the text of node and of its descendants, in order.
func nodeText(node ui.ElementNode) string {
	text := node.Label + node.Text
	for _, child := range node.Children {
		text += nodeText(child)
	}
	return text
}

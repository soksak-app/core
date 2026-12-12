package workbench_test

import (
	"encoding/json"
	"strings"
	"testing"

	"github.com/egoist/mygo/ui"
)

// A hidden layer whose activity is attention, running or failed keeps a button of its own in the status bar, and a press of that button
// shows the layer; a press of the button of a shown layer hides it (docs/spec/plugins.md#layers, Status bar).
func TestPressingTheButtonOfAHiddenBusyLayerShowsIt(t *testing.T) {
	declared := strings.Replace(installedDocument, `{"name": "textprobe.screen", "description": "the screen", "schema": {"type": "object", "properties": {}}}`,
		`{"name": "textprobe.screen", "description": "the screen", "schema": {"type": ["string", "null"]}, "activity": true}`, 1)
	declared = strings.Replace(declared, `"surface": {"menu": [{"title": "닫기", "command": "textprobe.close"}],`,
		`"surface": {"presentations": ["tab", "layer"], "menu": [{"title": "닫기", "command": "textprobe.close"}],`, 1)
	if !strings.Contains(declared, `"activity": true`) || !strings.Contains(declared, `"presentations": ["tab", "layer"]`) {
		t.Fatal("the test document declares no activity status or no layer presentation of textprobe")
	}
	// The layer commands are commands of the tab state, which opens with the tab ports of the shell.
	stored := &surfaceHost{storedHost: storedHost{installed: declared}}
	stored.tabs = specTabPorts(&clock{})
	r := newViewRelayWith(t, stored, declared)
	surface := r.surface()
	r.call(surface, "runtime.native.on", map[string]any{"name": "exposure-request"})
	r.call(surface, "runtime.native.call", map[string]any{"name": "registered", "payload": map[string]any{"kind": "status", "name": "textprobe.screen"}})
	// The registration starts the watch of the activities, which reaches the view.
	var watch map[string]any
	r.f.until(func() bool {
		r.mu.Lock()
		defer r.mu.Unlock()
		for _, each := range r.pushed {
			if data, ok := each["data"].(map[string]any); ok && data["method"] == "status.watch" {
				watch = data
			}
		}
		return watch != nil
	})
	r.call(surface, "runtime.native.call", map[string]any{"name": "exposureReply", "payload": map[string]any{"id": watch["id"]}})
	r.f.run("core.layer.place", map[string]any{"tab": surface, "shown": false})
	// A hidden idle layer has no button of its own: it folds into the waiting button of its room.
	if r.f.has("core.statusbar.layer", surface) {
		t.Fatal("the hidden idle layer keeps a button of its own")
	}
	r.call(surface, "runtime.native.call", map[string]any{"name": "changed", "payload": map[string]any{"name": "textprobe.screen", "value": "attention", "version": 1}})
	r.f.settle()
	if !r.f.has("core.statusbar.layer", surface) {
		t.Fatal("the hidden layer of attention has no button of its own")
	}
	layers := status[[]map[string]any](t, r.f, "core.layers")
	if len(layers) != 1 || layers[0]["shown"] != false || layers[0]["activity"] != "attention" {
		t.Fatalf("core.layers is %v, want the hidden layer of attention", layers)
	}
	// The button draws the declared icon of its plugin and its title, and the icon of its activity stands before it, an image named by
	// the activity (docs/spec/activity.md#drawing).
	button, _ := exposedNode(r.f.tester.ElementTree(), "core.statusbar.layer", surface)
	mark, ok := exposedNode(r.f.tester.ElementTree(), "core.activity.layer", surface)
	if !ok || mark.Label != "응답 대기" || mark.Bounds.X+mark.Bounds.W > button.Bounds.X {
		t.Fatalf("the activity icon of the layer is %+v, want the image 응답 대기 before the button at %v", mark, button.Bounds.X)
	}
	// The view of the layer reported no title, so the button is named by its plugin.
	if !strings.Contains(button.Text, "textprobe") {
		t.Fatalf("the layer button draws %q, want its plugin while it has no title", button.Text)
	}
	r.f.click("core.statusbar.layer", surface)
	if layers := status[[]map[string]any](t, r.f, "core.layers"); len(layers) != 1 || layers[0]["shown"] != true {
		t.Fatalf("pressing the button of the hidden layer did not show it: %v", layers)
	}
	r.f.click("core.statusbar.layer", surface)
	if layers := status[[]map[string]any](t, r.f, "core.layers"); len(layers) != 1 || layers[0]["shown"] != false {
		t.Fatalf("pressing the button of the shown layer did not hide it: %v", layers)
	}
	// The hidden layer of attention keeps its button, which shows it again.
	if !r.f.has("core.statusbar.layer", surface) {
		t.Fatal("the hidden layer of attention lost its button")
	}
}

// A fold button runs core.layers.folded with its kind, which opens under it the menu of the layers that it folds; a pick shows a hidden
// layer, a second press closes the menu, and a kind that the bar does not draw is refused (docs/spec/plugins.md#layers, Status bar
// overflow drawing).
func TestTheFoldButtonListsItsLayersAndAPickShowsOne(t *testing.T) {
	declared := strings.Replace(installedDocument, `{"name": "textprobe.screen", "description": "the screen", "schema": {"type": "object", "properties": {}}}`,
		`{"name": "textprobe.screen", "description": "the screen", "schema": {"type": ["string", "null"]}, "activity": true}`, 1)
	declared = strings.Replace(declared, `"surface": {"menu": [{"title": "닫기", "command": "textprobe.close"}],`,
		`"surface": {"presentations": ["tab", "layer"], "menu": [{"title": "닫기", "command": "textprobe.close"}],`, 1)
	stored := &surfaceHost{storedHost: storedHost{installed: declared}}
	stored.tabs = specTabPorts(&clock{})
	r := newViewRelayWith(t, stored, declared)
	surface := r.surface()
	r.call(surface, "runtime.native.on", map[string]any{"name": "exposure-request"})
	r.call(surface, "runtime.native.call", map[string]any{"name": "registered", "payload": map[string]any{"kind": "status", "name": "textprobe.screen"}})
	var watch map[string]any
	r.f.until(func() bool {
		r.mu.Lock()
		defer r.mu.Unlock()
		for _, each := range r.pushed {
			if data, ok := each["data"].(map[string]any); ok && data["method"] == "status.watch" {
				watch = data
			}
		}
		return watch != nil
	})
	r.call(surface, "runtime.native.call", map[string]any{"name": "exposureReply", "payload": map[string]any{"id": watch["id"]}})
	r.f.run("core.layer.place", map[string]any{"tab": surface, "shown": false})
	r.call(surface, "runtime.native.call", map[string]any{"name": "changed", "payload": map[string]any{"name": "textprobe.screen", "value": "running", "version": 1}})
	r.f.settle()
	if !r.f.has("core.statusbar.layer", surface) {
		t.Fatal("the hidden running layer has no button of its own")
	}
	// A window too narrow for the icon of the layer folds it into the lump: with one layer the icon form is narrower than the running
	// fold, so the steps go from the icon to the lump.
	r.f.tester.SetSize(int(narrowStatus(t, r.f)), 800)
	r.f.settle()
	fold, ok := exposedNode(r.f.tester.ElementTree(), "core.statusbar.fold", "lump")
	if !ok {
		bar, _ := exposedNode(r.f.tester.ElementTree(), "core.statusbar", "")
		t.Fatalf("the bar of %v draws no lump; the texts of the bar are %q", bar.Bounds.W, bar.Text)
	}
	if fold.Label != "확인 0 · 진행 +1" {
		t.Fatalf("the lump reads %q, want 확인 0 · 진행 +1", fold.Label)
	}
	r.f.click("core.statusbar.fold", "lump")
	var menu struct {
		Open  bool   `json:"open"`
		Title string `json:"title"`
		Items []struct {
			Key string `json:"key"`
		} `json:"items"`
	}
	text, err := r.f.shell.Registry().Read("core.picker")
	if err != nil {
		t.Fatal(err)
	}
	raw, err := json.Marshal(text)
	if err != nil {
		t.Fatal(err)
	}
	if err := json.Unmarshal(raw, &menu); err != nil {
		t.Fatal(err)
	}
	if !menu.Open || menu.Title != "확인 0 · 진행 +1" || len(menu.Items) != 1 || menu.Items[0].Key != surface {
		t.Fatalf("the press opened the menu %+v", menu)
	}
	if _, ok := exposedNode(r.f.tester.ElementTree(), "core.statusbar.fold-item", surface); !ok {
		t.Fatal("the item of the menu has no element core.statusbar.fold-item")
	}
	r.f.run("core.picker.pick", map[string]any{"index": 0})
	if layers := status[[]map[string]any](t, r.f, "core.layers"); len(layers) != 1 || layers[0]["shown"] != true {
		t.Fatalf("the pick did not show the layer: %v", layers)
	}
	var refusal error
	r.f.shell.Registry().RunLater("core.layers.folded", json.RawMessage(`{"kind": "fold"}`), func(_ any, err error) { refusal = err })
	r.f.settle()
	if refusal == nil || !strings.HasPrefix(refusal.Error(), "the status bar draws no fold button of window ") {
		t.Fatalf("a kind that the bar does not draw answered %v", refusal)
	}
}

// narrowStatus is the width of a window whose status bar leaves no room for a layer button: the width of the bar less the room of its
// spacer, the room that the items of the bar do not take, and less the drawn layer button and its activity icon with their gaps.
func narrowStatus(t *testing.T, f *shellFixture) float32 {
	t.Helper()
	tree := f.tester.ElementTree()
	bar, ok := exposedNode(tree, "core.statusbar", "")
	if !ok {
		t.Fatal("the window draws no status bar")
	}
	// The layer buttons stand before the spacer, so the room that the items leave is the gap between the right of the layer button and
	// the left of the key hint, the last text of the bar.
	layer, ok := exposedNode(tree, "core.statusbar.layer", "")
	if !ok {
		t.Fatal("the bar draws no layer button")
	}
	hint, found := float32(0), false
	var walk func(nodes []ui.ElementNode)
	walk = func(nodes []ui.ElementNode) {
		for _, node := range nodes {
			if strings.HasSuffix(node.Text, " 설정") && node.Bounds.X > layer.Bounds.X && len(node.Children) == 0 {
				hint, found = node.Bounds.X, true
			}
			walk(node.Children)
		}
	}
	walk(tree)
	if !found {
		t.Fatal("the bar draws no key hint after its layer button")
	}
	free := hint - (layer.Bounds.X + layer.Bounds.W)
	taken := float32(0)
	for _, name := range []string{"core.statusbar.layer", "core.activity.layer"} {
		for _, node := range exposedNodesOf(tree, name) {
			taken += node.Bounds.W
		}
	}
	return bar.Bounds.W - free - taken
}

package workbench_test

import (
	"encoding/json"
	"strings"
	"testing"
)

// The tab overlays of the tab of a layer (docs/spec/plugins.md#tab-overlays, docs/spec/plugins.md#layers): core.tab.overlay takes the tab
// of a layer with a home or without one, a shown overlay takes the seat of a shown layer at its frame while the tab keeps its surface out
// of sight, and core.grid reports the overlays of the tabs of the layers without a home. The page and the gpuikit workbenches run the same
// checks (test/layer-overlays.test.mjs, tests/layer_overlays_test.rs).

// layerOverlayDocument is layerDocument with notes in the category terminal and a plugin gui that draws the overlay log over every tab of
// that category.
func layerOverlayDocument(t *testing.T) string {
	t.Helper()
	document := strings.Replace(layerDocument, `"mark": "n", "icon": "<path d=\"M1 1h14\"/>", "surface"`,
		`"mark": "n", "icon": "<path d=\"M1 1h14\"/>", "categories": ["terminal"], "surface"`, 1)
	if document == layerDocument {
		t.Fatal("the layer document holds no manifest of notes")
	}
	gui := `{"id": "gui", "package": "@scope/plugin-gui", "version": "1.0.0", "folder": "/installed/plugin", "manifest": {"maker": "acme", "id": "gui", "name": "GUI", "description": "gui",
		"mark": "g", "icon": "<path d=\"M1 1h14\"/>", "tabOverlays": [{"id": "log", "label": "LOG", "on": {"category": "terminal"}, "composition": {"kind": "view", "page": "ui/log.html"}}]}}`
	return strings.Replace(document, "\n]}", ",\n\t"+gui+"\n]}", 1)
}

// layerOverlayApp is layerApp with the document of the overlay checks.
func layerOverlayApp(t *testing.T) *tabApp {
	t.Helper()
	document := layerOverlayDocument(t)
	stored := &surfaceHost{}
	stored.installed = document
	stored.projects = []map[string]any{storedProject(
		map[string]any{"id": "tab-aaaaaa", "plugin": "notes", "title": "a", "role": nil, "origin": map[string]any{"directory": nil}},
		map[string]any{"id": "tab-bbbbbb", "plugin": "plain", "title": "b", "role": nil, "origin": map[string]any{"directory": nil}})}
	f := newTabApp(t, stored, document)
	f.command("core.project.activate", map[string]string{"id": "prj-a"})
	return f
}

// layerOverlayFrame is the frame of the layers of the overlay checks.
var layerOverlayFrame = map[string]any{"x": 40.0, "y": 50.0, "width": 360.0, "height": 240.0}

// seatedAt fails unless the last placement seats the surface id at the frame of the layer, visible as visible.
func (f *tabApp) seatedAt(id string, visible bool) {
	f.t.Helper()
	seat := f.stored.lastSurfaces(f.t)[id]
	if seat == nil || seat["visible"] != visible || seat["x"] != 40.0 || seat["y"] != 50.0 || seat["w"] != 360.0 || seat["h"] != 240.0 {
		f.t.Fatalf("the surface %s is seated at %v, want the frame of the layer with visible %v", id, seat, visible)
	}
}

// hiddenSeat fails unless the last placement holds the surface id with a seat that is not visible.
func (f *tabApp) hiddenSeat(id string) {
	f.t.Helper()
	if seat := f.stored.lastSurfaces(f.t)[id]; seat == nil || seat["visible"] != false {
		f.t.Fatalf("the surface %s is seated at %v, want a held seat that is not visible", id, seat)
	}
}

// overlayAnswer runs core.tab.overlay and fails unless it answers {tab, overlay, shown, surface}.
func (f *tabApp) overlayAnswer(tab, overlay string, shown bool) {
	f.t.Helper()
	result, failure := f.run(outside, "core.tab.overlay", map[string]any{"tab": tab, "overlay": overlay, "shown": shown})
	if failure != "" {
		f.t.Fatalf("core.tab.overlay on the tab of the layer %s failed: %s", tab, failure)
	}
	want := map[string]any{"tab": tab, "overlay": overlay, "shown": shown, "surface": "overlay/" + tab + "/" + overlay}
	if !sameJSON(f.t, mustJSON(f.t, result), mustJSON(f.t, want)) {
		f.t.Fatalf("core.tab.overlay answered %v, want %v", result, want)
	}
}

// layerState is the frame, the shown state and the home of the layer of the tab in core.layers.
func (f *tabApp) layerState(tab string) string {
	f.t.Helper()
	for _, layer := range f.layers() {
		if layer["tab"] == tab {
			return mustJSON(f.t, map[string]any{"frame": layer["frame"], "shown": layer["shown"], "home": layer["home"]})
		}
	}
	f.t.Fatalf("core.layers lists no layer of %s", tab)
	return ""
}

func TestAShownOverlayOfTheTabOfALayerWithAHomeTakesTheSeatOfTheLayer(t *testing.T) {
	f := layerOverlayApp(t)
	f.run(outside, "core.layer.place", map[string]any{"tab": "tab-aaaaaa", "frame": layerOverlayFrame})
	f.overlayAnswer("tab-aaaaaa", "gui.log", true)
	f.seatedAt("overlay/tab-aaaaaa/gui.log", true)
	f.hiddenSeat("tab-aaaaaa")
	want := mustJSON(t, map[string]any{"frame": layerOverlayFrame, "shown": true, "home": "main"})
	if got := f.layerState("tab-aaaaaa"); !sameJSON(t, got, want) {
		t.Fatalf("the layer is %s after the show of its overlay, want %s", got, want)
	}
	// A hidden layer seats its overlay invisibly, and a hide of the overlay gives the seat back to the tab.
	f.run(outside, "core.layer.hide", map[string]any{"tab": "tab-aaaaaa"})
	f.seatedAt("overlay/tab-aaaaaa/gui.log", false)
	f.run(outside, "core.layer.show", map[string]any{"tab": "tab-aaaaaa"})
	f.overlayAnswer("tab-aaaaaa", "gui.log", false)
	f.seatedAt("tab-aaaaaa", true)
	f.hiddenSeat("overlay/tab-aaaaaa/gui.log")
}

func TestCoreTabOverlayTakesTheTabOfALayerWithoutAHome(t *testing.T) {
	f := layerOverlayApp(t)
	result, failure := f.run(outside, "core.layout.open", map[string]any{"plugin": "notes", "presentation": "layer", "frame": layerOverlayFrame})
	if failure != "" {
		t.Fatalf("the open of a layer without a home failed: %s", failure)
	}
	tab, _ := result.(map[string]any)["tab"].(string)
	looseOverlays := func() string {
		var grid struct {
			Layers []struct {
				Tab      string `json:"tab"`
				Overlays []struct {
					Overlay string `json:"overlay"`
					Shown   bool   `json:"shown"`
				} `json:"overlays"`
			} `json:"layers"`
		}
		if err := json.Unmarshal([]byte(f.statusOf("core.grid")), &grid); err != nil {
			t.Fatal(err)
		}
		return mustJSON(t, grid.Layers)
	}
	f.overlayAnswer(tab, "gui.log", true)
	want := mustJSON(t, []map[string]any{{"tab": tab, "overlays": []map[string]any{{"overlay": "gui.log", "shown": true}}}})
	if got := looseOverlays(); !sameJSON(t, got, want) {
		t.Fatalf("the member layers of core.grid is %s, want %s", got, want)
	}
	f.seatedAt("overlay/"+tab+"/gui.log", true)
	f.hiddenSeat(tab)
	wantLayer := mustJSON(t, map[string]any{"frame": layerOverlayFrame, "shown": true, "home": nil})
	if got := f.layerState(tab); !sameJSON(t, got, wantLayer) {
		t.Fatalf("the layer is %s after the show of its overlay, want %s", got, wantLayer)
	}
	// An overlay that is not an overlay of the tab is refused as on the tab of a card.
	if _, failure := f.run(outside, "core.tab.overlay", map[string]any{"tab": tab, "overlay": "gui.none", "shown": true}); failure != "tab overlay gui.none does not match tab "+tab {
		t.Fatalf("core.tab.overlay with an overlay of no plugin answered %q", failure)
	}
	f.overlayAnswer(tab, "gui.log", false)
	f.seatedAt(tab, true)
}

// textSizeRead runs the view call runtime.textSize.read of the view of the surface of the plugin and returns its reply.
func (f *tabApp) textSizeRead(surface, plugin string) map[string]any {
	f.t.Helper()
	f.app.Emit(f.window, "view-call", map[string]any{"surface": surface, "plugin": plugin, "generation": 1, "id": 5, "command": "runtime.textSize.read"})
	f.settle()
	if len(f.stored.replies) == 0 {
		f.t.Fatalf("runtime.textSize.read of %s has no reply", surface)
	}
	return f.stored.replies[len(f.stored.replies)-1]
}

// looseLayerWithOverlay opens a layer of notes without a home whose overlay log is shown, with the frame factor 1.25, and returns its tab.
func looseLayerWithOverlay(t *testing.T, f *tabApp) string {
	t.Helper()
	f.run(outside, "core.settings.set", map[string]any{"scope": "common", "patch": map[string]any{"textSize": 1.25}})
	result, failure := f.run(outside, "core.layout.open", map[string]any{"plugin": "notes", "presentation": "layer", "frame": layerOverlayFrame})
	if failure != "" {
		t.Fatalf("the open of a layer without a home failed: %s", failure)
	}
	tab, _ := result.(map[string]any)["tab"].(string)
	f.overlayAnswer(tab, "gui.log", true)
	return tab
}

// The view of the tab of a layer without a home and of a tab overlay of that tab reads the frame factor, as a section does, because the
// layer is in no card (docs/spec/text-size.md).
func TestTheViewOfALayerWithoutAHomeAndOfItsOverlayReadsTheFrameFactor(t *testing.T) {
	f := layerOverlayApp(t)
	tab := looseLayerWithOverlay(t, f)
	for surface, plugin := range map[string]string{tab: "notes", "overlay/" + tab + "/gui.log": "gui"} {
		if reply := f.textSizeRead(surface, plugin); reply["error"] != nil || reply["result"] != 1.25 {
			t.Fatalf("runtime.textSize.read of %s is %v, want the frame factor 1.25", surface, reply)
		}
	}
}

// A layer without a home in a space off the screen is in no stored card, so its view and the view of its overlay read the frame factor
// there too, also as their first read (docs/spec/text-size.md).
func TestTheViewOfALayerWithoutAHomeOffTheScreenReadsTheFrameFactor(t *testing.T) {
	f := layerOverlayApp(t)
	tab := looseLayerWithOverlay(t, f)
	if _, failure := f.run(outside, "core.space.add", map[string]any{}); failure != "" {
		t.Fatalf("core.space.add failed: %s", failure)
	}
	for surface, plugin := range map[string]string{tab: "notes", "overlay/" + tab + "/gui.log": "gui"} {
		if reply := f.textSizeRead(surface, plugin); reply["error"] != nil || reply["result"] != 1.25 {
			t.Fatalf("runtime.textSize.read of %s off the screen is %v, want the frame factor 1.25", surface, reply)
		}
	}
}

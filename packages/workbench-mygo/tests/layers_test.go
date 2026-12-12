package workbench_test

import (
	"encoding/json"
	"slices"
	"strings"
	"testing"

	"github.com/egoist/mygo/ui"
)

// The layers of a window (docs/spec/plugins.md#layers): core.layer.place turns a tab of a plugin that declares the presentation layer
// into a layer of the shown space, core.layer.show and core.layer.hide show and hide it, core.layer.off ends it with its tab, core.layers
// lists the layers, the placement seats a shown layer at its frame and a hidden one invisibly, and the stored layout keeps the tab of a
// layer in its home card.

// layerDocument is a plugin notes whose surface declares the presentations tab and layer, beside a plugin plain whose surface declares
// only the tab.
const layerDocument = `{"plugins": [
	{"id": "notes", "package": "@scope/plugin-notes", "version": "1.0.0", "folder": "/installed/plugin", "manifest": {"maker": "acme", "id": "notes", "name": "노트", "description": "notes",
		"mark": "n", "icon": "<path d=\"M1 1h14\"/>", "surface": {"presentations": ["tab", "layer"], "composition": {"kind": "view", "page": "ui/index.html"}}}},
	{"id": "plain", "package": "@scope/plugin-plain", "version": "1.0.0", "folder": "/installed/plugin", "manifest": {"maker": "acme", "id": "plain", "name": "plain", "description": "plain",
		"mark": "p", "icon": "<path d=\"M1 1h14\"/>", "surface": {"composition": {"kind": "view", "page": "ui/index.html"}}}}
]}`

// layerApp is a window of an application whose project shows one card main with the tab tab-aaaaaa of notes, which is active, and the
// tab tab-bbbbbb of plain.
func layerApp(t *testing.T) *tabApp {
	t.Helper()
	stored := &surfaceHost{}
	stored.installed = layerDocument
	stored.projects = []map[string]any{storedProject(
		map[string]any{"id": "tab-aaaaaa", "plugin": "notes", "title": "a", "role": nil, "origin": map[string]any{"directory": nil}},
		map[string]any{"id": "tab-bbbbbb", "plugin": "plain", "title": "b", "role": nil, "origin": map[string]any{"directory": nil}})}
	f := newTabApp(t, stored, layerDocument)
	f.command("core.project.activate", map[string]string{"id": "prj-a"})
	return f
}

// layers reads core.layers.
func (f *tabApp) layers() []map[string]any {
	f.t.Helper()
	var list []map[string]any
	if err := json.Unmarshal([]byte(f.statusOf("core.layers")), &list); err != nil {
		f.t.Fatal(err)
	}
	return list
}

// storedMain reads the data of the card main of the stored layout of the
// space spc-aaaaaa, wherever the card sits in the tree.
func (f *tabApp) storedMain() map[string]any {
	f.t.Helper()
	text, err := json.Marshal(f.stored.projects[0]["spaces"])
	if err != nil {
		f.t.Fatal(err)
	}
	var spaces []struct {
		Layout struct {
			State struct {
				Root map[string]any `json:"root"`
			} `json:"state"`
		} `json:"layout"`
	}
	if err := json.Unmarshal(text, &spaces); err != nil {
		f.t.Fatal(err)
	}
	root := spaces[0].Layout.State.Root
	main := storedCard(root, "main")
	if main == nil {
		f.t.Fatalf("the stored layout holds no card main: %v", root)
	}
	return main["data"].(map[string]any)
}

// storedCard finds the card of a name in a stored layout node, which is
// a card or a cut whose kids hold nodes.
func storedCard(node map[string]any, name string) map[string]any {
	if node["card"] == name {
		return node
	}
	kids, _ := node["kids"].([]any)
	for _, kid := range kids {
		inner, _ := kid.(map[string]any)["node"].(map[string]any)
		if found := storedCard(inner, name); found != nil {
			return found
		}
	}
	return nil
}

// tabIDs are the ids of the tabs of stored card data.
func tabIDs(data map[string]any) []string {
	ids := []string{}
	for _, tab := range data["tabs"].([]any) {
		ids = append(ids, tab.(map[string]any)["id"].(string))
	}
	return ids
}

var defaultLayerFrame = map[string]any{"x": 80.0, "y": 80.0, "width": 640.0, "height": 420.0}

func TestAPlacedTabStaysInItsCardAsALayerWithItsHomeAndTheDefaultFrame(t *testing.T) {
	f := layerApp(t)
	result, failure := f.run(outside, "core.layer.place", map[string]any{"tab": "tab-aaaaaa"})
	if failure != "" {
		t.Fatalf("the place failed: %s", failure)
	}
	if !sameJSON(t, mustJSON(t, result), mustJSON(t, map[string]any{"tab": "tab-aaaaaa", "frame": defaultLayerFrame})) {
		t.Fatalf("the place answered %v", result)
	}
	want := []map[string]any{{"tab": "tab-aaaaaa", "plugin": "notes", "title": nil, "frame": defaultLayerFrame, "shown": true, "home": "main", "activity": nil, "note": nil}}
	if !sameJSON(t, f.statusOf("core.layers"), mustJSON(t, want)) {
		t.Fatalf("core.layers is %s", f.statusOf("core.layers"))
	}
	// The tab stays at its place in its card as a layer tab, and the card selects the tab that a close would select.
	data := f.storedMain()
	if ids := tabIDs(data); len(ids) != 2 || ids[0] != "tab-aaaaaa" || ids[1] != "tab-bbbbbb" || data["activeId"] != "tab-bbbbbb" {
		t.Fatalf("the card main holds %v and selects %v, want the layer tab at its place and tab-bbbbbb selected", ids, data["activeId"])
	}
}

func TestAPlaceOnALayerChangesOnlyItsFrame(t *testing.T) {
	f := layerApp(t)
	f.run(outside, "core.layer.place", map[string]any{"tab": "tab-aaaaaa"})
	f.run(outside, "core.layer.hide", map[string]any{"tab": "tab-aaaaaa"})
	frame := map[string]any{"x": 300.0, "y": 120.0, "width": 400.0, "height": 260.0}
	result, failure := f.run(outside, "core.layer.place", map[string]any{"tab": "tab-aaaaaa", "frame": frame})
	if failure != "" || !sameJSON(t, mustJSON(t, result), mustJSON(t, map[string]any{"tab": "tab-aaaaaa", "frame": frame})) {
		t.Fatalf("the place on a layer answered %v %q", result, failure)
	}
	layers := f.layers()
	if len(layers) != 1 || !sameJSON(t, mustJSON(t, layers[0]["frame"]), mustJSON(t, frame)) || layers[0]["shown"] != false || layers[0]["home"] != "main" {
		t.Fatalf("the place on a layer changed more than its frame: %v", layers)
	}
	// A place without a frame changes nothing.
	if result, failure := f.run(outside, "core.layer.place", map[string]any{"tab": "tab-aaaaaa"}); failure != "" ||
		!sameJSON(t, mustJSON(t, result), mustJSON(t, map[string]any{"tab": "tab-aaaaaa", "frame": frame})) {
		t.Fatalf("a place without a frame answered %v %q", result, failure)
	}
}

func TestPressingTheStatusLayerButtonShowsAndHidesItsLayer(t *testing.T) {
	f := layerApp(t)
	f.command("core.layer.place", map[string]any{"tab": "tab-aaaaaa"})
	button, ok := exposedNode(f.tester.ElementTree(), "core.statusbar.layer", "tab-aaaaaa")
	if !ok {
		t.Fatal("the status bar has no layer button for tab-aaaaaa")
	}
	f.tester.ClickAt(button.Bounds.X+button.Bounds.W/2, button.Bounds.Y+button.Bounds.H/2)
	f.settle()
	if layers := f.layers(); len(layers) != 1 || layers[0]["shown"] != false {
		t.Fatalf("pressing the shown layer button did not hide it: %v", layers)
	}
	// The hidden layer is idle, so it folds into the waiting button of its room and has no button of its own (docs/spec/plugins.md#layers,
	// Status bar).
	if _, ok := exposedNode(f.tester.ElementTree(), "core.statusbar.layer", "tab-aaaaaa"); ok {
		t.Fatal("the hidden idle layer keeps its button")
	}
	if _, ok := exposedNode(f.tester.ElementTree(), "core.statusbar.waiting", "main"); !ok {
		t.Fatal("the hidden idle layer does not fold into the 대기 button of its room")
	}
}

func TestShowAndHideFlipTheLayerAndOffEndsItsTab(t *testing.T) {
	f := layerApp(t)
	f.run(outside, "core.layer.place", map[string]any{"tab": "tab-aaaaaa"})
	if result, failure := f.run(outside, "core.layer.hide", map[string]any{"tab": "tab-aaaaaa"}); failure != "" ||
		!sameJSON(t, mustJSON(t, result), `{"tab":"tab-aaaaaa","shown":false}`) || f.layers()[0]["shown"] != false {
		t.Fatalf("the hide answered %v %q, layers %v", result, failure, f.layers())
	}
	if result, failure := f.run(outside, "core.layer.show", map[string]any{"tab": "tab-aaaaaa"}); failure != "" ||
		!sameJSON(t, mustJSON(t, result), `{"tab":"tab-aaaaaa","shown":true}`) || f.layers()[0]["shown"] != true {
		t.Fatalf("the show answered %v %q, layers %v", result, failure, f.layers())
	}
	if result, failure := f.run(outside, "core.layer.off", map[string]any{"tab": "tab-aaaaaa"}); failure != "" || !sameJSON(t, mustJSON(t, result), `{"closed":true}`) {
		t.Fatalf("the off answered %v %q", result, failure)
	}
	if len(f.layers()) != 0 {
		t.Fatalf("the layer stays after off: %v", f.layers())
	}
	if _, held := f.stored.lastSurfaces(t)["tab-aaaaaa"]; held {
		t.Fatal("the surface of the ended layer is still placed")
	}
	if ids := tabIDs(f.storedMain()); len(ids) != 1 || ids[0] != "tab-bbbbbb" {
		t.Fatalf("the stored card main holds %v after off", ids)
	}
}

func TestALayerRefusesAPluginWithoutTheLayerAndATabThatIsNoLayer(t *testing.T) {
	f := layerApp(t)
	if _, failure := f.run(outside, "core.layer.place", map[string]any{"tab": "tab-bbbbbb"}); failure != "plugin plain does not declare the presentation layer" {
		t.Fatalf("the place of plain failed with %q", failure)
	}
	small := map[string]any{"x": 0.0, "y": 0.0, "width": 199.0, "height": 400.0}
	if _, failure := f.run(outside, "core.layer.place", map[string]any{"tab": "tab-aaaaaa", "frame": small}); failure != "frame needs finite x and y and a size of at least 200 by 120" {
		t.Fatalf("the place with a small frame failed with %q", failure)
	}
	for _, name := range []string{"core.layer.show", "core.layer.hide", "core.layer.off"} {
		if _, failure := f.run(outside, name, map[string]any{"tab": "tab-aaaaaa"}); !strings.HasPrefix(failure, "tab tab-aaaaaa is no layer of window ") {
			t.Fatalf("%s of a tab failed with %q", name, failure)
		}
	}
	if len(f.layers()) != 0 {
		t.Fatalf("a refused place made a layer: %v", f.layers())
	}
}

func TestAShownLayerIsSeatedAtItsFrameAndAHiddenOneInvisibly(t *testing.T) {
	f := layerApp(t)
	frame := map[string]any{"x": 300.0, "y": 120.0, "width": 400.0, "height": 260.0}
	f.run(outside, "core.layer.place", map[string]any{"tab": "tab-aaaaaa", "frame": frame})
	seat := f.stored.lastSurfaces(t)["tab-aaaaaa"]
	if seat == nil || seat["visible"] != true || seat["x"] != 300.0 || seat["y"] != 120.0 || seat["w"] != 400.0 || seat["h"] != 260.0 {
		t.Fatalf("the shown layer is seated at %v", seat)
	}
	if seat["layer"] != 20.0 || seat["start"].(map[string]any)["dialog"] != nil {
		t.Fatalf("the layer seat uses the dialog host: %v", seat)
	}
	f.run(outside, "core.layer.hide", map[string]any{"tab": "tab-aaaaaa"})
	seat = f.stored.lastSurfaces(t)["tab-aaaaaa"]
	if seat == nil || seat["visible"] != false || seat["layer"] != 20.0 || seat["x"] != 300.0 || seat["y"] != 120.0 || seat["w"] != 400.0 || seat["h"] != 260.0 {
		t.Fatalf("the hidden layer does not keep its invisible seat at its frame: %v", seat)
	}
}

func TestAPressOutsideTheLayerFrameFocusesTheCardUnderIt(t *testing.T) {
	f := layerApp(t)
	f.run(outside, "core.layout.move", map[string]any{"tab": "tab-bbbbbb", "card": "main", "side": "right"})
	f.run(outside, "core.layer.place", map[string]any{"tab": "tab-aaaaaa", "frame": map[string]any{"x": 80.0, "y": 80.0, "width": 640.0, "height": 420.0}})
	seat := f.stored.lastSurfaces(t)["tab-aaaaaa"]
	if seat == nil || seat["layer"] != 20.0 || seat["visible"] != true || seat["start"].(map[string]any)["dialog"] != nil {
		t.Fatalf("the shown layer seat is %v", seat)
	}
	f.app.Emit(f.window, "surface-pressed", "tab-bbbbbb")
	f.settle()
	var grid struct {
		Cards []struct {
			ID      string `json:"id"`
			Focused bool   `json:"focused"`
		} `json:"cards"`
	}
	if err := json.Unmarshal([]byte(f.statusOf("core.grid")), &grid); err != nil {
		t.Fatal(err)
	}
	for _, card := range grid.Cards {
		if card.ID == "card-2" && card.Focused {
			return
		}
	}
	t.Fatalf("the press outside the layer frame did not focus card-2: %s", f.statusOf("core.grid"))
}

func TestTheStoredLayoutHoldsTheTabOfALayerInItsHomeCard(t *testing.T) {
	f := layerApp(t)
	f.run(outside, "core.layer.place", map[string]any{"tab": "tab-aaaaaa"})
	data := f.storedMain()
	if ids := tabIDs(data); len(ids) != 2 || ids[0] != "tab-aaaaaa" || ids[1] != "tab-bbbbbb" {
		t.Fatalf("the stored card main holds %v, want the layer tab at its place and then tab-bbbbbb", ids)
	}
	mark := data["tabs"].([]any)[0].(map[string]any)["layer"]
	if !sameJSON(t, mustJSON(t, mark), mustJSON(t, map[string]any{"frame": defaultLayerFrame, "shown": true})) {
		t.Fatalf("the stored layer tab carries the mark %v", mark)
	}
	if data["activeId"] != "tab-bbbbbb" {
		t.Fatalf("the stored card main selects %v, want the tab that stays in the card", data["activeId"])
	}
}

func TestAPlaceWithShownFalseMakesAClosedLayer(t *testing.T) {
	f := layerApp(t)
	if _, failure := f.run(outside, "core.layer.place", map[string]any{"tab": "tab-aaaaaa", "shown": false}); failure != "" {
		t.Fatalf("the closed place failed: %s", failure)
	}
	if layers := f.layers(); len(layers) != 1 || layers[0]["shown"] != false || layers[0]["home"] != "main" {
		t.Fatalf("the closed place made %v", layers)
	}
	if seat := f.stored.lastSurfaces(t)["tab-aaaaaa"]; seat == nil || seat["visible"] != false {
		t.Fatalf("the closed layer is seated at %v, want a held seat that is not visible", seat)
	}
	// On a layer, shown changes with the frame.
	if _, failure := f.run(outside, "core.layer.place", map[string]any{"tab": "tab-aaaaaa", "shown": true}); failure != "" || f.layers()[0]["shown"] != true {
		t.Fatalf("the place with shown true answered %q, layers %v", failure, f.layers())
	}
}

func TestAPlaceChecksItsFrameBeforeItsTab(t *testing.T) {
	f := layerApp(t)
	small := map[string]any{"x": 0.0, "y": 0.0, "width": 199.0, "height": 400.0}
	if _, failure := f.run(outside, "core.layer.place", map[string]any{"tab": "tab-bbbbbb", "frame": small}); failure != "frame needs finite x and y and a size of at least 200 by 120" {
		t.Fatalf("the place of plain with a small frame failed with %q", failure)
	}
}

func TestAPlaceRefusesAShownThatIsNoBooleanByItsDeclaredParams(t *testing.T) {
	f := layerApp(t)
	if _, failure := f.run(outside, "core.layer.place", map[string]any{"tab": "tab-aaaaaa", "shown": "yes"}); failure != "invalid params for core.layer.place" {
		t.Fatalf("the place with shown yes failed with %q", failure)
	}
	if len(f.layers()) != 0 {
		t.Fatalf("a refused place made a layer: %v", f.layers())
	}
}

func TestAMoveTakesTheTabOfALayerIntoACardWithItsSurface(t *testing.T) {
	f := layerApp(t)
	f.run(outside, "core.layer.place", map[string]any{"tab": "tab-aaaaaa"})
	for range 2 {
		result, failure := f.run(outside, "core.layout.move", map[string]any{"tab": "tab-aaaaaa", "card": "main"})
		if failure != "" || !sameJSON(t, mustJSON(t, result), `{"card":"main","tab":"tab-aaaaaa"}`) {
			t.Fatalf("the move answered %v %q", result, failure)
		}
	}
	if len(f.layers()) != 0 {
		t.Fatalf("the layer stays after the move: %v", f.layers())
	}
	data := f.storedMain()
	if ids := tabIDs(data); len(ids) != 2 || ids[0] != "tab-aaaaaa" || ids[1] != "tab-bbbbbb" || data["activeId"] != "tab-aaaaaa" {
		t.Fatalf("the card main holds %v and selects %v, want the returned tab at its place and selected", ids, data["activeId"])
	}
	// The surface of the tab stays and is seated in the card again.
	if seat := f.stored.lastSurfaces(t)["tab-aaaaaa"]; seat == nil || seat["visible"] != true {
		t.Fatalf("the moved tab is seated at %v", seat)
	}
}

func TestAMoveWithASideSplitsTheCardForTheTabOfALayer(t *testing.T) {
	f := layerApp(t)
	f.run(outside, "core.layer.place", map[string]any{"tab": "tab-aaaaaa"})
	result, failure := f.run(outside, "core.layout.move", map[string]any{"tab": "tab-aaaaaa", "card": "main", "side": "bottom"})
	answer, _ := result.(map[string]any)
	if failure != "" || answer["tab"] != "tab-aaaaaa" || answer["card"] == "main" || answer["card"] == nil {
		t.Fatalf("the move with a side answered %v %q", result, failure)
	}
	if again, _ := f.run(outside, "core.layout.move", map[string]any{"tab": "tab-aaaaaa", "card": "main", "side": "bottom"}); !sameJSON(t, mustJSON(t, again), mustJSON(t, answer)) {
		t.Fatalf("the second move answered %v, want %v", again, answer)
	}
	if len(f.layers()) != 0 {
		t.Fatalf("the layer stays after the move: %v", f.layers())
	}
	if ids := tabIDs(f.storedMain()); len(ids) != 1 || ids[0] != "tab-bbbbbb" {
		t.Fatalf("the card main holds %v, want tab-bbbbbb only", ids)
	}
}

func TestARefusedMoveKeepsTheLayer(t *testing.T) {
	f := layerApp(t)
	f.run(outside, "core.layer.place", map[string]any{"tab": "tab-aaaaaa"})
	if _, failure := f.run(outside, "core.layout.move", map[string]any{"tab": "tab-aaaaaa", "card": "card-9"}); !strings.HasPrefix(failure, "card card-9 is not in the layout of window ") {
		t.Fatalf("the move to an unknown card failed with %q", failure)
	}
	if len(f.layers()) != 1 {
		t.Fatalf("a refused move ended the layer: %v", f.layers())
	}
}

func TestAMoveWithASideSplitsTheEmptyHomeOfALayer(t *testing.T) {
	f := layerApp(t)
	if _, failure := f.run(outside, "core.layout.close", map[string]any{"tab": "tab-bbbbbb"}); failure != "" {
		t.Fatalf("the close failed: %s", failure)
	}
	f.run(outside, "core.layer.place", map[string]any{"tab": "tab-aaaaaa"})
	params := map[string]any{"tab": "tab-aaaaaa", "card": "main", "side": "bottom"}
	result, failure := f.run(outside, "core.layout.move", params)
	answer, _ := result.(map[string]any)
	if failure != "" || answer["tab"] != "tab-aaaaaa" || answer["card"] == "main" || answer["card"] == nil {
		t.Fatalf("the move toward a side of the empty home answered %v %q", result, failure)
	}
	if again, _ := f.run(outside, "core.layout.move", params); !sameJSON(t, mustJSON(t, again), mustJSON(t, answer)) {
		t.Fatalf("the second move answered %v, want %v", again, answer)
	}
	if len(f.layers()) != 0 {
		t.Fatalf("the layer stays after the move: %v", f.layers())
	}
	if tabs, _ := f.storedMain()["tabs"].([]any); len(tabs) != 0 {
		t.Fatalf("the empty home holds %v, want no tab", tabs)
	}
}

// dragOf reads core.drag.
func (f *tabApp) dragOf() map[string]any {
	f.t.Helper()
	var drag map[string]any
	if err := json.Unmarshal([]byte(f.statusOf("core.drag")), &drag); err != nil {
		f.t.Fatal(err)
	}
	return drag
}

func TestADragOfTheChipOfALayerDropsTheTabIntoTheCardUnderThePoint(t *testing.T) {
	f := layerApp(t)
	// The host holds a view of each surface, so the test reads which view takes the pointer at a point (WebViewAt).
	f.stored.elements, f.stored.ownViews = true, true
	// The frame has the backing scale of the window, at whose device pixels the framework stands each view.
	f.tester.SetScale(float32(f.stored.window.Scale))
	f.settle()
	// taken reads which points of the window a view takes the pointer at, on a grid of 20 points.
	taken := func() map[ui.Point]bool {
		points := map[ui.Point]bool{}
		for y := float32(10); y < 800; y += 20 {
			for x := float32(10); x < 1200; x += 20 {
				points[ui.Point{X: x, Y: y}] = f.tester.WebViewAt(x, y) != nil
			}
		}
		return points
	}
	f.run(outside, "core.layer.place", map[string]any{"tab": "tab-aaaaaa"})
	drag := func(x, y float64, phase string) (any, string) {
		return f.run(outside, "core.layer.drag", map[string]any{"tab": "tab-aaaaaa", "x": x, "y": y, "phase": phase})
	}
	before := taken()
	if result, failure := drag(900, 650, "start"); failure != "" || !sameJSON(t, mustJSON(t, result), `{"tab":"tab-aaaaaa","card":"main"}`) {
		t.Fatalf("the start over main answered %v %q", result, failure)
	}
	state := f.dragOf()
	if state == nil || state["tab"] != "tab-aaaaaa" || state["card"] != "" || state["layer"] != true || state["moved"] != false ||
		!sameJSON(t, mustJSON(t, state["target"]), `{"card":"main","zone":"centre"}`) || state["preview"] == nil {
		t.Fatalf("core.drag is %v", state)
	}
	// The drop target of the card under the point is drawn as the drop preview core.drop (F1980-3).
	if drop, drawn := exposedNode(f.tester.ElementTree(), "core.drop", ""); !drawn || drop.Bounds.W <= 0 || drop.Bounds.H <= 0 {
		t.Fatal("the drag over main draws no drop preview core.drop")
	}
	// Canvas 9 of Main.dc.html: the dashed drop target with its label over the card and the chip ghost at the point, painted over the
	// native view and taking no pointer, so the view of main keeps the pointer under them (docs/spec/native-surfaces.md#top-layer, F1982-3).
	tree := f.tester.ElementTree()
	target, drawn := exposedNode(tree, "core.layer.drop", "")
	if !drawn || target.Bounds.W <= 0 || target.Bounds.H <= 0 {
		t.Fatal("the drag over main draws no drop target core.layer.drop")
	}
	if !strings.Contains(target.Text, "여기에 놓으면 이 카드의 탭") {
		t.Fatalf("the drop target reads %q, want its label", target.Text)
	}
	ghost, drawn := exposedNode(tree, "core.layer.ghost", "")
	if !drawn || ghost.Bounds.X != 900 || ghost.Bounds.Y != 650 {
		t.Fatalf("the chip ghost is %+v (drawn %v), want it at the point 900, 650", ghost.Bounds, drawn)
	}
	// The ghost copies the chip: the title of core.layers, or the plugin id before the tab reports one (docs/spec/plugins.md#layers).
	shown := f.layers()[0]
	title, _ := shown["title"].(string)
	if title == "" {
		title, _ = shown["plugin"].(string)
	}
	if !strings.Contains(ghost.Text, title) {
		t.Fatalf("the chip ghost reads %q, want %q", ghost.Text, title)
	}
	// The views take the pointer at the same points as before the drag: the drop target and the ghost give no cover.
	views := 0
	for point, was := range taken() {
		if was {
			views++
		}
		if was != before[point] {
			t.Fatalf("at %v a view takes the pointer %v during the drag and %v before it: the drop target %+v or the chip ghost %+v covers it",
				point, was, before[point], target.Bounds, ghost.Bounds)
		}
	}
	if views == 0 {
		t.Fatal("no view takes the pointer at any point, so the check of the covers reads nothing")
	}
	// A point over a window sidebar and a point over the shown layer name no card.
	for _, point := range [][2]float64{{100, 650}, {300, 300}} {
		if result, failure := drag(point[0], point[1], "move"); failure != "" || !sameJSON(t, mustJSON(t, result), `{"tab":"tab-aaaaaa","card":null}`) {
			t.Fatalf("the move to %v answered %v %q", point, result, failure)
		}
	}
	if state := f.dragOf(); state["moved"] != true || state["target"] != nil || state["preview"] != nil {
		t.Fatalf("core.drag over no card is %v", state)
	}
	if drop, drawn := exposedNode(f.tester.ElementTree(), "core.drop", ""); drawn && (drop.Bounds.W > 0 || drop.Bounds.H > 0) {
		t.Fatal("the drag over no card draws the drop preview core.drop")
	}
	if _, drawn := exposedNode(f.tester.ElementTree(), "core.layer.drop", ""); drawn {
		t.Fatal("the drag over no card draws the drop target core.layer.drop")
	}
	if _, drawn := exposedNode(f.tester.ElementTree(), "core.layer.ghost", ""); !drawn {
		t.Fatal("the drag over no card draws no chip ghost core.layer.ghost")
	}
	if result, failure := drag(900, 650, "drop"); failure != "" || !sameJSON(t, mustJSON(t, result), `{"tab":"tab-aaaaaa","card":"main"}`) {
		t.Fatalf("the drop over main answered %v %q", result, failure)
	}
	if f.statusOf("core.drag") != "null" || len(f.layers()) != 0 {
		t.Fatalf("after the drop core.drag is %s and the layers %v", f.statusOf("core.drag"), f.layers())
	}
	// The drop is core.layout.move {tab, card}, and main holds the tab: it selects the tab and moves it nowhere (docs/spec/cli.md, core.layout.move).
	if ids := tabIDs(f.storedMain()); len(ids) != 2 || ids[0] != "tab-aaaaaa" || ids[1] != "tab-bbbbbb" {
		t.Fatalf("the card main holds %v", ids)
	}
}

func TestADragOfTheChipOfALayerKeepsTheLayerAndRefusesATabThatIsNotDragged(t *testing.T) {
	f := layerApp(t)
	drag := func(tab string, x, y float64, phase string) (any, string) {
		return f.run(outside, "core.layer.drag", map[string]any{"tab": tab, "x": x, "y": y, "phase": phase})
	}
	if _, failure := drag("tab-bbbbbb", 900, 650, "start"); !strings.HasPrefix(failure, "tab tab-bbbbbb is no layer of window ") {
		t.Fatalf("the start of a tab failed with %q", failure)
	}
	f.run(outside, "core.layer.place", map[string]any{"tab": "tab-aaaaaa"})
	for _, phase := range []string{"move", "drop", "cancel"} {
		if _, failure := drag("tab-aaaaaa", 900, 650, phase); failure != "tab tab-aaaaaa is not dragged" {
			t.Fatalf("the %s without a start failed with %q", phase, failure)
		}
	}
	drag("tab-aaaaaa", 900, 650, "start")
	if result, failure := drag("tab-aaaaaa", 300, 300, "drop"); failure != "" || !sameJSON(t, mustJSON(t, result), `{"tab":"tab-aaaaaa","card":null}`) {
		t.Fatalf("the drop over the layer answered %v %q", result, failure)
	}
	drag("tab-aaaaaa", 900, 650, "start")
	if result, failure := drag("tab-aaaaaa", 900, 650, "cancel"); failure != "" || !sameJSON(t, mustJSON(t, result), `{"tab":"tab-aaaaaa","card":null}`) {
		t.Fatalf("the cancel answered %v %q", result, failure)
	}
	if f.statusOf("core.drag") != "null" || len(f.layers()) != 1 {
		t.Fatalf("after the cancel core.drag is %s and the layers %v", f.statusOf("core.drag"), f.layers())
	}
	drag("tab-aaaaaa", 900, 650, "start")
	f.run(outside, "core.layer.off", map[string]any{"tab": "tab-aaaaaa"})
	if f.statusOf("core.drag") != "null" {
		t.Fatalf("the end of the layer left core.drag %s", f.statusOf("core.drag"))
	}
}

// The placement gives each surface the layer of its seat: 20 for the surface of a layer and 10 for the surface of a card, also for a tab
// that a move takes back into a card (docs/spec/native-surfaces.md#surface-host-container).
func TestThePlacementGivesEachSurfaceTheLayerOfItsSeat(t *testing.T) {
	f := layerApp(t)
	layerOf := func(id string) any {
		t.Helper()
		seat := f.stored.lastSurfaces(t)[id]
		if seat == nil {
			t.Fatalf("the placement holds no surface %s", id)
		}
		return seat["layer"]
	}
	if layer := layerOf("tab-aaaaaa"); layer != 10.0 {
		t.Fatalf("the surface of the card has the layer %v, want 10", layer)
	}
	f.run(outside, "core.layer.place", map[string]any{"tab": "tab-aaaaaa"})
	if layer := layerOf("tab-aaaaaa"); layer != 20.0 {
		t.Fatalf("the surface of the layer has the layer %v, want 20", layer)
	}
	if _, failure := f.run(outside, "core.layout.move", map[string]any{"tab": "tab-aaaaaa", "card": "main"}); failure != "" {
		t.Fatalf("the move failed: %s", failure)
	}
	if layer := layerOf("tab-aaaaaa"); layer != 10.0 {
		t.Fatalf("the surface of the moved tab has the layer %v, want 10", layer)
	}
}

// A press on a shown layer below another shown layer gives it the next raise of the window, a press on the top layer or on a layer that
// is the only shown one raises nothing, and core.layers keeps the order of the places
// (docs/spec/native-surfaces.md#surface-host-container).
// contract: surface-host.a-raise-puts-a-host-at-the-top-of-its-layer
func TestAPressOnALayerBelowAnotherGivesItTheNextRaise(t *testing.T) {
	stored := &surfaceHost{}
	stored.installed = layerDocument
	stored.projects = []map[string]any{storedProject(
		map[string]any{"id": "tab-aaaaaa", "plugin": "notes", "title": "a", "role": nil, "origin": map[string]any{"directory": nil}},
		map[string]any{"id": "tab-cccccc", "plugin": "notes", "title": "c", "role": nil, "origin": map[string]any{"directory": nil}},
		map[string]any{"id": "tab-bbbbbb", "plugin": "plain", "title": "b", "role": nil, "origin": map[string]any{"directory": nil}})}
	f := newTabApp(t, stored, layerDocument)
	f.command("core.project.activate", map[string]string{"id": "prj-a"})
	raiseOf := func(id string) float64 {
		t.Helper()
		seat := f.stored.lastSurfaces(t)[id]
		if seat == nil {
			t.Fatalf("the placement holds no surface %s", id)
		}
		// default: a surface without raise carries 0 (docs/spec/native-surfaces.md#surface-host-container).
		raise, _ := seat["raise"].(float64)
		return raise
	}
	f.run(outside, "core.layer.place", map[string]any{"tab": "tab-aaaaaa"})
	f.run(outside, "core.layer.place", map[string]any{"tab": "tab-cccccc"})
	if a, c := raiseOf("tab-aaaaaa"), raiseOf("tab-cccccc"); a != 0 || c != 0 {
		t.Fatalf("the layers that were never raised carry the raises %v and %v, want 0", a, c)
	}
	f.app.Emit(f.window, "surface-pressed", "tab-cccccc")
	f.settle()
	if c := raiseOf("tab-cccccc"); c != 0 {
		t.Fatalf("a press on the top layer gave it the raise %v", c)
	}
	f.app.Emit(f.window, "surface-pressed", "tab-aaaaaa")
	f.settle()
	first := raiseOf("tab-aaaaaa")
	if first <= 0 {
		t.Fatalf("a press on the layer below the other gave it the raise %v", first)
	}
	f.app.Emit(f.window, "surface-pressed", "tab-aaaaaa")
	f.settle()
	if a := raiseOf("tab-aaaaaa"); a != first {
		t.Fatalf("a second press on the raised layer changed its raise to %v", a)
	}
	f.app.Emit(f.window, "surface-pressed", "tab-cccccc")
	f.settle()
	if c := raiseOf("tab-cccccc"); c <= first {
		t.Fatalf("the next raise %v is not larger than the raise %v before it", c, first)
	}
	f.run(outside, "core.layer.hide", map[string]any{"tab": "tab-cccccc"})
	f.app.Emit(f.window, "surface-pressed", "tab-aaaaaa")
	f.settle()
	if a := raiseOf("tab-aaaaaa"); a != first {
		t.Fatalf("a press with no shown layer above changed the raise to %v", a)
	}
	var order []any
	for _, layer := range f.layers() {
		order = append(order, layer["tab"])
	}
	if want := []any{"tab-aaaaaa", "tab-cccccc"}; !slices.Equal(order, want) {
		t.Fatalf("core.layers lists %v, want the order of the places %v", order, want)
	}
}

// An idle layer folds into the waiting button of its room, whose press opens the menu of the idle layers of the room; a pick shows the layer,
// and a room without an idle layer is refused (docs/spec/plugins.md#layers, Status bar).
func TestTheWaitingButtonOfARoomListsItsIdleLayersAndAPickShowsOne(t *testing.T) {
	f := layerApp(t)
	f.command("core.layer.place", map[string]any{"tab": "tab-aaaaaa", "shown": false})
	if _, ok := exposedNode(f.tester.ElementTree(), "core.statusbar.layer", "tab-aaaaaa"); ok {
		t.Fatal("the idle layer keeps a button of its own")
	}
	button, ok := exposedNode(f.tester.ElementTree(), "core.statusbar.waiting", "main")
	if !ok {
		t.Fatal("the status bar has no 대기 button of the room main")
	}
	if button.Label != "대기 1" {
		t.Fatalf("the 대기 button reads %q, want 대기 1", button.Label)
	}
	f.tester.ClickAt(button.Bounds.X+button.Bounds.W/2, button.Bounds.Y+button.Bounds.H/2)
	f.settle()
	var menu struct {
		Open  bool   `json:"open"`
		Title string `json:"title"`
		Items []struct {
			Key  string `json:"key"`
			Name string `json:"name"`
		} `json:"items"`
	}
	if err := json.Unmarshal([]byte(f.statusOf("core.picker")), &menu); err != nil {
		t.Fatal(err)
	}
	if !menu.Open || menu.Title != "대기 1" || len(menu.Items) != 1 || menu.Items[0].Key != "tab-aaaaaa" || menu.Items[0].Name != "notes" {
		t.Fatalf("the press opened the menu %+v", menu)
	}
	if _, ok := exposedNode(f.tester.ElementTree(), "core.statusbar.waiting-item", "tab-aaaaaa"); !ok {
		t.Fatal("the item of the menu has no element core.statusbar.waiting-item")
	}
	f.command("core.picker.pick", map[string]any{"index": 0})
	if layers := f.layers(); len(layers) != 1 || layers[0]["shown"] != true {
		t.Fatalf("the pick did not show the layer: %v", layers)
	}
	if _, failure := f.run(outside, "core.layers.waiting", map[string]any{"room": "main"}); !strings.HasPrefix(failure, "room main holds no idle layer of window ") {
		t.Fatalf("a room without an idle layer answered %q", failure)
	}
	if _, failure := f.run(outside, "core.layers.waiting", map[string]any{"room": nil}); !strings.HasPrefix(failure, "room null holds no idle layer of window ") {
		t.Fatalf("the room null without an idle layer answered %q", failure)
	}
}

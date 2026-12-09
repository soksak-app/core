package workbench_test

import (
	"encoding/json"
	"fmt"
	"reflect"
	"strings"
	"testing"
)

// The modals of a window (docs/spec/plugins.md#presentations): core.layout.open with presentation modal opens the surface of a plugin
// that declares the presentation as a dialog surface over the window, the modals wait in the order of their opens, core.modal.place
// turns a modal into a tab at its place with its params and its last tab state, and core.modal.close ends it.

// modalDocument is a plugin notes whose surface takes the params {url}, keeps a tab state and declares the presentations tab and modal,
// beside a plugin plain whose surface declares only the tab.
const modalDocument = `{"plugins": [
	{"id": "notes", "package": "@scope/plugin-notes", "version": "1.0.0", "folder": "/installed/plugin", "manifest": {"maker": "acme", "id": "notes", "name": "노트", "description": "notes",
		"mark": "n", "icon": "<path d=\"M1 1h14\"/>", "dialogs": {"edit": {"page": "ui/edit.html"}}, "surface": {"presentations": ["tab", "modal"], "params": {"type": "object", "properties": {"url": {"type": "string"}}, "required": ["url"]},
			"unload": {"format": 1, "maxBytes": 1024}, "composition": {"kind": "view", "page": "ui/index.html", "regions": [{"name": "page", "kind": "document", "input": "native"}]}}}},
	{"id": "plain", "package": "@scope/plugin-plain", "version": "1.0.0", "folder": "/installed/plugin", "manifest": {"maker": "acme", "id": "plain", "name": "plain", "description": "plain",
		"mark": "p", "icon": "<path d=\"M1 1h14\"/>", "surface": {"params": {"type": "object", "properties": {"url": {"type": "string"}}}, "composition": {"kind": "view", "page": "ui/index.html"}}}}
]}`

// modalApp is a window of an application whose project shows one card main with the tab tab-aaaaaa of notes.
func modalApp(t *testing.T) *tabApp {
	t.Helper()
	stored := &surfaceHost{}
	stored.installed = modalDocument
	stored.projects = []map[string]any{storedProject(map[string]any{"id": "tab-aaaaaa", "plugin": "notes", "title": "a", "role": nil, "params": map[string]any{"url": "https://a.test/"}})}
	f := newTabApp(t, stored, modalDocument)
	f.command("core.project.activate", map[string]string{"id": "prj-a"})
	return f
}

// run runs the command as the endpoint runs it for the caller and returns its result and the message of its error.
func (f *tabApp) run(caller any, name string, params any) (any, string) {
	f.t.Helper()
	id := f.id.Add(1)
	f.app.Emit(f.window, "exposure-request", map[string]any{"id": id, "method": "command.run", "params": map[string]any{"caller": caller, "name": name, "params": params}})
	f.settle()
	select {
	case reply := <-f.replies:
		if failure, ok := reply["error"].(map[string]any); ok {
			message, _ := failure["message"].(string)
			return nil, message
		}
		return reply["result"], ""
	default:
		f.t.Fatalf("%s %v has no reply", name, params)
		return nil, ""
	}
}

// sameJSON tells whether two JSON texts hold equal values, whatever the order of their members.
func sameJSON(t *testing.T, a, b string) bool {
	t.Helper()
	var left, right any
	if err := json.Unmarshal([]byte(a), &left); err != nil {
		t.Fatal(err)
	}
	if err := json.Unmarshal([]byte(b), &right); err != nil {
		t.Fatal(err)
	}
	return reflect.DeepEqual(left, right)
}

// outside is the caller of a process outside every surface.
var outside = map[string]string{"kind": "outside"}

// statusOf reads the status name as JSON text.
func (f *tabApp) statusOf(name string) string {
	f.t.Helper()
	text, _ := json.Marshal(f.ask("status.get", map[string]any{"name": name})["result"])
	return string(text)
}

// modals reads core.modals.
func (f *tabApp) modals() []map[string]any {
	f.t.Helper()
	var list []map[string]any
	if err := json.Unmarshal([]byte(f.statusOf("core.modals")), &list); err != nil {
		f.t.Fatal(err)
	}
	return list
}

// openModal opens notes with the url as a modal for the caller and returns the surface id of the modal.
func (f *tabApp) openModal(caller any, url string, place map[string]any) string {
	f.t.Helper()
	params := map[string]any{"card": "main", "plugin": "notes", "params": map[string]any{"url": url}, "presentation": "modal"}
	for key, value := range place {
		params[key] = value
	}
	result, failure := f.run(caller, "core.layout.open", params)
	if failure != "" {
		f.t.Fatalf("the modal open failed: %s", failure)
	}
	answer := result.(map[string]any)
	if answer["card"] != nil {
		f.t.Fatalf("the modal open answered the card %v", answer["card"])
	}
	return answer["tab"].(string)
}

// viewCall delivers the view call of the surface of notes and returns its reply.
func (f *tabApp) viewCall(surface string, id int, command string, params any) map[string]any {
	f.t.Helper()
	f.app.Emit(f.window, "view-call", map[string]any{"surface": surface, "plugin": "notes", "generation": 1, "id": id, "command": command, "params": params})
	f.settle()
	for _, reply := range f.stored.replies {
		if reply["surface"] == surface && reply["id"] == float64(id) {
			return reply
		}
	}
	return nil
}

// The view of a tab starts with the icon of its plugin, which the head of a layer draws, and a modal, which is a dialog surface, starts
// with the icon null (docs/spec/native-surfaces.md#view-surfaces).
func TestATabViewStartsWithTheIconOfItsPluginAndAModalWithNone(t *testing.T) {
	f := modalApp(t)
	id := f.openModal(map[string]string{"kind": "surface", "surface": "tab-aaaaaa"}, "https://sign.test/a", nil)
	surfaces := f.stored.lastSurfaces(t)
	tab := surfaces["tab-aaaaaa"]
	if tab == nil {
		t.Fatalf("the tab tab-aaaaaa is not placed: %v", surfaces)
	}
	if icon := tab["start"].(map[string]any)["icon"]; icon != `<path d="M1 1h14"/>` {
		t.Fatalf("the tab view starts with the icon %#v", icon)
	}
	if icon, held := surfaces[id]["start"].(map[string]any)["icon"]; !held || icon != nil {
		t.Fatalf("the modal starts with the icon %#v, held %v", icon, held)
	}
}

// contract: surfaces.dialog-row
func TestAModalOpensAsADialogSurfaceWithTheStartValuesOfATab(t *testing.T) {
	f := modalApp(t)
	id := f.openModal(map[string]string{"kind": "surface", "surface": "tab-aaaaaa"}, "https://sign.test/a", nil)
	if !strings.HasPrefix(id, "dialog/") || !strings.HasSuffix(id, "/notes/@modal-1") {
		t.Fatalf("the modal has the id %s", id)
	}
	placed := f.stored.lastSurfaces(t)[id]
	if placed == nil || placed["visible"] != true {
		t.Fatalf("the modal is not placed visible: %v", placed)
	}
	start := placed["start"].(map[string]any)
	dialog, _ := json.Marshal(start["dialog"])
	params, _ := json.Marshal(start["params"])
	composition, _ := json.Marshal(placed["composition"])
	if string(dialog) != `{"name":"@modal","opener":"tab-aaaaaa"}` || string(params) != `{"url":"https://sign.test/a"}` {
		t.Fatalf("the modal starts with the dialog %s and the params %s", dialog, params)
	}
	if want := `{"kind":"view","page":"ui/index.html","regions":[{"input":"native","kind":"document","name":"page"}]}`; string(composition) != want {
		t.Fatalf("the modal has the composition %s, want %s", composition, want)
	}
	if got, want := f.statusOf("core.modal"), fmt.Sprintf(`{"id":%q,"mode":"dialog","document":null,"plugin":"notes"}`, id); !sameJSON(t, got, want) {
		t.Fatalf("core.modal is %s, want %s", got, want)
	}
	var surfaces []map[string]any
	if err := json.Unmarshal([]byte(f.statusOf("core.surfaces")), &surfaces); err != nil {
		t.Fatal(err)
	}
	listed := false
	for _, entry := range surfaces {
		dialog, _ := json.Marshal(entry["dialog"])
		listed = listed || entry["surface"] == id && entry["kind"] == "modal" && entry["sidebar"] == nil &&
			sameJSON(t, string(dialog), `{"name":"@modal","opener":"tab-aaaaaa"}`)
	}
	if !listed {
		t.Fatalf("core.surfaces does not list the modal: %s", f.statusOf("core.surfaces"))
	}
	want := fmt.Sprintf(`[{"tab":%q,"plugin":"notes","params":{"url":"https://sign.test/a"},"title":null,"place":{"card":"main","side":null,"neighbour":false},"opener":"tab-aaaaaa","shown":true}]`, id)
	if got := f.statusOf("core.modals"); !sameJSON(t, got, want) {
		t.Fatalf("core.modals is %s, want %s", got, want)
	}
	// A caller that is no surface opens a modal whose opener is core.
	if second := f.openModal(outside, "https://sign.test/b", nil); f.modals()[1]["opener"] != "core" || f.modals()[1]["tab"] != second {
		t.Fatalf("the second modal is %v", f.modals())
	}
}

func TestTheOpenOfAModalRefusesWhatItDoesNotTake(t *testing.T) {
	f := modalApp(t)
	cases := []struct {
		params map[string]any
		want   string
	}{
		{map[string]any{"card": "main", "plugin": "plain", "params": map[string]any{"url": "https://a.test/"}, "presentation": "modal"}, "plugin plain does not declare the presentation modal"},
		{map[string]any{"card": "main", "path": "a.html", "presentation": "modal"}, "core.layout.open takes path only for a tab"},
		{map[string]any{"card": "main", "plugin": "notes", "params": map[string]any{"url": "https://a.test/"}, "neighbour": true}, "neighbour needs a side"},
		{map[string]any{"card": "main", "plugin": "notes", "params": map[string]any{"path": "x"}, "presentation": "modal"}, "params do not match notes surface.params"},
		{map[string]any{"card": "card-none", "plugin": "notes", "params": map[string]any{"url": "https://a.test/"}, "presentation": "modal"}, "card card-none is not in the layout of window"},
	}
	for _, c := range cases {
		if _, failure := f.run(outside, "core.layout.open", c.params); !strings.Contains(failure, c.want) {
			t.Fatalf("core.layout.open %v failed with %q, want %q", c.params, failure, c.want)
		}
	}
	if len(f.modals()) != 0 {
		t.Fatalf("a refused open added a modal: %v", f.modals())
	}
}

func TestModalsWaitInTheOrderOfTheirOpensAndAnEqualOpenAnswersTheSameModal(t *testing.T) {
	f := modalApp(t)
	first := f.openModal(outside, "https://sign.test/a", nil)
	if again := f.openModal(outside, "https://sign.test/a", nil); again != first {
		t.Fatalf("an equal open answered %s, not %s", again, first)
	}
	second := f.openModal(outside, "https://sign.test/b", map[string]any{"side": "bottom", "neighbour": true})
	modals := f.modals()
	if len(modals) != 2 || modals[0]["tab"] != first || modals[0]["shown"] != true || modals[1]["tab"] != second || modals[1]["shown"] != false {
		t.Fatalf("core.modals is %v", modals)
	}
	if place, _ := json.Marshal(modals[1]["place"]); !sameJSON(t, string(place), `{"card":"main","side":"bottom","neighbour":true}`) {
		t.Fatalf("the place of the second modal is %s", place)
	}
	if again := f.openModal(outside, "https://sign.test/b", nil); again != second {
		t.Fatalf("an equal open of a waiting modal answered %s, not %s", again, second)
	}
	if _, placed := f.stored.lastSurfaces(t)[second]; placed {
		t.Fatal("a waiting modal is placed")
	}
	// The shown modal holds the window: a dialog of a view is refused beside it.
	if reply := f.viewCall("tab-aaaaaa", 7, "runtime.dialog.open", map[string]any{"name": "edit"}); reply == nil || errorOf(reply) != "view call runtime.dialog.open: the window shows the dialog @modal of notes" {
		t.Fatalf("a dialog open beside the modal replied %v", reply)
	}
	if result, failure := f.run(outside, "core.modal.close", map[string]any{"tab": first}); failure != "" || fmt.Sprint(result) != "map[closed:true]" {
		t.Fatalf("the close answered %v %s", result, failure)
	}
	if result, failure := f.run(outside, "core.modal.close", map[string]any{"tab": first}); failure != "" || fmt.Sprint(result) != "map[closed:true]" {
		t.Fatalf("the close of an ended modal answered %v %s", result, failure)
	}
	if _, failure := f.run(outside, "core.modal.close", map[string]any{"tab": "dialog/x/notes/@modal-9"}); !strings.HasPrefix(failure, "tab dialog/x/notes/@modal-9 is no modal of window ") {
		t.Fatalf("the close of an unknown modal failed with %q", failure)
	}
	modals = f.modals()
	if len(modals) != 1 || modals[0]["tab"] != second || modals[0]["shown"] != true {
		t.Fatalf("the waiting modal is not shown after the close: %v", modals)
	}
	if placed := f.stored.lastSurfaces(t)[second]; placed == nil || placed["visible"] != true {
		t.Fatalf("the next modal is not placed: %v", placed)
	}
	if _, placed := f.stored.lastSurfaces(t)[first]; placed {
		t.Fatal("the closed modal is still placed")
	}
}

func TestTheViewOfAModalIsServedTheCallsOfATabButTabParams(t *testing.T) {
	f := modalApp(t)
	id := f.openModal(outside, "https://sign.test/a", nil)
	if reply := f.viewCall(id, 5, "tab.title", "Sign in"); reply == nil || reply["error"] != nil {
		t.Fatalf("tab.title replied %v", reply)
	}
	if f.modals()[0]["title"] != "Sign in" {
		t.Fatalf("core.modals has the title %v", f.modals()[0]["title"])
	}
	if reply := f.viewCall(id, 6, "tab.params", map[string]any{"params": map[string]any{"url": "x"}}); reply == nil || errorOf(reply) != "view call tab.params is served to a tab only" {
		t.Fatalf("tab.params replied %v", reply)
	}
	if reply := f.viewCall(id, 7, "tab.footer", "x"); reply == nil || reply["error"] != nil {
		t.Fatalf("tab.footer replied %v", reply)
	}
	if reply := f.viewCall(id, 8, "tab.state.read", nil); reply == nil || reply["error"] != nil || reply["result"] != nil {
		t.Fatalf("the first tab.state.read replied %v", reply)
	}
	if reply := f.viewCall(id, 9, "tab.state.write", map[string]any{"url": "https://sign.test/b"}); reply == nil || reply["error"] != nil {
		t.Fatalf("tab.state.write replied %v", reply)
	}
	if reply := f.viewCall(id, 10, "tab.state.read", nil); reply == nil || fmt.Sprint(reply["result"]) != "map[url:https://sign.test/b]" {
		t.Fatalf("tab.state.read after the write replied %v", reply)
	}
	if reply := f.viewCall(id, 11, "composition.declaration", nil); reply == nil || !strings.Contains(fmt.Sprint(reply["result"]), "name:page") {
		t.Fatalf("composition.declaration replied %v", reply)
	}
	// The view of the modal closes it; the result is ignored.
	if reply := f.viewCall(id, 12, "runtime.dialog.close", map[string]any{"result": 1}); reply == nil || reply["error"] != nil {
		t.Fatalf("runtime.dialog.close replied %v", reply)
	}
	if len(f.modals()) != 0 || f.statusOf("core.modal") != "null" {
		t.Fatalf("the modal stays after the close of its view: %v %s", f.modals(), f.statusOf("core.modal"))
	}
}

func TestAPlacedModalBecomesATabAtItsPlaceWithItsLastState(t *testing.T) {
	f := modalApp(t)
	right := map[string]any{"side": "right", "neighbour": true}
	id := f.openModal(outside, "https://sign.test/a", right)
	f.viewCall(id, 5, "tab.state.write", map[string]any{"url": "https://sign.test/done"})
	result, failure := f.run(outside, "core.modal.place", map[string]any{"tab": id})
	if failure != "" {
		t.Fatalf("the place failed: %s", failure)
	}
	placed := result.(map[string]any)
	card, tab := placed["card"].(string), placed["tab"].(string)
	if card == "main" || !strings.HasPrefix(tab, "tab-") {
		t.Fatalf("the place answered %v, want a new card right of main", placed)
	}
	if len(f.modals()) != 0 {
		t.Fatalf("the placed modal stays: %v", f.modals())
	}
	if !strings.Contains(f.statusOf("core.grid"), `"url":"https://sign.test/a"`) {
		t.Fatalf("the new tab has not the params of the modal: %s", f.statusOf("core.grid"))
	}
	if reply := f.viewCall(tab, 6, "tab.state.read", nil); reply == nil || fmt.Sprint(reply["result"]) != "map[url:https://sign.test/done]" {
		t.Fatalf("the new tab reads the state %v", reply)
	}
	// A second modal placed toward the same side joins the card that the first made.
	again := f.openModal(outside, "https://sign.test/b", right)
	result, failure = f.run(outside, "core.modal.place", map[string]any{"tab": again})
	if failure != "" || result.(map[string]any)["card"] != card {
		t.Fatalf("the second place answered %v %s, want the card %s", result, failure, card)
	}
	// A place in a named card without a side joins that card.
	third := f.openModal(outside, "https://sign.test/c", nil)
	result, failure = f.run(outside, "core.modal.place", map[string]any{"tab": third, "card": "main"})
	if failure != "" || result.(map[string]any)["card"] != "main" {
		t.Fatalf("the place in main answered %v %s", result, failure)
	}
	if _, failure := f.run(outside, "core.modal.place", map[string]any{"tab": third}); !strings.HasPrefix(failure, "tab "+third+" is no modal of window ") {
		t.Fatalf("the place of an ended modal failed with %q", failure)
	}
}

func TestAnOpenWithNeighbourJoinsTheNeighbourInsteadOfSplittingAgain(t *testing.T) {
	f := modalApp(t)
	open := func(url string) string {
		t.Helper()
		result, failure := f.run(outside, "core.layout.open", map[string]any{"card": "main", "plugin": "notes", "params": map[string]any{"url": url}, "side": "right", "neighbour": true})
		if failure != "" {
			t.Fatalf("the open failed: %s", failure)
		}
		return result.(map[string]any)["card"].(string)
	}
	first := open("https://a.test/1")
	if first == "main" {
		t.Fatal("the first open did not split main")
	}
	if second := open("https://a.test/2"); second != first {
		t.Fatalf("the second open went to %s, not the neighbour %s", second, first)
	}
}

// A modal is in no card, so its view reads the frame factor of the text size, as a section does (docs/spec/text-size.md).
func TestTheViewOfAModalReadsTheFrameTextSize(t *testing.T) {
	f := modalApp(t)
	id := f.openModal(outside, "https://sign.test/a", nil)
	if reply := f.viewCall(id, 5, "runtime.textSize.read", nil); reply == nil || reply["error"] != nil || reply["result"] != float64(1) {
		t.Fatalf("runtime.textSize.read of the modal replied %v", reply)
	}
}

// The controls of the frame of a modal are elements of the window (docs/spec/plugins.md#presentations): the view of the modal registers
// core.modal.place, core.modal.places and core.modal.close, and an element request of the window goes to that view.
func TestTheControlsOfTheFrameOfAModalAreElementsOfTheWindow(t *testing.T) {
	f := modalApp(t)
	id := f.openModal(outside, "https://sign.test/a", nil)
	f.viewCall(id, 5, "runtime.native.on", map[string]any{"name": "exposure-request"})
	for index, name := range []string{"core.modal.place", "core.modal.places", "core.modal.close"} {
		reply := f.viewCall(id, 6+index, "runtime.native.call", map[string]any{"name": "registered", "payload": map[string]any{"kind": "element", "name": name}})
		if reply == nil || reply["error"] != nil {
			t.Fatalf("the registration of %s replied %v", name, reply)
		}
	}
	// The surface of a dialog has a "/", so a request names it, as a request to a dialog does (docs/spec/exposure.md#choosing-a-surface).
	f.app.Emit(f.window, "exposure-request", map[string]any{"id": 77, "method": "element.act", "params": map[string]any{"name": "core.modal.close", "action": "click", "surface": id}})
	f.settle()
	// The host of the test answers the forward to the view with null, so a reply without an error is the answer of the view of the modal;
	// before, the workbench refused the registration and then answered that the element is behind the open dialog.
	select {
	case reply := <-f.replies:
		if reply["error"] != nil {
			t.Fatalf("the element request of the modal was refused: %v", reply["error"])
		}
	default:
		t.Fatal("the element request of the modal has no reply")
	}
	if !strings.Contains(f.statusOf("core.surfaces"), `"element core.modal.close","element core.modal.place","element core.modal.places"`) {
		t.Fatalf("core.surfaces does not list the elements of the modal: %s", f.statusOf("core.surfaces"))
	}
}

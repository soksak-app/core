//go:build windows

package windows

import (
	"encoding/json"
	"errors"
	"reflect"
	"strings"
	"testing"
)

// decoded decodes the JSON text of parameters.
func decoded(t *testing.T, parameters string) map[string]any {
	t.Helper()
	var value map[string]any
	if err := json.Unmarshal([]byte(parameters), &value); err != nil {
		t.Fatalf("the parameters %q are no JSON: %v", parameters, err)
	}
	return value
}

// received posts payload to channel and fails the test on an error.
func received(t *testing.T, channel *documentChannel, payload string) []channelEffect {
	t.Helper()
	effects, err := channel.received(payload)
	if err != nil {
		t.Fatalf("the post %s: %v", payload, err)
	}
	return effects
}

// The world of a session is made before its documents load: the binding exists only in the world, the script runs in it, and the
// frames of other processes wait until their own session made it.
// contract: platform.windows.document.script-runs-in-its-world
func TestTheScriptOfARegionRunsInItsWorld(t *testing.T) {
	calls := worldCalls(false)
	var methods []string
	for _, call := range calls {
		methods = append(methods, call.method)
	}
	if !reflect.DeepEqual(methods, []string{"Runtime.enable", "Runtime.addBinding", "Page.addScriptToEvaluateOnNewDocument",
		"Page.addScriptToEvaluateOnNewDocument", "Target.setAutoAttach"}) {
		t.Fatalf("the world calls %v", methods)
	}
	if binding := decoded(t, calls[1].parameters); !reflect.DeepEqual(binding,
		map[string]any{"name": documentBinding, "executionContextName": documentWorld}) {
		t.Fatalf("the binding %v", binding)
	}
	if script := decoded(t, calls[2].parameters); !reflect.DeepEqual(script,
		map[string]any{"source": documentScript, "worldName": documentWorld}) {
		t.Fatalf("the script %v", script)
	}
	if capture := decoded(t, calls[3].parameters); !reflect.DeepEqual(capture, map[string]any{"source": captureScript}) {
		t.Fatalf("the capture script %v", capture)
	}
	attach := decoded(t, calls[4].parameters)
	if attach["waitForDebuggerOnStart"] != true || attach["flatten"] != true ||
		!reflect.DeepEqual(attach["filter"], []any{map[string]any{"type": "iframe", "exclude": false}}) {
		t.Fatalf("the attachment %v", attach)
	}
	frame := worldCalls(true)
	if frame[len(frame)-1].method != "Runtime.runIfWaitingForDebugger" {
		t.Fatal("a frame session did not run after its world")
	}
	if !strings.Contains(documentScript, "globalThis.soksakDocument") || strings.Contains(documentScript, "chrome.webview") {
		t.Fatal("the script does not post through the binding of its world")
	}
}

// The host runs its calls in the context of the world in the main frame, which the runtime events name and end.
// contract: platform.windows.document.script-runs-in-its-world
func TestTheCallsOfTheHostRunInTheWorldOfTheMainFrame(t *testing.T) {
	var world worldContext
	if err := world.frameTree(`{"frameTree":{"frame":{"id":"MAIN"}}}`); err != nil {
		t.Fatal(err)
	}
	created := func(id int, name, frame string) string {
		text, err := json.Marshal(map[string]any{"context": map[string]any{"id": id, "name": name,
			"auxData": map[string]any{"frameId": frame, "isDefault": name == ""}}})
		if err != nil {
			t.Fatal(err)
		}
		return string(text)
	}
	event := func(name, parameters string) {
		t.Helper()
		if err := world.event(name, parameters); err != nil {
			t.Fatalf("%s: %v", name, err)
		}
	}
	event("Runtime.executionContextCreated", created(1, "", "MAIN"))
	if _, ok := world.context(); ok {
		t.Fatal("the page world was taken")
	}
	event("Runtime.executionContextCreated", created(2, documentWorld, "CHILD"))
	if _, ok := world.context(); ok {
		t.Fatal("a child frame was taken")
	}
	event("Runtime.executionContextCreated", created(3, documentWorld, "MAIN"))
	if context, ok := world.context(); !ok || context != 3 {
		t.Fatalf("the context %d %v", context, ok)
	}
	event("Runtime.executionContextDestroyed", `{"executionContextId":2}`)
	if context, ok := world.context(); !ok || context != 3 {
		t.Fatal("the end of another context ended the world")
	}
	event("Runtime.executionContextDestroyed", `{"executionContextId":3}`)
	if _, ok := world.context(); ok {
		t.Fatal("a destroyed context stayed")
	}
	event("Runtime.executionContextCreated", created(4, documentWorld, "MAIN"))
	event("Runtime.executionContextsCleared", `{}`)
	if _, ok := world.context(); ok {
		t.Fatal("cleared contexts stayed")
	}
	if parameters := decoded(t, evaluation(channelCall{snapshot: 5}, 4)); !reflect.DeepEqual(parameters,
		map[string]any{"expression": "soksakSnapshot(5)", "contextId": 4.0, "returnByValue": true}) {
		t.Fatalf("the evaluation %v", parameters)
	}
	if expression := (channelCall{stream: "elements", on: true}).expression(); expression != `soksakStream("elements", true)` {
		t.Fatalf("the stream call %s", expression)
	}
	if text, err := evaluatedText(`{"result":{"type":"string","value":"{\"a\":1}"}}`); err != nil || text != `{"a":1}` {
		t.Fatalf("the value %q %v", text, err)
	}
	if _, err := evaluatedText(`{"result":{},"exceptionDetails":{"text":"Uncaught","exception":{"description":"Error: x"}}}`); err == nil ||
		err.Error() != "Error: x" {
		t.Fatalf("the exception %v", err)
	}
	if _, err := evaluatedText(`{"result":{"type":"undefined"}}`); err == nil {
		t.Fatal("a result without text was a text")
	}
}

// The script reports the scroll position, the link under the pointer, the form flag of each frame and the click of the region.
// contract: platform.windows.document.script-runs-in-its-world
func TestTheScriptReportsScrollLinkFormAndClick(t *testing.T) {
	var channel documentChannel
	if effects := received(t, &channel, `{"kind":"scroll","x":0,"y":120.5}`); !reflect.DeepEqual(effects,
		[]channelEffect{{kind: effectScroll, x: 0, y: 120.5}}) {
		t.Fatalf("the scroll %v", effects)
	}
	if effects := received(t, &channel, `{"kind":"page","link":"https://example.com/a"}`); !reflect.DeepEqual(effects,
		[]channelEffect{{kind: effectLink, text: "https://example.com/a"}}) {
		t.Fatalf("the link %v", effects)
	}
	if effects := received(t, &channel, `{"kind":"click"}`); !reflect.DeepEqual(effects,
		[]channelEffect{{kind: effectEvent, text: `{"type":"click"}`}}) {
		t.Fatalf("the click %v", effects)
	}
	if channel.edited() {
		t.Fatal("a new channel is edited")
	}
	received(t, &channel, `{"kind":"form","frame":"a","edited":true}`)
	received(t, &channel, `{"kind":"form","frame":"b","edited":true}`)
	received(t, &channel, `{"kind":"form","frame":"a","edited":false}`)
	if !channel.edited() {
		t.Fatal("the flag of frame b was cleared")
	}
	channel.committed()
	if channel.edited() {
		t.Fatal("a new document kept a form flag")
	}
	for _, refused := range []string{`{"kind":"form","frame":"a"}`, `{"kind":"other"}`, "not json"} {
		if _, err := channel.received(refused); err == nil {
			t.Fatalf("the post %s was taken", refused)
		}
	}

	state := newDocumentState()
	if !state.scrolled(0, 120.5) || state.scrolled(0, 120.5) {
		t.Fatal("the scroll position changed wrongly")
	}
	if !state.pointed("https://example.com/a") || state.pointed("https://example.com/a") {
		t.Fatal("the link changed wrongly")
	}
	decoded := stateOf(t, state)
	if !reflect.DeepEqual(decoded["scroll"], map[string]any{"x": 0.0, "y": 120.5}) || decoded["link"] != "https://example.com/a" {
		t.Fatalf("the state %v", decoded)
	}
}

// A region answers the query of the memory saver with whether its web view plays audible sound, whether a frame captures the camera or
// the microphone, which the capture script of the page world reports to the script of the world, and whether a frame holds a form flag;
// a new document clears the capture and the form flags.
// contract: platform.windows.document.query-answers-media-capture-and-form
func TestARegionAnswersItsMediaCaptureAndForm(t *testing.T) {
	var channel documentChannel
	if reply := queryReply(false, &channel); reply != `{"media":false,"capture":false,"form":false}` {
		t.Fatalf("the first reply %s", reply)
	}
	if effects := received(t, &channel, `{"kind":"capture","frame":"a","capture":true}`); len(effects) != 0 {
		t.Fatalf("a capture flag had effects %v", effects)
	}
	received(t, &channel, `{"kind":"capture","frame":"b","capture":true}`)
	received(t, &channel, `{"kind":"capture","frame":"a","capture":false}`)
	received(t, &channel, `{"kind":"form","frame":"c","edited":true}`)
	if reply := queryReply(true, &channel); reply != `{"media":true,"capture":true,"form":true}` {
		t.Fatalf("the reply %s", reply)
	}
	channel.committed()
	if reply := queryReply(false, &channel); reply != `{"media":false,"capture":false,"form":false}` {
		t.Fatalf("a new document kept a flag: %s", reply)
	}
	if _, err := channel.received(`{"kind":"capture","frame":"a"}`); err == nil {
		t.Fatal("a capture post without its flag was taken")
	}
	if !strings.Contains(captureScript, "getUserMedia") || !strings.Contains(captureScript, "soksak-capture-on") ||
		!strings.Contains(documentScript, "soksak-capture-on") || !strings.Contains(documentScript, "kind: 'capture'") {
		t.Fatal("the capture scripts do not report the capture")
	}
}

// The box query runs the box script of Linux in the world of the main frame with the selector and the properties as JSON literals, and
// a region shows a page only after its main frame committed a document.
// contract: platform.windows.document.boxes-run-in-its-world
func TestTheBoxQueryRunsInTheWorldOfTheMainFrame(t *testing.T) {
	parameters := decoded(t, boxesEvaluation(`a[href="x"]`, `["color"]`, 7))
	if parameters["contextId"] != 7.0 || parameters["returnByValue"] != true {
		t.Fatalf("the parameters %v", parameters)
	}
	expression, _ := parameters["expression"].(string)
	if !strings.Contains(expression, `const selector = "a[href=\"x\"]";`) || !strings.Contains(expression, `const properties = "[\"color\"]";`) ||
		!strings.Contains(expression, boxesScript) {
		t.Fatalf("the expression %s", expression)
	}
	if !strings.Contains(boxesScript, "querySelectorAll(selector)") || !strings.Contains(boxesScript, "unknown style property") {
		t.Fatal("the box script is not the script of Linux")
	}
	var channel documentChannel
	if channel.shown() {
		t.Fatal("a new region shows a page")
	}
	channel.committed()
	if !channel.shown() {
		t.Fatal("a committed document shows no page")
	}
}

// A plugin document posts its plain JSON messages and the reasons of the others; the host posts only to a plugin document of the plugin
// of its region.
// contract: platform.windows.document.script-runs-in-its-world
func TestTheMessagesOfAPluginDocumentPassThroughTheWorld(t *testing.T) {
	var channel documentChannel
	if effects := received(t, &channel, `{"kind":"message","message":"{\"b\":1,\"a\":[true]}"}`); !reflect.DeepEqual(effects,
		[]channelEffect{{kind: effectMessage, text: `{"message":{"b":1,"a":[true]}}`}}) {
		t.Fatalf("the message %v", effects)
	}
	if effects := received(t, &channel, `{"kind":"message","error":"the message holds a cycle, which is not JSON"}`); !reflect.DeepEqual(
		effects, []channelEffect{{kind: effectMessage, text: `{"error":"the message holds a cycle, which is not JSON"}`}}) {
		t.Fatalf("the refusal %v", effects)
	}
	for address, plugin := range map[string]bool{"soksak://notes/index.html": true, "SOKSAK://notes": true,
		"soksak://other/index.html": false, "https://notes/index.html": false} {
		if pluginDocument(address, "notes") != plugin {
			t.Fatalf("the address %s", address)
		}
	}
	if pluginDocument("soksak://notes/", "") {
		t.Fatal("a region without plugin has a plugin document")
	}
	if script, err := postScript(`{"a":"</script>"}`); err != nil ||
		script != `window.postMessage(JSON.parse("{\"a\":\"</script>\"}"), location.origin);` {
		t.Fatalf("the post script %s %v", script, err)
	}
	if _, err := postScript("{"); err == nil {
		t.Fatal("a value that is not JSON was posted")
	}
}

// The streams follow the page channel of Linux: the switch, one snapshot per acknowledgement, and the reset of a new document.
// contract: platform.windows.document.streams-follow-the-page-channel
func TestTheStreamsFollowThePageChannelOfLinux(t *testing.T) {
	var channel documentChannel
	expect := func(what string, effects, expected []channelEffect) {
		t.Helper()
		if len(effects) == 0 && len(expected) == 0 {
			return
		}
		if !reflect.DeepEqual(effects, expected) {
			t.Fatalf("%s: %v, expected %v", what, effects, expected)
		}
	}
	evaluate := func(call channelCall) channelEffect { return channelEffect{kind: effectEvaluate, call: call} }
	stream := func(name, message string) channelEffect {
		return channelEffect{kind: effectStream, name: name, text: message}
	}
	if _, known := channel.switchStream("other", true); known {
		t.Fatal("another stream switched")
	}
	switched := func(stream string, on bool) []channelEffect {
		t.Helper()
		effects, known := channel.switchStream(stream, on)
		if !known {
			t.Fatalf("the stream %s is unknown", stream)
		}
		return effects
	}
	effects := switched("elements", true)
	expect("a switch before the script was ready", effects, nil)
	expect("ready", received(t, &channel, `{"kind":"page","ready":true}`),
		[]channelEffect{evaluate(channelCall{stream: "elements", on: true}), evaluate(channelCall{stream: "requests"})})
	expect("changed", received(t, &channel, `{"kind":"page","changed":true}`), []channelEffect{evaluate(channelCall{snapshot: 1})})
	expect("a change while a snapshot is taken", received(t, &channel, `{"kind":"page","changed":true}`), nil)
	taken, err := channel.snapshotTaken(1, `{"type":"snapshot","seq":1}`, nil)
	if err != nil {
		t.Fatal(err)
	}
	expect("the snapshot", taken, []channelEffect{stream("elements", `{"type":"snapshot","seq":1}`)})
	for _, seq := range []uint64{2, 0} {
		if _, err := channel.acknowledge(seq); err == nil {
			t.Fatalf("the unsent seq %d was taken", seq)
		}
	}
	acknowledged, err := channel.acknowledge(1)
	if err != nil {
		t.Fatal(err)
	}
	expect("the acknowledgement", acknowledged, []channelEffect{evaluate(channelCall{snapshot: 2})})
	expect("the request stream while off", received(t, &channel, `{"kind":"page","requests":"{}"}`), nil)
	effects = switched("requests", true)
	expect("requests on", effects, []channelEffect{evaluate(channelCall{stream: "requests", on: true})})
	effects = switched("requests", true)
	expect("requests on again", effects, nil)
	expect("entries", received(t, &channel, `{"kind":"page","requests":"{\"type\":\"entries\"}"}`),
		[]channelEffect{stream("requests", `{"type":"entries"}`)})
	expect("a new document", channel.committed(),
		[]channelEffect{stream("elements", `{"type":"reset"}`), stream("requests", `{"type":"reset"}`)})
	taken, err = channel.snapshotTaken(2, "{}", nil)
	if err != nil {
		t.Fatal(err)
	}
	expect("a snapshot of the replaced document", taken, nil)
	effects = switched("elements", false)
	expect("elements off", effects, nil)
	if _, err := channel.snapshotTaken(3, "", errors.New("boom")); err != nil {
		t.Fatal("a dropped snapshot reported its failure")
	}
}

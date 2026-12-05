package host

import (
	"encoding/json"
	"fmt"
	"reflect"
	"testing"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// contract: window.facts.modal-order-is-above-every-webview
func TestModalOrderIsAboveEveryNativeSurfaceAndWebview(t *testing.T) {
	// Two native surfaces have the orders 0 and 1, and five web views have the orders 0 to 4.
	if order := modalOrder(2, 5); order != 7 {
		t.Fatalf("modal order %d, want 7", order)
	}
}

// contract: window.facts.modal-order-is-above-every-webview
func TestModalOrderIsAboveTheFirstWebviewWithoutNativeSurfaces(t *testing.T) {
	// Without native surfaces, a document region at web view index 0 has order 0, so the modal must have an order above 0.
	for webviews := 1; webviews <= 5; webviews++ {
		for index := 0; index < webviews; index++ {
			if order := modalOrder(0, webviews); order <= index {
				t.Fatalf("modal order %d with no native surface and %d web views, want above the web view index %d", order, webviews, index)
			}
		}
	}
}

// contract: window.facts.document-reports-its-blur
func TestWindowDocumentReportsItsNativeBlur(t *testing.T) {
	key := DocumentKey{Surface: "tab-a", Name: "page"}
	process := 0
	if entry, err := windowDocument(key, 2, windowWebviewFacts{View: 7, Process: &process, Blurred: true}); err != nil || !entry.Blurred {
		t.Fatalf("document entry %#v (%v) of a blurred web view, want blurred true", entry, err)
	}
	if entry, err := windowDocument(key, 2, windowWebviewFacts{View: 7, Process: &process}); err != nil || entry.Blurred {
		t.Fatalf("document entry %#v (%v) of a web view without a filter, want blurred false", entry, err)
	}
}

// contract: window.facts.webview-process
func TestWindowDocumentReportsTheProcessOfItsWebview(t *testing.T) {
	key := DocumentKey{Surface: "tab-a", Name: "page"}
	process := 902
	if entry, err := windowDocument(key, 2, windowWebviewFacts{View: 7, Process: &process}); err != nil || entry.Process != 902 {
		t.Fatalf("document entry %#v (%v) of a web view of the process 902", entry, err)
	}
	if entry, err := windowDocument(key, 2, windowWebviewFacts{View: 7}); err == nil || err.Error() != "webview facts missing process" {
		t.Fatalf("document entry %#v of a web view without a process fails with %v, want webview facts missing process", entry, err)
	}
}

// contract: window.facts.webview-process
func TestWindowFactsWithoutAPageProcessAreRefused(t *testing.T) {
	s := &Surfaces{host: &Host{quit: &Quit{}}}
	text := `{"nativeSurfaces":[],"webviews":[],"activationObservation":{"registered":false,"count":"0"}}`
	if _, err := s.windowStatusFromFacts(text, true, nil, nil, nil); err == nil || err.Error() != "window facts missing pageProcess" {
		t.Fatalf("window facts without pageProcess fail with %v, want window facts missing pageProcess", err)
	}
}

// pageFactsPlatform answers the window facts with the WebContent process of a main page.
type pageFactsPlatform struct {
	elementPlatform
	process int
}

func (p *pageFactsPlatform) WindowFactsBegin(platform.Window) (platform.WindowFactsRead, error) {
	return platform.WindowFactsRead{}, nil
}

func (p *pageFactsPlatform) WindowFactsFinish(platform.WindowFactsRead) (string, error) {
	return fmt.Sprintf(`{"pageProcess":%d,"nativeSurfaces":[],"webviews":[],"activationObservation":{"registered":false,"count":"0"}}`, p.process), nil
}

// A window without a main page has no page process, so host.window reports null and the sampler reads no page. A window
// with a main page reports 0 until its WebContent process starts.
// contract: window.page-process.null-without-a-main-page
func TestWindowReportsNoPageProcessWithoutAMainPage(t *testing.T) {
	savedFramework, savedSystem := framework, system
	t.Cleanup(func() { framework, system = savedFramework, savedSystem })
	window := &elementWindow{}
	window.native = platform.Window(1)
	surfaces := &Surfaces{host: &Host{quit: &Quit{}}, window: window, images: NewImages(), documents: NewDocuments(), invoke: func(task func()) { task() }}
	for _, c := range []struct {
		name      string
		framework Framework
		process   int
		want      string
		page      *int
	}{
		{name: "no main page", framework: pagelessFramework{window: window}, want: "null"},
		{name: "a main page before its process starts", framework: stepFramework{}, want: "0", page: new(int)},
		{name: "a main page", framework: stepFramework{}, process: 501, want: "501", page: func() *int { process := 501; return &process }()},
	} {
		t.Run(c.name, func(t *testing.T) {
			framework, system = c.framework, &pageFactsPlatform{process: c.process}
			state, err := surfaces.windowState()
			if err != nil {
				t.Fatal(err)
			}
			text, err := json.Marshal(state)
			if err != nil {
				t.Fatal(err)
			}
			var status map[string]json.RawMessage
			if err := json.Unmarshal(text, &status); err != nil {
				t.Fatal(err)
			}
			if got := string(status["pageProcess"]); got != c.want {
				t.Fatalf("host.window pageProcess is %s, want %s", got, c.want)
			}
			processes, err := surfaces.performanceProcesses()
			if err != nil {
				t.Fatal(err)
			}
			if !reflect.DeepEqual(processes.Page, c.page) {
				t.Fatalf("the sampler reads the page %v, want %v", processes.Page, c.page)
			}
		})
	}
	declared := hostStatus["host.window"].Schema["properties"].(map[string]any)["pageProcess"].(map[string]any)
	if !reflect.DeepEqual(declared["type"], []any{"integer", "null"}) {
		t.Fatalf("host.window declares pageProcess as %v", declared)
	}
}

// contract: exposure.window.frame-counters-are-null
func TestWindowFrameCountersAreNullBecauseWebKitDrawsTheWorkbench(t *testing.T) {
	text, err := json.Marshal(WindowStatus{})
	if err != nil {
		t.Fatal(err)
	}
	var status map[string]any
	if err := json.Unmarshal(text, &status); err != nil {
		t.Fatal(err)
	}
	properties := hostStatus["host.window"].Schema["properties"].(map[string]any)
	for name, schema := range map[string]any{
		"frames": []any{"integer", "null"}, "commandBuffers": []any{"integer", "null"}, "settled": []any{"boolean", "null"},
	} {
		if got, ok := status[name]; !ok || got != nil {
			t.Fatalf("host.window %s is %v (present %t), want null", name, got, ok)
		}
		declared, _ := properties[name].(map[string]any)
		if !reflect.DeepEqual(declared["type"], schema) {
			t.Fatalf("host.window declares %s as %v, want the type %v", name, declared, schema)
		}
	}
	regions := properties["regions"].(map[string]any)["items"].(map[string]any)["properties"].(map[string]any)
	if declared, _ := regions["presentedFrames"].(map[string]any); declared["type"] != "integer" {
		t.Fatalf("host.window declares the region member presentedFrames as %v, want an integer", declared)
	}
}

// The main web view of a Linux window lies below the menu bar of the window, so the host adds its place in the window facts to
// the document origin that the main page answers, and a press at the rectangle in window coordinates hits the element.
// contract: exposure.element-rect.main-web-view-origin
func TestElementRectAddsTheOriginOfTheMainWebview(t *testing.T) {
	facts := `{"webviews":[{"view":3,"x":40,"y":60,"width":200,"height":100,"main":false},` +
		`{"view":5,"x":0,"y":24,"width":800,"height":576,"main":true}]}`
	for _, c := range []struct{ name, reply, want string }{
		{name: "the main document",
			reply: `{"x":10,"y":20,"width":30,"height":40,"zoom":1,"role":"button","document":{"x":0,"y":0}}`,
			want:  `{"x":10,"y":20,"width":30,"height":40,"zoom":1,"role":"button","document":{"x":0,"y":24}}`},
		{name: "a native modal",
			reply: `{"x":4,"y":8,"width":30,"height":40,"zoom":1,"role":null,"document":{"x":100,"y":50}}`,
			want:  `{"x":4,"y":8,"width":30,"height":40,"zoom":1,"role":null,"document":{"x":100,"y":74}}`},
	} {
		t.Run(c.name, func(t *testing.T) {
			got, err := elementRectInWindow(json.RawMessage(c.reply), facts)
			if err != nil {
				t.Fatal(err)
			}
			var gotValue, wantValue any
			if err := json.Unmarshal(got, &gotValue); err != nil {
				t.Fatal(err)
			}
			if err := json.Unmarshal([]byte(c.want), &wantValue); err != nil {
				t.Fatal(err)
			}
			if !reflect.DeepEqual(gotValue, wantValue) {
				t.Fatalf("element.rect in the window is %s, want %s", got, c.want)
			}
		})
	}
}

// contract: exposure.element-rect.main-web-view-origin
func TestElementRectWithoutADocumentOriginOrAMainWebviewIsRefused(t *testing.T) {
	facts := `{"webviews":[{"view":5,"x":0,"y":24,"width":800,"height":576,"main":true}]}`
	for _, reply := range []string{
		`{"x":10,"y":20,"width":30,"height":40,"zoom":1,"role":"button"}`,
		`{"x":10,"y":20,"width":30,"height":40,"zoom":1,"role":"button","document":null}`,
		`{"x":10,"y":20,"width":30,"height":40,"zoom":1,"role":"button","document":{"x":0}}`,
	} {
		if got, err := elementRectInWindow(json.RawMessage(reply), facts); err == nil || err.Error() != "page element.rect has no document origin" {
			t.Fatalf("element.rect %s gives %s (%v), want page element.rect has no document origin", reply, got, err)
		}
	}
	reply := `{"x":10,"y":20,"width":30,"height":40,"zoom":1,"role":"button","document":{"x":0,"y":0}}`
	for _, facts := range []string{`{"webviews":[]}`, `{"webviews":[{"view":3,"x":0,"y":24,"width":800,"height":576,"main":false}]}`} {
		if got, err := elementRectInWindow(json.RawMessage(reply), facts); err == nil || err.Error() != "window facts list no main web view" {
			t.Fatalf("element.rect with the facts %s gives %s (%v), want window facts list no main web view", facts, got, err)
		}
	}
}

// The main page answers the rect of each item of a window snapshot in the coordinates of its own page, so the host adds the place
// of the main web view in the window facts to each item rect, and a press at an item rect in window coordinates hits the element.
// contract: exposure.snapshot.main-web-view-origin
func TestSnapshotItemsAddTheOriginOfTheMainWebview(t *testing.T) {
	facts := `{"webviews":[{"view":3,"x":40,"y":60,"width":200,"height":100,"main":false},` +
		`{"view":5,"x":0,"y":24,"width":800,"height":576,"main":true}]}`
	reply := `{"layout":null,"plugins":[],"unregistered":[],"groups":[` +
		`{"owner":"core","status":[{"name":"core.a","value":1}],"commands":[],"element":[` +
		`{"name":"core.button","items":[{"index":0,"role":"button","rect":{"x":10,"y":20,"width":30,"height":40},"inert":false}]},` +
		`{"name":"core.none","items":[]}]},` +
		`{"owner":"surface","surface":"tab-aaaaaa","error":1003,"status":[],"commands":[],"element":[]},` +
		`{"owner":"surface","surface":"tab-bbbbbb","status":[],"commands":[],"element":[` +
		`{"name":"probe.row","items":[{"index":0,"rect":{"x":300,"y":100,"width":50,"height":10}},{"index":2,"rect":{"x":300,"y":110.5,"width":50,"height":10}}]}]}]}`
	want := `{"layout":null,"plugins":[],"unregistered":[],"groups":[` +
		`{"owner":"core","status":[{"name":"core.a","value":1}],"commands":[],"element":[` +
		`{"name":"core.button","items":[{"index":0,"role":"button","rect":{"x":10,"y":44,"width":30,"height":40},"inert":false}]},` +
		`{"name":"core.none","items":[]}]},` +
		`{"owner":"surface","surface":"tab-aaaaaa","error":1003,"status":[],"commands":[],"element":[]},` +
		`{"owner":"surface","surface":"tab-bbbbbb","status":[],"commands":[],"element":[` +
		`{"name":"probe.row","items":[{"index":0,"rect":{"x":300,"y":124,"width":50,"height":10}},{"index":2,"rect":{"x":300,"y":134.5,"width":50,"height":10}}]}]}]}`
	got, err := snapshotInWindow(json.RawMessage(reply), facts)
	if err != nil {
		t.Fatal(err)
	}
	var gotValue, wantValue any
	if err := json.Unmarshal(got, &gotValue); err != nil {
		t.Fatal(err)
	}
	if err := json.Unmarshal([]byte(want), &wantValue); err != nil {
		t.Fatal(err)
	}
	if !reflect.DeepEqual(gotValue, wantValue) {
		t.Fatalf("exposure.snapshot in the window is %s, want %s", got, want)
	}
}

// contract: exposure.snapshot.main-web-view-origin
func TestSnapshotWithoutItemsAnItemRectOrAMainWebviewIsRefused(t *testing.T) {
	facts := `{"webviews":[{"view":5,"x":0,"y":24,"width":800,"height":576,"main":true}]}`
	snapshot := func(entry string) string {
		return `{"layout":null,"plugins":[],"unregistered":[],"groups":[{"owner":"core","status":[],"commands":[],"element":[` + entry + `]}]}`
	}
	for _, c := range []struct{ reply, want string }{
		{snapshot(`{"name":"core.button"}`), "page exposure.snapshot element core.button has no items"},
		{snapshot(`{"name":"core.button","items":null}`), "page exposure.snapshot element core.button has no items"},
		{snapshot(`{"name":"core.button","items":[{"index":0}]}`), "page exposure.snapshot element core.button has an item without a rect origin"},
		{snapshot(`{"name":"core.button","items":[{"index":0,"rect":null}]}`), "page exposure.snapshot element core.button has an item without a rect origin"},
		{snapshot(`{"name":"core.button","items":[{"index":0,"rect":{"x":1,"width":2,"height":3}}]}`), "page exposure.snapshot element core.button has an item without a rect origin"},
	} {
		if got, err := snapshotInWindow(json.RawMessage(c.reply), facts); err == nil || err.Error() != c.want {
			t.Fatalf("exposure.snapshot %s gives %s (%v), want %s", c.reply, got, err, c.want)
		}
	}
	reply := snapshot(`{"name":"core.button","items":[{"index":0,"rect":{"x":1,"y":2,"width":3,"height":4}}]}`)
	for _, facts := range []string{`{"webviews":[]}`, `{"webviews":[{"view":3,"x":0,"y":24,"width":800,"height":576,"main":false}]}`} {
		if got, err := snapshotInWindow(json.RawMessage(reply), facts); err == nil || err.Error() != "window facts list no main web view" {
			t.Fatalf("exposure.snapshot with the facts %s gives %s (%v), want window facts list no main web view", facts, got, err)
		}
	}
}

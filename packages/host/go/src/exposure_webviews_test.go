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

// equalJSON fails the test when the JSON texts got and want hold different values.
func equalJSON(t *testing.T, what string, got json.RawMessage, want string) {
	t.Helper()
	var gotValue, wantValue any
	if err := json.Unmarshal(got, &gotValue); err != nil {
		t.Fatal(err)
	}
	if err := json.Unmarshal([]byte(want), &wantValue); err != nil {
		t.Fatal(err)
	}
	if !reflect.DeepEqual(gotValue, wantValue) {
		t.Fatalf("%s is %s, want %s", what, got, want)
	}
}

// The main page answers the frames of the layout of a window snapshot in the coordinates of its own page, so the host adds the
// place of the main web view in the window facts to the frame of each split, card and group card of the layout, and the frames
// are in window points as the item rects are.
// contract: exposure.snapshot.layout-main-web-view-origin
func TestSnapshotLayoutFramesAddTheOriginOfTheMainWebview(t *testing.T) {
	facts := `{"webviews":[{"view":3,"x":40,"y":60,"width":200,"height":100,"main":false},` +
		`{"view":5,"x":0,"y":24,"width":800,"height":576,"main":true}]}`
	frame := func(x, y, width, height float64) string {
		return fmt.Sprintf(`{"x":%g,"y":%g,"width":%g,"height":%g}`, x, y, width, height)
	}
	// layout is a row of a content card and a group card that holds a column of two content cards, with top the top edge of the
	// row and of its cards, inner the top edge of the column and of its first card and lower the top edge of its second card.
	layout := func(top, inner, lower float64) string {
		return `{"space":"spc-aaaaaa","focused":"crd-aaaaaa","root":{"direction":"row","size":1,"frame":` + frame(4, top, 792, 500) + `,"children":[` +
			`{"card":"crd-aaaaaa","size":0.5,"frame":` + frame(4, top, 394, 500) + `,"tabs":[]},` +
			`{"card":"crd-gggggg","size":0.5,"frame":` + frame(402, top, 394, 500) + `,"leader":false,"group":{"name":"G","level":1,"leader":true,"root":` +
			`{"direction":"column","size":1,"frame":` + frame(402, inner, 394, 470) + `,"children":[` +
			`{"card":"crd-bbbbbb","size":0.5,"frame":` + frame(402, inner, 394, 233) + `,"parent":"crd-gggggg","leader":true,"tabs":[]},` +
			`{"card":"crd-cccccc","size":0.5,"frame":` + frame(402, lower, 394, 233) + `,"parent":"crd-gggggg","tabs":[]}]}}}]},` +
			`"groups":[{"card":"crd-gggggg","name":"G","level":1,"leader":true,"leading":false,"frame":` + frame(402, top, 394, 500) +
			`,"members":["crd-bbbbbb","crd-cccccc"]}]}`
	}
	snapshot := func(layout string) string {
		return `{"layout":` + layout + `,"plugins":[],"unregistered":[],"groups":[]}`
	}
	empty := `{"space":"spc-aaaaaa","focused":null,"root":null,"groups":[]}`
	for _, c := range []struct{ reply, want string }{
		{snapshot(layout(40, 70, 307.5)), snapshot(layout(64, 94, 331.5))},
		{snapshot(`null`), snapshot(`null`)},
		{snapshot(empty), snapshot(empty)},
	} {
		got, err := snapshotInWindow(json.RawMessage(c.reply), facts)
		if err != nil {
			t.Fatal(err)
		}
		equalJSON(t, "exposure.snapshot in the window", got, c.want)
	}
}

// contract: exposure.snapshot.layout-main-web-view-origin
func TestSnapshotLayoutWithoutAFrameOriginIsRefused(t *testing.T) {
	facts := `{"webviews":[{"view":5,"x":0,"y":24,"width":800,"height":576,"main":true}]}`
	snapshot := func(layout string) string {
		return `{"layout":` + layout + `,"plugins":[],"unregistered":[],"groups":[]}`
	}
	frame := `"frame":{"x":0,"y":0,"width":10,"height":10}`
	card := `{"card":"crd-aaaaaa","size":1,` + frame + `,"tabs":[]}`
	space := func(root, groups string) string {
		return `{"space":"spc-aaaaaa","focused":null,"root":` + root + `,"groups":` + groups + `}`
	}
	for _, c := range []struct{ layout, want string }{
		{`[]`, "page exposure.snapshot layout is [], not an object"},
		{`{"space":"spc-aaaaaa","focused":null,"groups":[]}`, "page exposure.snapshot layout has no root"},
		{`{"space":"spc-aaaaaa","focused":null,"root":` + card + `}`, "page exposure.snapshot layout groups is null, not an array"},
		{space(`{"card":"crd-aaaaaa","size":1,"tabs":[]}`, `[]`), "page exposure.snapshot layout has a node without a frame origin"},
		{space(`{"card":"crd-aaaaaa","size":1,"frame":{"x":0,"width":10,"height":10},"tabs":[]}`, `[]`),
			"page exposure.snapshot layout has a node without a frame origin"},
		{space(`{"direction":"row","size":1,`+frame+`}`, `[]`), "page exposure.snapshot layout has a split without children"},
		{space(`{"direction":"row","size":1,`+frame+`,"children":[`+card+`,{"card":"crd-bbbbbb","size":0.5,"tabs":[]}]}`, `[]`),
			"page exposure.snapshot layout has a node without a frame origin"},
		{space(`{"card":"crd-gggggg","size":1,`+frame+`,"leader":false,"group":{"name":"G","level":1,"leader":true,"root":null}}`, `[]`),
			"page exposure.snapshot layout has a group card without a root"},
		{space(card, `[{"card":"crd-gggggg","name":"G","members":[]}]`), "page exposure.snapshot layout has a group card without a frame origin"},
	} {
		if got, err := snapshotInWindow(json.RawMessage(snapshot(c.layout)), facts); err == nil || err.Error() != c.want {
			t.Fatalf("exposure.snapshot with the layout %s gives %s (%v), want %s", c.layout, got, err, c.want)
		}
	}
}

// The main page answers the frames of the cards of a plan of an arrangement in the coordinates of its own page, so the host adds the
// place of the main web view in the window facts to the frame of each card of the plan and of its proposal, and of each card of the
// result of an apply, as it does for the frames of the layout of a window snapshot.
// contract: exposure.layout-plan.main-web-view-origin
func TestLayoutPlanFramesAddTheOriginOfTheMainWebview(t *testing.T) {
	facts := `{"webviews":[{"view":3,"x":40,"y":60,"width":200,"height":100,"main":false},` +
		`{"view":5,"x":0,"y":24,"width":800,"height":576,"main":true}]}`
	card := func(id string, x float64, y float64) string {
		return fmt.Sprintf(`{"card":%s,"frame":{"x":%g,"y":%g,"width":100,"height":50},"tabs":[],"active":0,"group":null}`, id, x, y)
	}
	plan := func(top float64, proposal string) string {
		return `{"feasible":false,"tree":{"direction":"row","children":[{"tabs":[{"tab":"tab-aaaaaa"}]},{"tabs":[{"plugin":"probe"}]}]},` +
			`"cards":[` + card(`"crd-aaaaaa"`, 4, top) + `,` + card(`null`, 108, top+0.5) + `],` +
			`"plane":{"width":212,"height":50},"minimum":{"width":200,"height":40},"kept":[],"closed":[],"reason":"small",` +
			`"needed":{"width":404,"height":50},"proposal":` + proposal + `}`
	}
	proposal := func(top float64) string {
		return `{"tree":{"tabs":[{"tab":"tab-aaaaaa"},{"plugin":"probe"}]},"cards":[` + card(`"crd-aaaaaa"`, 4, top) + `]}`
	}
	apply := func(top float64) string {
		return `{"tree":{"tabs":[{"tab":"tab-aaaaaa"}]},"cards":[` + card(`"crd-aaaaaa"`, 4, top) + `],"kept":[],"closed":[]}`
	}
	for _, c := range []struct{ name, reply, want string }{
		{"core.layout.plan", plan(40, proposal(40)), plan(64, proposal(64))},
		{"core.layout.plan", plan(40, `null`), plan(64, `null`)},
		{"core.layout.apply", apply(40), apply(64)},
	} {
		got, err := layoutPlanInWindow(c.name, json.RawMessage(c.reply), facts)
		if err != nil {
			t.Fatal(err)
		}
		equalJSON(t, c.name+" in the window", got, c.want)
	}
}

// contract: exposure.layout-plan.main-web-view-origin
func TestLayoutPlanWithoutACardFrameOriginIsRefused(t *testing.T) {
	facts := `{"webviews":[{"view":5,"x":0,"y":24,"width":800,"height":576,"main":true}]}`
	card := `{"card":"crd-aaaaaa","frame":{"x":4,"y":40,"width":792,"height":500},"tabs":[],"active":0,"group":null}`
	for _, c := range []struct{ name, reply, want string }{
		{"core.layout.plan", `[]`, "page core.layout.plan is [], not an object"},
		{"core.layout.plan", `{"cards":null,"proposal":null}`, "page core.layout.plan has no cards"},
		{"core.layout.apply", `{"tree":null,"kept":[],"closed":[]}`, "page core.layout.apply has no cards"},
		{"core.layout.plan", `{"cards":[{"card":"crd-aaaaaa","tabs":[]}],"proposal":null}`, "page core.layout.plan has a card without a frame origin"},
		{"core.layout.apply", `{"cards":[{"card":"crd-aaaaaa","frame":{"y":40,"width":792,"height":500}}]}`,
			"page core.layout.apply has a card without a frame origin"},
		{"core.layout.plan", `{"cards":[` + card + `],"proposal":[]}`, "page core.layout.plan proposal is [], not an object"},
		{"core.layout.plan", `{"cards":[` + card + `],"proposal":{"tree":null}}`, "page core.layout.plan proposal has no cards"},
		{"core.layout.plan", `{"cards":[` + card + `],"proposal":{"cards":[{"card":null,"frame":null}]}}`,
			"page core.layout.plan proposal has a card without a frame origin"},
	} {
		if got, err := layoutPlanInWindow(c.name, json.RawMessage(c.reply), facts); err == nil || err.Error() != c.want {
			t.Fatalf("%s %s gives %s (%v), want %s", c.name, c.reply, got, err, c.want)
		}
	}
	reply := `{"cards":[` + card + `],"proposal":null}`
	for _, facts := range []string{`{"webviews":[]}`, `{"webviews":[{"view":3,"x":0,"y":24,"width":800,"height":576,"main":false}]}`} {
		if got, err := layoutPlanInWindow("core.layout.plan", json.RawMessage(reply), facts); err == nil || err.Error() != "window facts list no main web view" {
			t.Fatalf("core.layout.plan with the facts %s gives %s (%v), want window facts list no main web view", facts, got, err)
		}
	}
}

// The main page states the declared and applied frames of core.surfaces in the coordinates of its own page, so the host adds the
// place of the main web view in the window facts to the x and y of each of them in a read, a change and a window snapshot of the
// status, and the frames are in window points as the rects of the elements are. A placeholder has no frames and a retained view
// has them null, so both pass unchanged.
// contract: exposure.surfaces.main-web-view-origin
func TestSurfacesFramesAddTheOriginOfTheMainWebview(t *testing.T) {
	facts := `{"webviews":[{"view":3,"x":40,"y":60,"width":200,"height":100,"main":false},` +
		`{"view":5,"x":0,"y":24,"width":800,"height":576,"main":true}]}`
	surfaces := func(top float64) string {
		return fmt.Sprintf(`[{"surface":"tab-aaaaaa","plugin":"probe","visible":true,"dim":false,`+
			`"declared":{"x":4,"y":%g,"w":394,"h":500},"applied":{"x":4.5,"y":%g,"w":394,"h":500.5},"kind":"tab"},`+
			`{"surface":"tab-bbbbbb","plugin":"gone","visible":true,"placeholder":"missing","kind":"tab"},`+
			`{"surface":"tab-cccccc","plugin":"probe","visible":false,"dim":null,"declared":null,"applied":null,"kind":"tab"}]`, top, top+0.5)
	}
	got, err := surfacesInWindow(json.RawMessage(surfaces(40)), facts)
	if err != nil {
		t.Fatal(err)
	}
	equalJSON(t, "core.surfaces in the window", got, surfaces(64))
	snapshot := func(value string) string {
		return `{"layout":null,"plugins":[],"unregistered":[],"groups":[` +
			`{"owner":"core","status":[{"name":"core.a","value":1},{"name":"core.surfaces","value":` + value + `}],"commands":[],"element":[]},` +
			`{"owner":"surface","surface":"tab-aaaaaa","status":[{"name":"probe.a","value":` + value + `}],"commands":[],"element":[]}]}`
	}
	got, err = snapshotInWindow(json.RawMessage(snapshot(surfaces(40))), facts)
	if err != nil {
		t.Fatal(err)
	}
	// Only the status core.surfaces of the main document moves; a status of a surface page is its own.
	want := `{"layout":null,"plugins":[],"unregistered":[],"groups":[` +
		`{"owner":"core","status":[{"name":"core.a","value":1},{"name":"core.surfaces","value":` + surfaces(64) + `}],"commands":[],"element":[]},` +
		`{"owner":"surface","surface":"tab-aaaaaa","status":[{"name":"probe.a","value":` + surfaces(40) + `}],"commands":[],"element":[]}]}`
	equalJSON(t, "exposure.snapshot in the window", got, want)
	// A read of the status that failed in the snapshot carries an error and no value, and passes unchanged.
	failed := `{"layout":null,"plugins":[],"unregistered":[],"groups":[` +
		`{"owner":"core","status":[{"name":"core.surfaces","error":"failed"}],"commands":[],"element":[]}]}`
	got, err = snapshotInWindow(json.RawMessage(failed), facts)
	if err != nil {
		t.Fatal(err)
	}
	equalJSON(t, "exposure.snapshot in the window", got, failed)
}

// contract: exposure.surfaces.main-web-view-origin
func TestSurfacesWithoutAFrameOriginIsRefused(t *testing.T) {
	facts := `{"webviews":[{"view":5,"x":0,"y":24,"width":800,"height":576,"main":true}]}`
	for _, c := range []struct{ value, want string }{
		{`{}`, "page status core.surfaces is {}, not an array"},
		{`[1]`, "page status core.surfaces has the entry 1, not an object"},
		{`[{"surface":"tab-aaaaaa","declared":{"x":4,"w":1,"h":1},"applied":null}]`,
			"page status core.surfaces entry tab-aaaaaa has no declared origin"},
		{`[{"surface":"tab-aaaaaa","declared":null,"applied":[]}]`, "page status core.surfaces entry tab-aaaaaa has no applied origin"},
	} {
		if got, err := surfacesInWindow(json.RawMessage(c.value), facts); err == nil || err.Error() != c.want {
			t.Fatalf("core.surfaces %s gives %s (%v), want %s", c.value, got, err, c.want)
		}
		snapshot := `{"layout":null,"plugins":[],"unregistered":[],"groups":[` +
			`{"owner":"core","status":[{"name":"core.surfaces","value":` + c.value + `}],"commands":[],"element":[]}]}`
		if got, err := snapshotInWindow(json.RawMessage(snapshot), facts); err == nil || err.Error() != c.want {
			t.Fatalf("exposure.snapshot with core.surfaces %s gives %s (%v), want %s", c.value, got, err, c.want)
		}
	}
	for _, facts := range []string{`{"webviews":[]}`, `{"webviews":[{"view":3,"x":0,"y":24,"width":800,"height":576,"main":false}]}`} {
		if got, err := surfacesInWindow(json.RawMessage(`[]`), facts); err == nil || err.Error() != "window facts list no main web view" {
			t.Fatalf("core.surfaces with the facts %s gives %s (%v), want window facts list no main web view", facts, got, err)
		}
	}
}

// An item rect whose origin in the window is a number that JSON cannot carry, here the sum of two numbers beyond the largest
// float, is refused with the place of the number as the error of the snapshot, and the host does not panic
// (docs/spec/hosts.md#rules, F2066).
// contract: host.json-write.refuses-a-number-json-cannot-carry
func TestSnapshotRefusesAnOriginThatJSONCannotCarry(t *testing.T) {
	facts := `{"webviews":[{"view":5,"x":0,"y":1.7e308,"width":800,"height":576,"main":true}]}`
	reply := `{"layout":null,"plugins":[],"unregistered":[],"groups":[` +
		`{"owner":"core","status":[],"commands":[],"element":[` +
		`{"name":"core.button","items":[{"index":0,"rect":{"x":10,"y":1.7e308,"width":30,"height":40}}]}]}]}`
	var got json.RawMessage
	var err error
	panicked := func() (value any) {
		defer func() { value = recover() }()
		got, err = snapshotInWindow(json.RawMessage(reply), facts)
		return nil
	}()
	if panicked != nil {
		t.Fatalf("the snapshot panicked: %v", panicked)
	}
	want := "page exposure.snapshot in the window: element core.button rect y: the value is Infinity, which JSON cannot carry"
	if err == nil || err.Error() != want || got != nil {
		t.Fatalf("the snapshot gives %s (%v), want the error %s", got, err, want)
	}
}

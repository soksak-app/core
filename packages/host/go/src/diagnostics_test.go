//go:build diagnostics

package host

import (
	"encoding/json"
	"errors"
	"fmt"
	"math"
	"path/filepath"
	"reflect"
	"slices"
	"strings"
	"testing"
	"time"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	testplatform "github.com/soksak-app/core/packages/host/go/tests/platform"
)

// contract: diagnostics.capture-start.preserves-display-option-parsing
func TestCaptureStartOptionsPreserveDisplayParsing(t *testing.T) {
	for _, test := range []struct {
		name string
		json string
		want bool
	}{
		{name: "omitted", json: `{"gap":8,"frames":10}`, want: false},
		{name: "false", json: `{"gap":8,"frames":10,"display":false}`, want: false},
		{name: "true", json: `{"gap":8,"frames":10,"display":true}`, want: true},
		{name: "null remains false", json: `{"gap":8,"frames":10,"display":null}`, want: false},
	} {
		t.Run(test.name, func(t *testing.T) {
			got, err := parseCaptureStartOptions(json.RawMessage(test.json))
			if err != nil || got.Display != test.want {
				t.Fatalf("parseCaptureStartOptions(%s) = %+v, %v; want display %t", test.json, got, err, test.want)
			}
		})
	}
	for _, value := range []string{`"true"`, `1`, `[]`, `{}`} {
		if _, err := parseCaptureStartOptions(json.RawMessage(`{"gap":8,"frames":10,"display":` + value + `}`)); err == nil {
			t.Errorf("display value %s was accepted", value)
		}
	}
}

// contract: diagnostics.capture-start.validates-still-plan
func TestCaptureStartPlanTakesGapAndSecondsOrFrames(t *testing.T) {
	for _, test := range []struct {
		json string
		want CapturePlan
	}{
		{json: `{"gap":8.333,"seconds":2}`, want: CapturePlan{Gap: 8.333, Seconds: 2}},
		{json: `{"gap":1,"frames":4096}`, want: CapturePlan{Gap: 1, Frames: 4096}},
		{json: `{"gap":1000,"seconds":600}`, want: CapturePlan{Gap: 1000, Seconds: 600}},
		{json: `{"gap":146.484375,"seconds":600}`, want: CapturePlan{Gap: 146.484375, Seconds: 600}},
		{json: `{"gap":10,"frames":1,"seconds":null}`, want: CapturePlan{Gap: 10, Frames: 1}},
		// A plan without a gap takes a still at each frame of the window.
		{json: `{"frames":4096}`, want: CapturePlan{Frames: 4096}},
		{json: `{"gap":null,"frames":10}`, want: CapturePlan{Frames: 10}},
	} {
		got, err := parseCaptureStartOptions(json.RawMessage(test.json))
		if err != nil || got.Plan != test.want {
			t.Errorf("parseCaptureStartOptions(%s) = %+v, %v; want plan %+v", test.json, got.Plan, err, test.want)
		}
	}
	for _, test := range []struct{ json, want string }{
		{`{"gap":"8","frames":10}`, "gap must be a number of milliseconds from 1 to 1000"},
		{`{"gap":0,"frames":10}`, "gap must be a number of milliseconds from 1 to 1000"},
		{`{"gap":0.5,"frames":10}`, "gap must be a number of milliseconds from 1 to 1000"},
		{`{"gap":1000.5,"frames":10}`, "gap must be a number of milliseconds from 1 to 1000"},
		{`{"gap":8,"seconds":1,"frames":10}`, "give seconds or frames, not both"},
		{`{"gap":8}`, "a recording needs seconds or frames"},
		{`{"gap":8,"seconds":0}`, "seconds must be above 0 and at most 600"},
		{`{"gap":8,"seconds":600.5}`, "seconds must be above 0 and at most 600"},
		{`{"gap":8,"seconds":"1"}`, "seconds must be above 0 and at most 600"},
		{`{"gap":8,"frames":0}`, "frames must be an integer from 1 to 4096"},
		{`{"gap":8,"frames":4097}`, "frames must be an integer from 1 to 4096"},
		{`{"gap":8,"frames":2.5}`, "frames must be an integer from 1 to 4096"},
		{`{"gap":8,"seconds":40}`, "the recording plans 5000 stills, more than 4096"},
		{`{"gap":146,"seconds":600}`, "the recording plans 4110 stills, more than 4096"},
		{`{"seconds":2}`, "a recording without a gap takes frames, not seconds"},
		{`{"frames":4097}`, "frames must be an integer from 1 to 4096"},
	} {
		_, err := parseCaptureStartOptions(json.RawMessage(test.json))
		if messageOf(err) != test.want {
			t.Errorf("parseCaptureStartOptions(%s) error %v, want %q", test.json, err, test.want)
		}
	}
	// The plan is checked before newWindow holds a window.
	if _, err := parseCaptureStartOptions(json.RawMessage(`{"newWindow":true}`)); messageOf(err) != "a recording needs seconds or frames" {
		t.Errorf("newWindow without a plan: error %v", err)
	}
}

// contract: diagnostics.drag.takes-a-capture-plan
func TestDiagnosticDragCaptureTakesAPlan(t *testing.T) {
	for _, test := range []struct {
		params string
		want   dragCaptureOptions
	}{
		{params: `{}`, want: dragCaptureOptions{}},
		{params: `{"capture":null}`, want: dragCaptureOptions{}},
		{params: `{"capture":false}`, want: dragCaptureOptions{}},
		{params: `{"capture":{"gap":8.333,"frames":4096}}`, want: dragCaptureOptions{capture: true, plan: CapturePlan{Gap: 8.333, Frames: 4096}}},
		{params: `{"capture":{"gap":10,"seconds":2}}`, want: dragCaptureOptions{capture: true, plan: CapturePlan{Gap: 10, Seconds: 2}}},
		{params: `{"capture":{"frames":4096}}`, want: dragCaptureOptions{capture: true, plan: CapturePlan{Frames: 4096}}},
		// A plan at the top level of the drag is not a plan of its recording.
		{params: `{"gap":8,"frames":10}`, want: dragCaptureOptions{}},
	} {
		got, err := parseDragCaptureOptions(json.RawMessage(test.params))
		if err != nil || got != test.want {
			t.Errorf("parseDragCaptureOptions(%s) = %+v, %v; want %+v", test.params, got, err, test.want)
		}
	}
	for _, test := range []struct{ params, want string }{
		{`{"capture":true}`, "capture must be false or a plan {gap, seconds | frames}"},
		{`{"capture":"yes"}`, "capture must be false or a plan {gap, seconds | frames}"},
		{`{"capture":1}`, "capture must be false or a plan {gap, seconds | frames}"},
		{`{"capture":[]}`, "capture must be false or a plan {gap, seconds | frames}"},
		{`{"capture":true,"gap":8,"frames":10}`, "capture must be false or a plan {gap, seconds | frames}"},
		{`{"capture":{}}`, "a recording needs seconds or frames"},
		{`{"capture":{"gap":0.5,"frames":10}}`, "gap must be a number of milliseconds from 1 to 1000"},
		{`{"capture":{"seconds":2}}`, "a recording without a gap takes frames, not seconds"},
		{`{"capture":{"gap":8,"seconds":1,"frames":10}}`, "give seconds or frames, not both"},
		{`{"capture":{"gap":8}}`, "a recording needs seconds or frames"},
		{`{"capture":{"gap":8,"seconds":601}}`, "seconds must be above 0 and at most 600"},
		{`{"capture":{"gap":8,"frames":4097}}`, "frames must be an integer from 1 to 4096"},
		{`{"capture":{"gap":8,"seconds":40}}`, "the recording plans 5000 stills, more than 4096"},
	} {
		if _, err := parseDragCaptureOptions(json.RawMessage(test.params)); messageOf(err) != test.want {
			t.Errorf("parseDragCaptureOptions(%s) error %v, want %q", test.params, err, test.want)
		}
	}
}

// testPlan is the plan of the stills of the recordings of these tests.
var testPlan = CapturePlan{Gap: 8, Frames: 120}

// contract: diagnostics.capture-stop.payload-reports-stills
func TestCaptureStopPayloadReportsStills(t *testing.T) {
	window := 31
	payload := captureStopPayload(captureStatus{Missed: 2, Late: 1, LongestGap: 42.5}, "/tmp/frames", 598, &window)
	want := map[string]any{
		"window":      31,
		"frames":      "/tmp/frames",
		"stills":      filepath.Join("/tmp/frames", "stills.jsonl"),
		"displayLink": filepath.Join("/tmp/frames", "display-link.json"),
		"count":       598,
		"missed":      2,
		"late":        1,
		"longestGap":  42.5,
	}
	for key, value := range want {
		if payload[key] != value {
			t.Errorf("payload[%q] = %#v, want %#v", key, payload[key], value)
		}
	}
	for key := range payload {
		if _, ok := want[key]; !ok {
			t.Errorf("payload has the member %q, which the stop does not report", key)
		}
	}
	// A display recording has no window of its own: the member is null, not absent.
	display := captureStopPayload(captureStatus{}, "/tmp/frames", 3, nil)
	if value, ok := display["window"]; !ok || value != nil {
		t.Errorf("the stop of a display recording reports window %#v (present %t), want null", value, ok)
	}
}

// contract: diagnostics.layout-trace.reply-reports-layouts
func TestALayoutTraceWithoutTransactionsReportsAnEmptyList(t *testing.T) {
	encoded, err := json.Marshal(map[string]any{"layouts": layoutTrace(nil, nil)})
	if err != nil || string(encoded) != `{"layouts":[]}` {
		t.Fatalf("the layout trace of no transaction is %s (%v), want an empty list", encoded, err)
	}
}

// contract: diagnostics.layout-trace.reply-preserves-layout-stages
func TestALayoutTraceKeepsTheStagesOfEachTransaction(t *testing.T) {
	records := []platform.LayoutRecord{
		{Ticket: 7, Begun: 10, Requested: 15, Presented: 20, Committed: 30, CommitPath: "view-join", OpenAtCommit: 1, Flushed: 35, Displayed: 41.6, Refreshed: 33.3},
		{Ticket: 8, Begun: 40, Requested: math.NaN(), Presented: math.NaN(), Committed: math.NaN(), OpenAtCommit: math.NaN(), Flushed: math.NaN(), Displayed: math.NaN(), Refreshed: math.NaN()},
	}
	want := []map[string]any{
		{"ticket": uint64(7), "begun": float64(10), "requested": float64(15), "presented": float64(20), "committed": float64(30), "commitPath": "view-join", "openAtCommit": float64(1), "flushed": float64(35), "displayed": float64(41.6),
			"refreshed": float64(33.3), "viewport": map[string]any{"width": float64(1800), "height": float64(1081)}},
		{"ticket": uint64(8), "begun": float64(40), "requested": nil, "presented": nil, "committed": nil, "commitPath": nil, "openAtCommit": nil, "flushed": nil, "displayed": nil, "refreshed": nil, "viewport": nil},
	}
	// The transaction of ticket 8 began without a preparation of the trace, so it has no viewport.
	if layouts := layoutTrace(records, map[uint64]LayoutViewport{7: {Width: 1800, Height: 1081}}); !reflect.DeepEqual(layouts, want) {
		t.Fatalf("layout entries = %#v, want %#v", layouts, want)
	}
}

// realLayoutTraceWindow returns the recording device of the real platform and the native window of a real window with its main page, and
// makes the framework run its steps on the main thread. The window cancels its open layout when the test ends.
func realLayoutTraceWindow(t *testing.T) (platformCapture, platform.Window) {
	t.Helper()
	useCurrentPlatformForViews(t)
	capturer, ok := system.(platform.Capturer)
	if !ok {
		t.Fatal("the platform records no windows")
	}
	savedFramework := framework
	framework = mainThreadFramework{}
	t.Cleanup(func() { framework = savedFramework })
	native := testplatform.TitledWindowWithMainPage(t, runOnMainThread, 400, 300, "main-page.html")
	t.Cleanup(func() { runOnMainThread(func() { system.CancelLayout(native) }) })
	return platformCapture{Capturer: capturer}, native
}

// beginRealLayout begins the layout transaction of ticket in native and returns when the native layer allowed it.
func beginRealLayout(t *testing.T, native platform.Window, ticket uint64) {
	t.Helper()
	allowed := make(chan bool, 1)
	var err error
	runOnMainThread(func() { err = system.BeginLayout(native, ticket, func(ok bool) { allowed <- ok }) })
	if err != nil {
		t.Fatalf("begin the layout %d: %v", ticket, err)
	}
	if !<-allowed {
		t.Fatalf("the native layer refused the layout %d", ticket)
	}
}

// One run holds the layout trace at a time, because a native start discards what the trace recorded; only the run that holds
// the trace stops it, and the end of the connection that started a trace of diagnostics.layout.trace stops it. The trace is the native
// trace of a real window: the transaction that it recorded survives the refused second start.
// contract: diagnostics.layout-trace.one-run-at-a-time
func TestTheLayoutTraceHasOneRunAtATime(t *testing.T) {
	trace, native := realLayoutTraceWindow(t)
	drag, other := &layoutTraceRun{}, &layoutTraceRun{endpoint: true}
	if err := startLayoutTrace(trace, drag); err != nil {
		t.Fatal(err)
	}
	beginRealLayout(t, native, 4001)
	if !commitLayout(native, 4001) {
		t.Fatal("the native layer did not commit the layout 4001")
	}
	if err := startLayoutTrace(trace, other); err == nil || err.Error() != "the layout trace is already running" {
		t.Fatalf("a second start answered %v", err)
	}
	if _, err := stopLayoutTrace(trace, other); err == nil || err.Error() != "no layout trace is running" {
		t.Fatalf("a stop of a run that does not hold the trace answered %v", err)
	}
	layouts, err := stopLayoutTrace(trace, drag)
	if err != nil || len(layouts) != 1 || layouts[0]["ticket"] != uint64(4001) {
		t.Fatalf("the stop answered %v, %v, want the one transaction that the run recorded, which the second start did not discard", layouts, err)
	}
	ended := false
	other.forget = func() { ended = true }
	if err := startLayoutTrace(trace, other); err != nil {
		t.Fatal(err)
	}
	if _, err := stopLayoutTrace(trace, other); err != nil || !ended || layoutTraces.run != nil {
		t.Fatalf("the stop of an endpoint run answered %v, removed its connection end %t, left %v", err, ended, layoutTraces.run)
	}
}

// The layout trace keeps the viewport of each preparation that began its layout during the trace with the transaction of its ticket.
// The preparation notes it in the main-thread step that begins its transaction, before the begin, and a stop ends the trace in a
// main-thread step of its own, so the stop finds the viewport of every transaction that it reports. A preparation outside a trace
// keeps nothing (docs/spec/native-surfaces.md#layout-transaction). The preparations are the real preparations of a real window.
// contract: diagnostics.layout-trace.reply-carries-layout-viewport
func TestTheLayoutTraceKeepsTheViewportOfEachPreparation(t *testing.T) {
	trace, native := realLayoutTraceWindow(t)
	window := &openFrontend{native: native}
	s := &Surfaces{window: window, images: NewImages(), documents: NewDocuments(), sourceOrigins: newSourceOrigins()}
	// The page of the window is ready, so the preparation emits no page-ready.
	s.first.Do(func() {})
	noted := func(ticket uint64) bool {
		layoutViewports.mu.Lock()
		defer layoutViewports.mu.Unlock()
		_, ok := layoutViewports.byTicket[ticket]
		return ok
	}
	prepare := func(width, height float64) uint64 {
		t.Helper()
		prepared, err := s.SyncSurfaces(SyncRequest{Titlebar: 40, Settled: true, Viewport: LayoutViewport{Width: width, Height: height}})
		if err != nil {
			t.Fatalf("the preparation failed: %v", err)
		}
		return prepared.Ticket
	}
	// The begin of each layout recorded whether the viewport was noted before it: the note precedes the begin of its own transaction.
	atBegin := func(ticket uint64) bool {
		t.Helper()
		noted, recorded := layoutBeginNoted(ticket)
		if !recorded {
			t.Fatalf("the begin of the layout %d was not recorded", ticket)
		}
		return noted
	}
	before := prepare(1200, 760)
	if atBegin(before) {
		t.Fatal("a preparation before the trace had a viewport at its begin")
	}
	if noted(before) {
		t.Fatal("a preparation before the trace kept its viewport")
	}
	if !commitLayout(native, before) {
		t.Fatalf("the native layer did not commit the layout %d", before)
	}
	run := &layoutTraceRun{}
	if err := startLayoutTrace(trace, run); err != nil {
		t.Fatal(err)
	}
	during := prepare(1800, 1081)
	if !noted(during) || !atBegin(during) {
		t.Fatalf("a preparation during the trace kept no viewport, or kept it only after the begin of its transaction (noted at begin: %t)", atBegin(during))
	}
	if !commitLayout(native, during) {
		t.Fatalf("the native layer did not commit the layout %d", during)
	}
	layouts, err := stopLayoutTrace(trace, run)
	if err != nil {
		t.Fatal(err)
	}
	if len(layouts) != 1 || layouts[0]["ticket"] != during {
		t.Fatalf("the layout trace reports %v, want the one transaction of the preparation during the trace", layouts)
	}
	if want := map[string]any{"width": float64(1800), "height": float64(1081)}; !reflect.DeepEqual(layouts[0]["viewport"], want) {
		t.Fatalf("the layout trace reports the viewport %v, want %v", layouts[0]["viewport"], want)
	}
	after := prepare(1200, 760)
	if atBegin(after) || noted(after) {
		t.Fatal("a preparation after the stop kept its viewport")
	}
}

// contract: diagnostics.input-reference.declared
func TestInputReferenceMethodIsDeclared(t *testing.T) {
	if diagnosticMethods["diagnostics.input.reference"] == nil {
		t.Fatal("the diagnostic endpoint has no same-window input reference")
	}
}

// contract: diagnostics.native-window-color-space.reports-appkit-profile
func TestNativeWindowColorSpaceMethodIsDeclared(t *testing.T) {
	if diagnosticMethods["diagnostics.native.window-color-space"] == nil {
		t.Fatal("the diagnostic endpoint has no native window color-space query")
	}
}

// contract: diagnostics.document.viewport-marker.is-declared
func TestDiagnosticViewportMarkerIsDeclared(t *testing.T) {
	method, ok := diagnosticMethods["diagnostics.document.viewport-marker"]
	if !ok || method == nil {
		t.Fatal("diagnostics.document.viewport-marker is not registered")
	}
}

// viewportMarkerEndpoint returns the endpoint of a host with the window window-a, which holds the real document region document-a of
// surface-a when attached is set. The document is a real region of a real window, and the marker call runs on the real main thread.
func viewportMarkerEndpoint(t *testing.T, attached bool) *Endpoint {
	t.Helper()
	p := newViewProbe(t, Theme{})
	s := &Surfaces{name: "window-a", documents: NewDocuments(), invoke: runOnMainThread}
	if attached {
		document := realDocument(t, p, func(string) {})
		t.Cleanup(func() { runOnMainThread(func() { system.CloseDocument(document) }) })
		key := DocumentKey{Surface: "surface-a", Name: "document-a"}
		if err := s.documents.Reserve(key); err != nil {
			t.Fatal(err)
		}
		if !s.documents.Set(key, document) {
			t.Fatal("document reservation disappeared")
		}
	}
	viewportMarkerCalls.Store(0)
	return &Endpoint{backend: hostBackend{h: &Host{windows: map[uint]*Surfaces{1: s}}}}
}

func runViewportMarker(t *testing.T, e *Endpoint, params string) (any, error) {
	t.Helper()
	method := diagnosticMethods["diagnostics.document.viewport-marker"]
	if method == nil {
		t.Fatal("diagnostics.document.viewport-marker is not registered")
	}
	return method(e, nil, json.RawMessage(params), nil)
}

// contract: diagnostics.document.viewport-marker.uses-the-owning-window-document, diagnostics.document.viewport-marker.schedules-native-work-and-returns-native-result
func TestDiagnosticViewportMarkerValidatesAndRunsOnUI(t *testing.T) {
	e := viewportMarkerEndpoint(t, true)
	result, err := runViewportMarker(t, e, `{"window":"window-a","surface":"surface-a","document":"document-a","enabled":true}`)
	if err != nil {
		t.Fatalf("diagnostics.document.viewport-marker: %v", err)
	}
	// The native marker asserts the main thread, so a call off it ends the process; the registered real region reached the native call.
	if calls := viewportMarkerCalls.Load(); calls != 1 {
		t.Fatalf("native calls = %d, want 1", calls)
	}
	encoded, err := json.Marshal(result)
	if err != nil {
		t.Fatal(err)
	}
	var got map[string]any
	if err := json.Unmarshal(encoded, &got); err != nil {
		t.Fatal(err)
	}
	if got["enabled"] != true || got["kind"] != "native" || got["borderWidthPt"] != float64(2) {
		t.Fatalf("reply = %s", encoded)
	}
	color, ok := got["markerColor"].([]any)
	if !ok || len(color) != 3 || color[0] != float64(0) || color[1] != float64(255) || color[2] != float64(255) {
		t.Fatalf("markerColor = %#v", got["markerColor"])
	}
	if _, err := runViewportMarker(t, e, `{"window":"window-a","surface":"surface-a","document":"document-a","enabled":false}`); err != nil {
		t.Fatalf("the stop of the marker: %v", err)
	}
}

// contract: diagnostics.document.viewport-marker.requires-valid-parameters
func TestDiagnosticViewportMarkerRejectsInvalidAndUnownedTargets(t *testing.T) {
	for _, test := range []struct {
		name   string
		params string
	}{
		{"missing window", `{"surface":"surface-a","document":"document-a","enabled":true}`},
		{"empty surface", `{"window":"window-a","surface":"","document":"document-a","enabled":true}`},
		{"empty document", `{"window":"window-a","surface":"surface-a","document":"","enabled":true}`},
		{"missing enabled", `{"window":"window-a","surface":"surface-a","document":"document-a"}`},
		{"null enabled", `{"window":"window-a","surface":"surface-a","document":"document-a","enabled":null}`},
		{"string enabled", `{"window":"window-a","surface":"surface-a","document":"document-a","enabled":"true"}`},
		{"unowned surface", `{"window":"window-a","surface":"surface-b","document":"document-a","enabled":true}`},
	} {
		t.Run(test.name, func(t *testing.T) {
			e := viewportMarkerEndpoint(t, true)
			if _, err := runViewportMarker(t, e, test.params); err == nil {
				t.Fatalf("accepted invalid request %s", test.params)
			}
			if calls := viewportMarkerCalls.Load(); calls != 0 {
				t.Fatalf("native marker called %d times for invalid request", calls)
			}
		})
	}
}

// contract: diagnostics.document.viewport-marker.uses-the-owning-window-document
func TestDiagnosticViewportMarkerStartRequiresAttachedRegion(t *testing.T) {
	e := viewportMarkerEndpoint(t, false)
	_, err := runViewportMarker(t, e, `{"window":"window-a","surface":"surface-a","document":"document-a","enabled":true}`)
	if err == nil || !strings.Contains(err.Error(), "not attached") {
		t.Fatalf("start without region error = %v", err)
	}
	if calls := viewportMarkerCalls.Load(); calls != 0 {
		t.Fatalf("native marker called %d times for missing region", calls)
	}
}

// contract: diagnostics.document.viewport-marker.uses-the-owning-window-document
func TestDiagnosticViewportMarkerStopAfterRegionRemoval(t *testing.T) {
	e := viewportMarkerEndpoint(t, false)
	result, err := runViewportMarker(t, e, `{"window":"window-a","surface":"surface-a","document":"document-a","enabled":false}`)
	if err != nil {
		t.Fatalf("stop after region removal: %v", err)
	}
	if calls := viewportMarkerCalls.Load(); calls != 1 {
		t.Fatalf("native stop calls = %d, want 1", calls)
	}
	if result == nil {
		t.Fatal("stop after region removal returned no metadata")
	}
}

// contract: diagnostics.document.viewport-marker.reports-native-errors
// The native marker fails through the fault injection point of the call, after the platform call returned.
func TestDiagnosticViewportMarkerPropagatesNativeFailure(t *testing.T) {
	e := viewportMarkerEndpoint(t, true)
	t.Setenv(faultViewportMarker, "fail")
	_, err := runViewportMarker(t, e, `{"window":"window-a","surface":"surface-a","document":"document-a","enabled":true}`)
	if err == nil || err.Error() != "native marker failed" {
		t.Fatalf("native error = %v", err)
	}
	if calls := viewportMarkerCalls.Load(); calls != 1 {
		t.Fatalf("native calls = %d, want 1", calls)
	}
}

// stoppedClock is a clock of the host that does not move, for the native drags of a check whose waits take no time.
func stoppedClock() time.Duration { return 0 }

// contract: diagnostics.drag.native-delivers-pointer-gesture
func TestNativeDragDeliversThePressTheStepsAndTheReleaseOfEachRoundTrip(t *testing.T) {
	for _, test := range []struct {
		params string
		want   bool
	}{{`{}`, false}, {`{"native":false}`, false}, {`{"native":true}`, true}} {
		if got, err := parseDragNative(json.RawMessage(test.params)); err != nil || got != test.want {
			t.Fatalf("parseDragNative(%s) = %t, %v; want %t", test.params, got, err, test.want)
		}
	}
	for _, value := range []string{`null`, `"true"`, `1`} {
		if _, err := parseDragNative(json.RawMessage(`{"native":` + value + `}`)); err == nil || !strings.Contains(err.Error(), "native must be a boolean") {
			t.Fatalf("parseDragNative with native %s: error %v, want native must be a boolean", value, err)
		}
	}

	// Two round trips of two steps out and two steps back from the boundary at 100,50.
	plan := dragPlan{Axis: "x", Line: 3, DX: 20, DY: -8, MS: 32, Times: 2}
	from := point{X: 100, Y: 50}
	var delivered []string
	ticks := 0
	var now time.Duration
	clock := func() time.Duration { return now }
	result, err := nativeDrag(plan, from, clock, func(input PointerInput) error {
		if input.Activate || input.Button != "left" {
			t.Fatalf("native drag input %+v activates or uses another button than the primary one", input)
		}
		delivered = append(delivered, fmt.Sprintf("%s %g,%g after %d", input.Phase, input.X, input.Y, ticks))
		return nil
	}, periodicStep(&now, 16*time.Millisecond, func() { ticks++ }), func() error { return nil })
	if err != nil {
		t.Fatalf("native drag: %v", err)
	}
	trip := func(after int) []string {
		return []string{
			fmt.Sprintf("move 100,50 after %d", after),
			fmt.Sprintf("down 100,50 after %d", after),
			fmt.Sprintf("drag 110,46 after %d", after+1), fmt.Sprintf("drag 120,42 after %d", after+2),
			fmt.Sprintf("drag 110,46 after %d", after+3), fmt.Sprintf("drag 100,50 after %d", after+4),
			fmt.Sprintf("up 100,50 after %d", after+4),
		}
	}
	if want := append(trip(0), trip(4)...); !reflect.DeepEqual(delivered, want) {
		t.Fatalf("native drag delivered\n%s\nwant\n%s", strings.Join(delivered, "\n"), strings.Join(want, "\n"))
	}
	// Each leg runs for its own duration, so its steps follow the step period: MS / 16 ms per leg, two legs per round trip.
	if wantSteps := 2 * plan.Times * (plan.MS / 16); result["from"] != from || result["steps"] != wantSteps || result["asked"] != plan.Times*2*plan.MS {
		t.Fatalf("native drag result %v, want from %v, steps %d and asked %d", result, from, wantSteps, plan.Times*2*plan.MS)
	}
	if took, ok := result["took"].(int64); !ok || took < 0 {
		t.Fatalf("native drag result took %#v, want a non-negative number of milliseconds", result["took"])
	}
	if trips, ok := result["tripSteps"].([]int); !ok || !reflect.DeepEqual(trips, []int{4, 4}) {
		t.Fatalf("native drag result tripSteps %#v, want the 4 steps of each of the 2 round trips", result["tripSteps"])
	}

	// A step that fails releases the press that is open, and the error names both.
	delivered = nil
	_, err = nativeDrag(dragPlan{Axis: "x", Line: 3, DX: 20, MS: 32, Times: 1}, from, stoppedClock, func(input PointerInput) error {
		delivered = append(delivered, input.Phase)
		if input.Phase == "drag" {
			return errors.New("the window did not accept the input")
		}
		return nil
	}, func(previous time.Duration) (time.Duration, error) { return previous, nil }, func() error { return nil })
	if err == nil || err.Error() != "native drag step 1: the window did not accept the input" {
		t.Fatalf("native drag with a failing step: error %v", err)
	}
	if !reflect.DeepEqual(delivered, []string{"move", "down", "drag", "up"}) {
		t.Fatalf("native drag with a failing step delivered %v, want the move, down, drag and the release up", delivered)
	}
}

// periodicStep is the step of a native drag on the clock now of a check, a display that refreshes one period after the step before:
// it runs each, then moves now to that refresh, or keeps now when the step before outlasted the period.
func periodicStep(now *time.Duration, period time.Duration, each func()) func(time.Duration) (time.Duration, error) {
	return func(previous time.Duration) (time.Duration, error) {
		if each != nil {
			each()
		}
		*now = max(*now, previous+period)
		return *now, nil
	}
}

// contract: diagnostics.drag.native-delivers-pointer-gesture
func TestANativeDragStepFollowsTheStepBeforeItByOnePeriod(t *testing.T) {
	// Each input takes 5 ms to deliver. Every round trip is a press, two legs of 32 ms whose steps come 16 ms apart, the out
	// leg from the time of the press and the back leg from the time of the last step of the out leg, the last step of the
	// back leg delivered 5 ms after its time, and a release, which is outside took as the page leaves its release out: 32 +
	// 32 + 5 ms.
	var now time.Duration
	var pressed, stepped []time.Duration
	var times []time.Duration
	result, err := nativeDrag(dragPlan{Axis: "x", Line: 3, DX: 20, MS: 32, Times: 2}, point{X: 100, Y: 50}, func() time.Duration { return now },
		func(input PointerInput) error {
			if input.Phase == "down" {
				pressed = append(pressed, now)
				times = append(times, now)
			}
			now += 5 * time.Millisecond
			return nil
		}, func(previous time.Duration) (time.Duration, error) {
			taken, err := periodicStep(&now, 16*time.Millisecond, nil)(previous)
			stepped = append(stepped, taken-times[len(times)-1])
			times = append(times, taken)
			return taken, err
		}, func() error { return nil })
	if err != nil {
		t.Fatalf("native drag: %v", err)
	}
	for i, gap := range stepped {
		if gap != 16*time.Millisecond {
			t.Fatalf("step %d came %v after the press or the step before it, want one period of 16ms; steps %v", i+1, gap, stepped)
		}
	}
	if len(pressed) != 2 {
		t.Fatalf("native drag pressed at %v, want two presses", pressed)
	}
	if result["steps"] != 8 {
		t.Fatalf("native drag steps %v, want 2 steps in each of the 4 legs", result["steps"])
	}
	if took, ok := result["took"].(int64); !ok || took != 138 {
		t.Fatalf("native drag took %#v ms, want 138 ms: each round trip from its press to the delivery of its last step", result["took"])
	}
	deliveries, ok := result["deliveries"].(map[string][]int64)
	want := map[string][]int64{"press": {5, 5}, "step": {5, 5, 5, 5, 5, 5, 5, 5}, "release": {5, 5}}
	if !ok || !reflect.DeepEqual(deliveries, want) {
		t.Fatalf("native drag deliveries %#v, want the 5 ms of each press, step and release %v", result["deliveries"], want)
	}
}

// contract: diagnostics.drag.native-delivers-pointer-gesture
func TestANativeDragPressesOnlyAfterTheWindowPresentedItsLayout(t *testing.T) {
	// The window answers late on the clock of the check, which only the answers move: each press must follow the answer, and
	// took leaves the waits out.
	const late = 40 * time.Millisecond
	var now time.Duration
	clock := func() time.Duration { return now }
	var events []string
	answers := 0
	result, err := nativeDrag(dragPlan{Axis: "x", Line: 3, DX: 20, MS: 32, Times: 3}, point{X: 100, Y: 50}, clock,
		func(input PointerInput) error {
			events = append(events, input.Phase)
			return nil
		}, periodicStep(&now, 16*time.Millisecond, nil), func() error {
			now += late
			answers++
			events = append(events, fmt.Sprintf("presented %d", answers))
			return nil
		})
	if err != nil {
		t.Fatalf("native drag: %v", err)
	}
	trip := func(answer int) []string {
		return []string{"move", fmt.Sprintf("presented %d", answer), "down", "drag", "drag", "drag", "drag", "up"}
	}
	want := append(append(trip(1), trip(2)...), trip(3)...)
	if !reflect.DeepEqual(events, want) {
		t.Fatalf("native drag with a late window delivered\n%s\nwant\n%s", strings.Join(events, "\n"), strings.Join(want, "\n"))
	}
	waits, ok := result["pressWaits"].([]int64)
	if !ok || len(waits) != 3 {
		t.Fatalf("native drag pressWaits %#v, want the wait before each of the 3 presses", result["pressWaits"])
	}
	for i, wait := range waits {
		if wait != late.Milliseconds() {
			t.Fatalf("native drag pressWaits[%d] = %d ms, want the %d ms the window took to answer", i, wait, late.Milliseconds())
		}
	}
	// Three round trips of four steps of 16 ms each; the waits are not in took.
	if took, ok := result["took"].(int64); !ok || took != 192 {
		t.Fatalf("native drag took %#v ms, want 192 ms of steps without the waits", result["took"])
	}

	// A wait that fails delivers no press.
	events = nil
	var waitNow time.Duration
	_, err = nativeDrag(dragPlan{Axis: "x", Line: 3, DX: 20, MS: 32, Times: 2}, point{X: 100, Y: 50}, func() time.Duration { return waitNow },
		func(input PointerInput) error {
			events = append(events, input.Phase)
			return nil
		}, periodicStep(&waitNow, 16*time.Millisecond, nil), func() error {
			if slices.Contains(events, "up") {
				return errors.New("the window did not present within 10s")
			}
			return nil
		})
	if err == nil || err.Error() != "native drag wait before the press of round trip 2: the window did not present within 10s" {
		t.Fatalf("native drag with a failing wait: error %v", err)
	}
	if !reflect.DeepEqual(events, []string{"move", "down", "drag", "drag", "drag", "drag", "up", "move"}) {
		t.Fatalf("native drag with a failing wait delivered %v, want the first round trip and the move before the second press", events)
	}
}

// contract: diagnostics.drag.native-delivers-pointer-gesture
func TestStepPeriodFollowsTheRefreshRateOfTheWindowAndAssumesNone(t *testing.T) {
	sixty, oneTwenty := 60, 120
	for _, test := range []struct {
		rate *int
		want time.Duration
	}{{&sixty, time.Second / 60}, {&oneTwenty, time.Second / 120}} {
		if got, err := stepPeriod(test.rate); err != nil || got != test.want {
			t.Fatalf("stepPeriod(%d) = %v, %v; want %v", *test.rate, got, err, test.want)
		}
	}
	if _, err := stepPeriod(nil); err == nil || err.Error() != "the window is on no display with a refresh rate" {
		t.Fatalf("stepPeriod(nil) error %v, want the window is on no display with a refresh rate", err)
	}
}

// The method that makes a covered window draw its regions is a diagnostic method.
// contract: diagnostics.window.draw-covered.is-declared
func TestDrawCoveredIsADiagnosticMethod(t *testing.T) {
	if _, found := diagnosticMethods["diagnostics.window.draw-covered"]; !found {
		t.Fatal("diagnostics.window.draw-covered is not a diagnostic method")
	}
}

// The method that closes the connection to a persistent service is a diagnostic method, and it refuses a sidecar that is not declared.
// contract: diagnostics.sidecar.disconnect.is-declared
func TestSidecarDisconnectIsADiagnosticMethod(t *testing.T) {
	if _, found := diagnosticMethods["diagnostics.sidecar.disconnect"]; !found {
		t.Fatal("diagnostics.sidecar.disconnect is not a diagnostic method")
	}
	sidecars, err := NewSidecars(nil, t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	if err := sidecars.Disconnect("absent"); err == nil || err.Error() != "sidecar absent is not declared" {
		t.Fatalf("the disconnect of an undeclared sidecar answered %v", err)
	}
}

// contract: recording.drag.layout-trace-after-settle
func TestRecordedDragStopsItsLayoutTraceAfterTheLastLayoutIsPresented(t *testing.T) {
	var order []string
	result, err := stopAfterSettled(func() (int, error) {
		order = append(order, "settle")
		return 1, nil
	}, func() error {
		order = append(order, "stop")
		return nil
	})
	if result != 1 || err != nil || !reflect.DeepEqual(order, []string{"settle", "stop"}) {
		t.Fatalf("result %d, error %v, order %v; want 1, nil, [settle stop]", result, err, order)
	}

	order = nil
	_, err = stopAfterSettled(func() (int, error) {
		order = append(order, "settle")
		return 0, errors.New("the drag was not presented")
	}, func() error {
		order = append(order, "stop")
		return nil
	})
	if err == nil || err.Error() != "the drag was not presented" || !reflect.DeepEqual(order, []string{"settle", "stop"}) {
		t.Fatalf("error %v, order %v; want the drag error and the trace stopped after it", err, order)
	}
}

// A drag answers whatever happened to its recording: the recording is the log of the drag, so what failed of it is told in
// captureError, and the steps and the layout trace are in every result.
// contract: recording.drag.recording-failure-is-told
func TestARecordedDragTellsWhatFailedOfItsRecording(t *testing.T) {
	window := 7
	traced := []map[string]any{{"ticket": 1}}
	ticks := []float64{1, 2}
	rates := []int{60, 120}
	refreshes := [][2]float64{{1.5, 0.9}, {2.5, 1.9}}
	cases := []struct {
		name     string
		recorded dragRecording
		want     map[string]any
	}{
		{"a drag without a recording", dragRecording{},
			map[string]any{"took": 100, "ticks": ticks, "rates": rates, "refreshes": refreshes, "layouts": traced}},
		{"a recording that did not start", dragRecording{failure: "the recording did not start: no window"},
			map[string]any{"took": 100, "ticks": ticks, "rates": rates, "refreshes": refreshes, "layouts": traced, "captureError": "the recording did not start: no window"}},
		{"a recording that started", dragRecording{frames: "/frames", window: &window},
			map[string]any{"took": 100, "ticks": ticks, "rates": rates, "refreshes": refreshes, "layouts": traced, "frames": "/frames", "window": 7}},
	}
	for _, c := range cases {
		got := recordedDragResult(map[string]any{"took": 100}, ticks, rates, refreshes, traced, c.recorded)
		if !reflect.DeepEqual(got, c.want) {
			t.Fatalf("%s: result %#v, want %#v", c.name, got, c.want)
		}
	}
}

// contract: diagnostics.capture-wait.ends-with-the-connection
func TestTheEndOfTheConnectionEndsTheCaptureWaitsOnlyWhileItsRequestRuns(t *testing.T) {
	conn := endpointConnection(t)
	ended := 0
	remove := conn.onClose(func() { ended++ })
	conn.close("the requester closed")
	remove()
	if ended != 1 {
		t.Fatalf("the end of the connection while its request runs ended %d waits, want 1", ended)
	}

	returnedConn := endpointConnection(t)
	lateEnds := 0
	removeReturned := returnedConn.onClose(func() { lateEnds++ })
	removeReturned()
	returnedConn.close("the requester closed")
	if lateEnds != 0 {
		t.Fatalf("the end of the connection after the request returned ended %d waits", lateEnds)
	}
}

// contract: diagnostics.drag.steps-carry-their-refresh
func TestEachStepCarriesTheRefreshThatPacedIt(t *testing.T) {
	// Each refresh answers the time of the refresh after it and the time at which the main thread ran its callback, which comes late
	// at the third refresh: each step carries the refresh that paced it, so a late step tells a late callback from a late refresh.
	answers := []refreshTimes{{Target: 16.7, Callback: 0.2}, {Target: 33.3, Callback: 16.9}, {Target: 50, Callback: 45.1},
		{Target: 66.7, Callback: 50.3}}
	now := time.Duration(0)
	waited := 0
	refresh := func() (refreshTimes, error) {
		answer := answers[waited%len(answers)]
		answer.Target += float64(waited/len(answers)) * 66.7
		answer.Callback += float64(waited/len(answers)) * 66.7
		waited++
		now = time.Duration(answer.Callback * float64(time.Millisecond))
		return answer, nil
	}
	rateOf := func() (*int, error) { rate := 60; return &rate, nil }
	var ticks []dragTick
	sendLegs(dragPlan{MS: 50, Times: 1}, refresh, rateOf, func() time.Duration { return now },
		func(tick dragTick) { ticks = append(ticks, tick) })
	if len(ticks) != waited || len(ticks) < len(answers) {
		t.Fatalf("%d steps for %d refresh waits, want one step per refresh and at least %d", len(ticks), waited, len(answers))
	}
	for i, tick := range ticks {
		want := answers[i%len(answers)]
		want.Target += float64(i/len(answers)) * 66.7
		want.Callback += float64(i/len(answers)) * 66.7
		if tick.refresh != want {
			t.Fatalf("step %d carries the refresh %+v, want %+v, the refresh that paced it", i, tick.refresh, want)
		}
	}
}

// contract: diagnostics.drag.page-legs-follow-the-refresh-rate
func TestAPageStepIsSentAtTheNextDisplayRefreshAfterTheStepBefore(t *testing.T) {
	// The refreshes come at uneven times, as on a display whose rate changes or whose callback came late, and the read of the rate
	// takes time: each step is sent at its refresh and at no other time.
	refreshes := []time.Duration{8 * time.Millisecond, 25 * time.Millisecond, 33 * time.Millisecond, 50 * time.Millisecond,
		58 * time.Millisecond, 66 * time.Millisecond}
	now := time.Duration(0)
	waited := 0
	refresh := func() (refreshTimes, error) {
		if waited < len(refreshes) {
			now = refreshes[waited]
		} else {
			now += 8 * time.Millisecond
		}
		waited++
		return refreshTimes{}, nil
	}
	rateOf := func() (*int, error) { rate := 120; return &rate, nil }
	var sent []time.Duration
	sendLegs(dragPlan{MS: 50, Times: 1}, refresh, rateOf, func() time.Duration { return now },
		func(tick dragTick) { sent = append(sent, now) })
	if len(sent) != waited {
		t.Fatalf("%d steps for %d refresh waits, want one step per refresh", len(sent), waited)
	}
	for i, at := range sent[:len(refreshes)] {
		if at != refreshes[i] {
			t.Fatalf("step %d was sent at %v, want its refresh %v (%v)", i, at, refreshes[i], sent)
		}
	}
}

// contract: diagnostics.drag.page-legs-follow-the-refresh-rate
func TestPageLegsCarryTheRefreshRateReadAtEachStep(t *testing.T) {
	reads := 0
	rateOf := func() (*int, error) {
		reads++
		rate := 60
		if reads > 3 {
			rate = 120
		}
		return &rate, nil
	}
	now := time.Duration(0)
	refresh := func() (refreshTimes, error) {
		// The display refreshes at the rate that the next read answers.
		if reads >= 3 {
			now += time.Second / 120
		} else {
			now += time.Second / 60
		}
		return refreshTimes{}, nil
	}
	var ticks []dragTick
	sendLegs(dragPlan{MS: 50, Times: 1}, refresh, rateOf, func() time.Duration { return now },
		func(tick dragTick) { ticks = append(ticks, tick) })
	if len(ticks) < 4 {
		t.Fatalf("%d ticks, want a leg longer than three steps", len(ticks))
	}
	lasts := 0
	for i, tick := range ticks {
		if tick.Error != "" {
			t.Fatalf("step %d failed: %s", i, tick.Error)
		}
		// Each step carries the rate read after its refresh, which the result of the drag reports with its time.
		if want := map[bool]int{true: 60, false: 120}[i < 3]; tick.rate != want {
			t.Fatalf("step %d carries the rate %d, want %d, the rate read at that step", i, tick.rate, want)
		}
		if tick.Last {
			lasts++
			if tick.Fraction != 1 {
				t.Fatalf("the last step of the leg reached %v, want 1", tick.Fraction)
			}
		} else if tick.Fraction <= 0 || tick.Fraction >= 1 {
			t.Fatalf("step %d reached %v of its leg, want a fraction between 0 and 1", i, tick.Fraction)
		}
	}
	if lasts != 2 {
		t.Fatalf("%d steps ended a leg, want one per leg of the round trip (2)", lasts)
	}

	var failedWait []dragTick
	sendLegs(dragPlan{MS: 50, Times: 1}, func() (refreshTimes, error) { return refreshTimes{}, errors.New("the window is on no screen") },
		func() (*int, error) { t.Fatal("a failed refresh wait must not read the rate"); return nil, nil },
		func() time.Duration { return 0 }, func(tick dragTick) { failedWait = append(failedWait, tick) })
	if len(failedWait) != 1 || failedWait[0].Error != "the window is on no screen" {
		t.Fatalf("ticks after a failed refresh wait %v, want one error tick carrying the wait error", failedWait)
	}

	var failed []dragTick
	sendLegs(dragPlan{MS: 50, Times: 1}, func() (refreshTimes, error) { return refreshTimes{}, nil }, func() (*int, error) { return nil, errors.New("no window facts") },
		func() time.Duration { return 0 }, func(tick dragTick) { failed = append(failed, tick) })
	if len(failed) != 1 || failed[0].Error != "no window facts" {
		t.Fatalf("ticks after a failed read %v, want one error tick carrying the read error", failed)
	}

	var unpaced []dragTick
	sendLegs(dragPlan{MS: 50, Times: 1}, func() (refreshTimes, error) { return refreshTimes{}, nil }, func() (*int, error) { return nil, nil },
		func() time.Duration { return 0 }, func(tick dragTick) { unpaced = append(unpaced, tick) })
	if len(unpaced) != 1 || unpaced[0].Error != "the window is on no display with a refresh rate" {
		t.Fatalf("ticks without a refresh rate %v, want one error tick naming the missing display rate", unpaced)
	}
}

// The fixture project is <config-dir>/test-project, or the root that the request names, which a check gives every host so that the
// path that the settings show has the same text on each of them (docs/spec/endpoint.md).
// contract: diagnostics.fixture.takes-an-absolute-root
func TestTheFixtureProjectTakesTheAbsoluteRootOfTheRequest(t *testing.T) {
	directory := "/config/soksak-check-app"
	cases := []struct {
		params, root, failure string
	}{
		{`{}`, "/config/soksak-check-app/test-project", ""},
		{`{"root":"/config/design-project"}`, "/config/design-project", ""},
		{`{"root":"design-project"}`, "", "diagnostics.fixture root must be an absolute path without . or .. parts"},
		{`{"root":"/config/../design-project"}`, "", "diagnostics.fixture root must be an absolute path without . or .. parts"},
		{`{"root":"/config/design-project/"}`, "", "diagnostics.fixture root must be an absolute path without . or .. parts"},
		{`{"root":7}`, "", "diagnostics.fixture root must be an absolute path without . or .. parts"},
	}
	for _, c := range cases {
		root, err := fixtureRoot(directory, json.RawMessage(c.params))
		failure := ""
		if err != nil {
			failure = err.Error()
		}
		if root != c.root || failure != c.failure {
			t.Errorf("fixtureRoot of %s = %q, %q; want %q, %q", c.params, root, failure, c.root, c.failure)
		}
	}
}

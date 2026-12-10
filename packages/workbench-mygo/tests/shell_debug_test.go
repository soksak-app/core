// The debug view of a window: what the host calls answer reaches the dialog, and the commands of the view change it
// (docs/spec/debug.md).
package workbench_test

import (
	"context"
	"encoding/base64"
	"encoding/json"
	"errors"
	"fmt"
	"image/color"
	"math"
	"slices"
	"strings"
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

const debugStateText = `{"time":"t","host":"mygo","versions":{"core":"1","os":"26.1","installed":{}},"workbench":[],"windows":[]}`

// debugHost answers the debug host calls: the files by path, and the pages of logQuery in order.
type debugHost struct {
	files    map[string]string
	pages    []string
	queries  []map[string]any
	records  []string
	captures []string
	saved    []string
	texts    []string
	failing  map[string]error
	saveAll  string
	// follows are the states of the calls debugFollow, in order.
	follows []bool
}

// fixtureElements are the elements of the tester of a fixture, which is made after its shell.
type fixtureElements struct{ f *shellFixture }

func (e fixtureElements) ElementTree() ([]ui.ElementNode, error) {
	// The element tree of a window refuses a read inside the view function, where the frame is being built (ui.Content.ElementTree).
	if e.f.inView {
		return nil, errors.New("ui: the element tree was asked for inside the view function, while the frame builds")
	}
	e.f.treeReads++
	tree := e.f.tester.ElementTree()
	if e.f.treeEdit != nil {
		e.f.treeEdit(tree)
	}
	return tree, nil
}

func (e fixtureElements) ActElement(id uint64, action ui.Actions, text string) error {
	return drawnElements{e.f.tester}.ActElement(id, action, text)
}

func logRow(seq, ts int) string {
	return fmt.Sprintf(`{"role":"app","boot":"b1","file":"f","offset":0,"event":{"ts_us":%d,"seq":%d,"level":"info","layer":"workbench","event":"step","surface":"s1","cids":["c1","c2"],"fields":{"z":1,"a":"text"}}}`, ts, seq)
}

func logPage(next string, rows ...int) string {
	return rejectingLogPage(nil, next, rows...)
}

// rejectingLogPage is a page of logQuery whose query left out the files of another schema number with the errors of rejected.
func rejectingLogPage(rejected []string, next string, rows ...int) string {
	parts := make([]string, len(rows))
	for index, seq := range rows {
		parts[index] = logRow(seq, seq*1000)
	}
	encoded, err := json.Marshal(append([]string{}, rejected...))
	if err != nil {
		panic(err)
	}
	return fmt.Sprintf(`{"rows":[%s],"next":%s,"tail":{"app-b1":%d},"scanned":{},"rejected":%s}`, strings.Join(parts, ","), next, slices.Max(append(rows, 0)), encoded)
}

func (h *debugHost) serve(table map[string]workbench.HostCall) {
	failure := func(name string) error { return h.failing[name] }
	table["debugRecord"] = func(_ context.Context, argument json.RawMessage) (any, error) {
		h.records = append(h.records, string(argument))
		result := map[string]any{"path": "logs/state-b.json"}
		if h.captures != nil {
			result["captures"] = h.captures
		}
		return result, failure("debugRecord")
	}
	table["debugFiles"] = func(context.Context, json.RawMessage) (any, error) {
		entries := []map[string]any{}
		for _, path := range slices.Sorted(mapKeys(h.files)) {
			entries = append(entries, map[string]any{"path": path, "size": len(h.files[path]), "modified": 1})
		}
		return entries, failure("debugFiles")
	}
	table["debugRead"] = func(_ context.Context, argument json.RawMessage) (any, error) {
		var request struct{ Path string }
		if err := json.Unmarshal(argument, &request); err != nil {
			return nil, err
		}
		text, found := h.files[request.Path]
		if !found {
			return nil, errors.New("no file " + request.Path)
		}
		if strings.HasSuffix(request.Path, ".png") {
			image := "data:image/png;base64," + base64.StdEncoding.EncodeToString([]byte(text))
			return map[string]any{"path": request.Path, "size": len(text), "kind": "image", "text": "", "image": image}, nil
		}
		return map[string]any{"path": request.Path, "size": len(text), "kind": "text", "text": text}, nil
	}
	table["logQuery"] = func(_ context.Context, argument json.RawMessage) (any, error) {
		var query map[string]any
		if err := json.Unmarshal(argument, &query); err != nil {
			return nil, err
		}
		h.queries = append(h.queries, query)
		if err := failure("logQuery"); err != nil {
			return nil, err
		}
		page := h.pages[0]
		h.pages = h.pages[1:]
		return json.RawMessage(page), nil
	}
	table["debugFollow"] = func(_ context.Context, argument json.RawMessage) (any, error) {
		var request struct{ Following bool }
		if err := json.Unmarshal(argument, &request); err != nil {
			return nil, err
		}
		h.follows = append(h.follows, request.Following)
		return nil, failure("debugFollow")
	}
	table["debugSave"] = func(_ context.Context, argument json.RawMessage) (any, error) {
		h.saved = append(h.saved, string(argument))
		return map[string]any{"saved": "/saved"}, failure("debugSave")
	}
	table["debugSaveText"] = func(_ context.Context, argument json.RawMessage) (any, error) {
		var request struct{ Name, Text string }
		if err := json.Unmarshal(argument, &request); err != nil {
			return nil, err
		}
		h.texts = append(h.texts, request.Text)
		return map[string]any{"saved": "/saved"}, nil
	}
	table["debugSaveAll"] = func(context.Context, json.RawMessage) (any, error) {
		return map[string]any{"saved": h.saveAll, "total": 2048}, nil
	}
}

func mapKeys(files map[string]string) func(yield func(string) bool) {
	return func(yield func(string) bool) {
		for path := range files {
			if !yield(path) {
				return
			}
		}
	}
}

func (f *shellFixture) status(name string) string {
	f.t.Helper()
	value, err := f.shell.Registry().Read(name)
	if err != nil {
		f.t.Fatal(err)
	}
	encoded, err := json.Marshal(value)
	if err != nil {
		f.t.Fatal(err)
	}
	return string(encoded)
}

// later runs a command that may answer in a later step and returns its failure.
func (f *shellFixture) later(name string, params any) error {
	f.t.Helper()
	raw, err := json.Marshal(params)
	if err != nil {
		f.t.Fatal(err)
	}
	var failed error
	f.shell.Registry().RunLater(name, raw, func(_ any, err error) { failed = err })
	f.flush()
	return failed
}

// flush runs the steps and the frames of a command that may show an error, which settle does not accept.
func (f *shellFixture) flush() {
	f.t.Helper()
	f.pending.drain(f.t)
	f.tester.Frame()
	f.pending.drain(f.t)
	f.tester.Frame()
}

func (f *shellFixture) do(name string, params any) {
	f.t.Helper()
	if err := f.later(name, params); err != nil {
		f.t.Fatal(err)
	}
	f.settle()
}

func debugShell(t *testing.T) (*shellFixture, *surfaceHost) {
	t.Helper()
	f, stored := surfaceShell(t)
	stored.debug.files = map[string]string{"logs/app.log": "first line", "logs/state-a.json": debugStateText, "logs/state-b.json": debugStateText}
	f.do("core.debug.open", nil)
	return f, stored
}

func TestTheHelpMenuOpensTheDebugView(t *testing.T) {
	f, stored := surfaceShell(t)
	stored.debug.files = map[string]string{"logs/app.log": "first line"}
	f.shell.Event("menu-command", []any{map[string]any{"name": "core.debug.open"}})
	f.settle()
	if !f.tester.HasText("logs/app.log") {
		t.Fatalf("no file in %q", f.tester.Texts())
	}
	status := f.status("core.debug")
	if !strings.Contains(status, `"open":true`) || !strings.Contains(status, `"recorded":"logs/state-b.json"`) {
		t.Fatalf("the status is %s", status)
	}
	if screen := f.status("core.screen"); !strings.Contains(screen, `"modal":"debug"`) {
		t.Fatalf("the screen is %s", screen)
	}
	if len(stored.debug.records) != 1 || !strings.Contains(stored.debug.records[0], `"name":"core.debug"`) {
		t.Fatalf("the record is %v", stored.debug.records)
	}
	f.audit()
	f.run("core.debug.close", nil)
	if f.tester.HasText("logs/app.log") {
		t.Fatal("the closed view is drawn")
	}
}

func TestDebugStatusExposesExactHostCaptureOwnership(t *testing.T) {
	f, stored := surfaceShell(t)
	captures := []string{"/config/logs/captures/still-main-1/window.png", "/config/logs/captures/still-project-2/window.png"}
	stored.debug.captures = captures
	f.do("core.debug.open", nil)
	var status struct {
		Captures []string `json:"captures"`
	}
	if err := json.Unmarshal([]byte(f.status("core.debug")), &status); err != nil {
		t.Fatal(err)
	}
	if !slices.Equal(status.Captures, captures) {
		t.Fatalf("capture ownership differs: %s", f.status("core.debug"))
	}
}

func TestNewDebugRecordClearsPreviousCaptureOwnership(t *testing.T) {
	f, stored := surfaceShell(t)
	stored.debug.captures = []string{"/config/logs/captures/still-main-1/window.png"}
	f.do("core.debug.open", nil)
	f.do("core.debug.close", nil)
	stored.debug.captures = nil
	f.do("core.debug.open", nil)
	if !strings.Contains(f.status("core.debug"), `"captures":[]`) {
		t.Fatalf("a host with no captures must publish an empty array: %s", f.status("core.debug"))
	}
	f.do("core.debug.close", nil)
	stored.debug.failing = map[string]error{"debugRecord": errors.New("recording failed")}
	if err := f.later("core.debug.open", nil); err != nil {
		t.Fatal(err)
	}
	if status := f.status("core.debug"); !strings.Contains(status, `"captures":[]`) || !strings.Contains(status, "record: recording failed") {
		t.Fatalf("failed recording retained captures or lost its error: %s", status)
	}
}

func TestAFailedStepOfOpeningIsShownAndTheNextStepRuns(t *testing.T) {
	f, stored := surfaceShell(t)
	stored.debug.files = map[string]string{"logs/app.log": "first line"}
	stored.debug.failing = map[string]error{"debugRecord": errors.New("no state")}
	if err := f.later("core.debug.open", nil); err != nil {
		t.Fatal(err)
	}
	if !showsError(f.tester, "record: no state") || !f.tester.HasText("logs/app.log") {
		t.Fatalf("the view shows %q", f.tester.Texts())
	}
}

func TestSettingsCloseTheDebugView(t *testing.T) {
	f, _ := debugShell(t)
	f.run("core.settings.open", nil)
	if status := f.status("core.debug"); !strings.Contains(status, `"open":false`) {
		t.Fatalf("the status is %s", status)
	}
	f.do("core.debug.open", nil)
	if screen := f.status("core.screen"); !strings.Contains(screen, `"modal":"debug"`) {
		t.Fatalf("the screen is %s", screen)
	}
}

// TestTheLengthOfAViewedTextCountsItsCharacters checks that the length of a shown text is its number of characters, Unicode scalar
// values (docs/spec/debug.md#status): a character outside the basic plane, a space and a word of four letters are 6 characters.
func TestTheLengthOfAViewedTextCountsItsCharacters(t *testing.T) {
	f, stored := debugShell(t)
	stored.debug.files["logs/wide.log"] = "\U0001F600 line"
	f.do("core.debug.view", map[string]string{"path": "logs/wide.log"})
	if status := f.status("core.debug"); !strings.Contains(status, `"kind":"text","length":6,"loaded":true`) {
		t.Fatalf("the status is %s", status)
	}
}

func TestViewShowsATextFileAndListReturns(t *testing.T) {
	f, _ := debugShell(t)
	f.do("core.debug.view", map[string]string{"path": "logs/app.log"})
	if !f.tester.HasText("first line") {
		t.Fatalf("no text in %q", f.tester.Texts())
	}
	if status := f.status("core.debug"); !strings.Contains(status, `"viewing":{"path":"logs/app.log","size":10,"truncated":false,"kind":"text","length":10,"loaded":true}`) {
		t.Fatalf("the status is %s", status)
	}
	f.run("core.debug.list", nil)
	if f.tester.HasText("first line") {
		t.Fatal("the list still shows the file")
	}
}

func TestViewOfAnUnknownFileIsShown(t *testing.T) {
	f, _ := debugShell(t)
	if err := f.later("core.debug.view", map[string]string{"path": "logs/none"}); err == nil {
		t.Fatal("the read did not fail")
	}
	if !showsError(f.tester, "view: no file logs/none") {
		t.Fatalf("the view shows %q", f.tester.Texts())
	}
}

func TestViewShowsAnImageOfTheDataURL(t *testing.T) {
	f, stored := debugShell(t)
	stored.debug.files["logs/captures/a.png"] = string(onePixel(t))
	f.do("core.debug.view", map[string]string{"path": "logs/captures/a.png"})
	// The image is decoded before the view shows it, so the status reports it loaded at once.
	if status := f.status("core.debug"); !strings.Contains(status, `"kind":"image","length":0,"loaded":true`) {
		t.Fatalf("the status is %s", status)
	}
	positional(t, f.tester, "core.debug.image", 0)
}

func TestACommandOfAClosedViewIsRefused(t *testing.T) {
	f, _ := surfaceShell(t)
	for name, params := range map[string]map[string]string{
		"core.debug.view": {"path": "x"}, "core.debug.state": {"path": "x"}, "core.debug.timeline": {}, "core.debug.save": {"path": "x"},
	} {
		if err := f.later(name, params); err == nil || err.Error() != "the debug view is not open" {
			t.Errorf("%s fails with %v", name, err)
		}
	}
	if err := f.later("core.debug.timeline.follow", map[string]bool{"on": true}); err == nil {
		t.Error("follow ran")
	}
}

func TestStateShowsTheTreeAndComparesAnotherFile(t *testing.T) {
	f, stored := debugShell(t)
	stored.debug.files["logs/state-b.json"] = strings.Replace(debugStateText, `"core":"1"`, `"core":"2"`, 1)
	f.do("core.debug.open", nil)
	f.do("core.debug.state", map[string]string{"path": "logs/state-a.json"})
	f.do("core.debug.state.compare", map[string]string{"with": "logs/state-b.json"})
	status := f.status("core.debug")
	if !strings.Contains(status, `"with":"logs/state-b.json","differences":1`) {
		t.Fatalf("the status is %s", status)
	}
	if !f.tester.HasText(`versions.core: "1" -> "2"`) {
		t.Fatalf("no difference in %q", f.tester.Texts())
	}
	f.do("core.debug.state.compare", map[string]string{"with": ""})
	if status := f.status("core.debug"); !strings.Contains(status, `"with":null,"differences":0`) {
		t.Fatalf("the status is %s", status)
	}
	if err := f.later("core.debug.state.compare", map[string]string{"with": "logs/state-a.json"}); err == nil {
		t.Fatal("the shown file compared with itself")
	}
	if err := f.later("core.debug.state", map[string]string{"path": "logs/app.log"}); err == nil {
		t.Fatal("a file outside the state files was shown")
	}
}

func timelineShell(t *testing.T, pages ...string) (*shellFixture, *surfaceHost) {
	t.Helper()
	f, stored := debugShell(t)
	stored.debug.pages = pages
	f.do("core.debug.timeline", nil)
	return f, stored
}

func TestTheTimelineDrawsTheNewestPageAsLines(t *testing.T) {
	f, stored := timelineShell(t, logPage("null", 2, 1))
	query := stored.debug.queries[0]
	if query["channel"] != "other" || query["level"] != "trace" || query["order"] != "desc" || query["limit"] != float64(500) || query["layer"] != nil {
		t.Fatalf("the query is %v", query)
	}
	want := `1970-01-01T00:00:00.001000Z info workbench step surface=s1 cids=c1,c2 z=1 a="text"`
	if !f.tester.HasText(want) {
		t.Fatalf("no line %q in %q", want, f.tester.Texts())
	}
	if status := f.status("core.debug"); !strings.Contains(status, `"following":true,"appended":0,"held":2`) {
		t.Fatalf("the status is %s", status)
	}
}

func TestANoticeOfAnEventFileAppendsWhatGrewOnce(t *testing.T) {
	f, stored := timelineShell(t, logPage("null", 2, 1))
	stored.debug.pages = []string{logPage("null", 2, 3)}
	f.shell.Event("debug-log-changed", []any{map[string]any{"path": "logs/app-b1.jsonl"}})
	f.settle()
	query := stored.debug.queries[1]
	if query["order"] != "asc" || query["since"] == nil {
		t.Fatalf("the query is %v", query)
	}
	if status := f.status("core.debug"); !strings.Contains(status, `"appended":1,"held":3`) {
		t.Fatalf("the status is %s", status)
	}
	// The status names the positions of the first page and of the last read, so the appended rows are the rows between them.
	if status := f.status("core.debug"); !strings.Contains(status, `"start":{"app-b1":2},"tail":{"app-b1":3}`) {
		t.Fatalf("the status is %s", status)
	}
	f.shell.Event("debug-log-changed", []any{map[string]any{"path": "logs/other.txt"}})
	f.settle()
	if len(stored.debug.queries) != 2 {
		t.Fatalf("a file that is no event file asked %v", stored.debug.queries)
	}
}

// Only a window that follows receives the notices of the event log (docs/spec/debug.md#files), so the view tells the host each
// start and stop of following: the shown timeline, a stop and a resume, the list of files, and the close of the view.
// contract: debug.follow.view-tells-whether-it-follows
func TestTheViewTellsTheHostWhetherItFollows(t *testing.T) {
	// The pages answer the shown timeline, the read of what grew when following resumes, and the timeline shown again.
	f, stored := timelineShell(t, logPage("null", 1), logPage("null", 1), logPage("null", 1))
	f.do("core.debug.timeline.follow", map[string]bool{"on": false})
	f.do("core.debug.timeline.follow", map[string]bool{"on": true})
	f.do("core.debug.list", nil)
	f.do("core.debug.timeline", nil)
	f.do("core.debug.close", nil)
	if want := []bool{true, false, true, false, true, false}; !slices.Equal(stored.debug.follows, want) {
		t.Fatalf("the view told the host %v, want %v", stored.debug.follows, want)
	}
}

func TestARefusedFollowCallIsShownInTheView(t *testing.T) {
	f, stored := debugShell(t)
	stored.debug.pages = []string{logPage("null", 1)}
	stored.debug.failing = map[string]error{"debugFollow": errors.New("refused")}
	if err := f.later("core.debug.timeline", nil); err != nil {
		t.Fatal(err)
	}
	if shown := f.shownRecords(); !slices.Equal(shown, []shownRecord{{"debug", "follow: refused"}}) {
		t.Fatalf("the shell showed %v, want the refused follow call", shown)
	}
	if status := f.status("core.debug"); !strings.Contains(status, `"error":"follow: refused"`) {
		t.Fatalf("the status is %s", status)
	}
}

func TestAFailedFollowStopsFollowing(t *testing.T) {
	f, stored := timelineShell(t, logPage("null", 1))
	stored.debug.failing = map[string]error{"logQuery": errors.New("no log")}
	f.shell.Event("debug-log-changed", []any{map[string]any{"path": "logs/app-b1.jsonl"}})
	f.flush()
	status := f.status("core.debug")
	if !strings.Contains(status, `"following":false`) || !strings.Contains(status, `"error":"follow: no log"`) {
		t.Fatalf("the status is %s", status)
	}
}

// A file of another schema number is left out of the query, and the timeline shows the rows of the other files and, through the error
// display, the line rejected: <error> for each such file of the last page (docs/spec/debug.md#timeline).
func TestTheTimelineShowsEachRejectedFileOfTheLastPage(t *testing.T) {
	rejected := "logs/app-b0.jsonl: schema 2 is not 3"
	f, stored := debugShell(t)
	stored.debug.pages = []string{rejectingLogPage([]string{rejected}, "null", 1)}
	if err := f.later("core.debug.timeline", nil); err != nil {
		t.Fatal(err)
	}
	row := `1970-01-01T00:00:00.001000Z info workbench step surface=s1 cids=c1,c2 z=1 a="text"`
	if !f.tester.HasText(row) {
		t.Fatalf("no line %q in %q", row, f.tester.Texts())
	}
	if shown := f.shownRecords(); !slices.Equal(shown, []shownRecord{{"debug", "rejected: " + rejected}}) {
		t.Fatalf("the shell showed %v, want the rejected file", shown)
	}
	// A page without a rejected file leaves the error display.
	stored.debug.pages = []string{logPage("null", 1, 2)}
	f.shell.Event("debug-log-changed", []any{map[string]any{"path": "logs/app-b1.jsonl"}})
	f.flush()
	if f.tester.HasText("rejected: " + rejected) {
		t.Fatalf("the rejected line of an earlier page stays in %q", f.tester.Texts())
	}
	// A page of the host without the rejected files is refused.
	stored.debug.pages = []string{`{"rows":[],"next":null,"tail":{"app-b1":2},"scanned":{}}`}
	want := "the host answered a page without rows, a tail and the rejected files"
	if err := f.later("core.debug.timeline", nil); err == nil || !strings.Contains(err.Error(), want) {
		t.Fatalf("the page without the rejected files gave %v, want %q", err, want)
	}
}

func TestOlderPutsThePageInFrontOfTheRows(t *testing.T) {
	cursor := `{"ts_us":3000,"role":"app","boot":"b1","seq":3}`
	f, stored := timelineShell(t, logPage(cursor, 5, 4), logPage("null", 3, 2))
	f.do("core.debug.timeline.older", nil)
	after, _ := stored.debug.queries[1]["after"].(map[string]any)
	if after["seq"] != float64(4) || stored.debug.queries[1]["limit"] != float64(500) {
		t.Fatalf("the query is %v", stored.debug.queries[1])
	}
	if status := f.status("core.debug"); !strings.Contains(status, `"held":4,"older":false`) {
		t.Fatalf("the status is %s", status)
	}
}

func TestTheFilterAsksForTheNewestPageWithItsMembers(t *testing.T) {
	f, stored := timelineShell(t, logPage("null", 1), logPage("null", 1))
	f.do("core.debug.timeline.filter", map[string]string{"text": "step", "from": "2026-10-08T22:53:20.5Z"})
	query := stored.debug.queries[1]
	if query["text"] != "step" || query["from_us"] != float64(1791500000500000) {
		t.Fatalf("the query is %v", query)
	}
	if status := f.status("core.debug"); !strings.Contains(status, `"text":"step"`) {
		t.Fatalf("the status is %s", status)
	}
}

func TestTheFilterRefusesWhatItDoesNotHold(t *testing.T) {
	f, _ := timelineShell(t, logPage("null", 1))
	for _, test := range []struct {
		change map[string]any
		want   string
	}{
		{map[string]any{"none": "x"}, "command core.debug.timeline.filter: unknown parameter none"},
		{map[string]any{}, "timeline filter needs channel, level, class, layer, text, event, event_prefix, surface, session, cid, run, from, to"},
		{map[string]any{"text": 1}, "invalid params for core.debug.timeline.filter"},
		{map[string]any{"from": "2026-02-30T00:00:00Z"}, `log query from "2026-02-30T00:00:00Z" is not a UTC time like 2026-10-08T22:53:20.123456Z`},
	} {
		if err := f.later("core.debug.timeline.filter", test.change); err == nil || err.Error() != test.want {
			t.Errorf("%v fails with %v, want %s", test.change, err, test.want)
		}
	}
}

func TestTheContextOfARowBringsItsNeighboursAsContext(t *testing.T) {
	f, stored := timelineShell(t, logPage("null", 3), logPage("null", 2, 3, 4))
	f.do("core.debug.timeline.context", map[string]int{"row": 0})
	query := stored.debug.queries[1]
	if query["earlier"] != float64(5) || query["later"] != float64(5) || query["around"] == nil {
		t.Fatalf("the query is %v", query)
	}
	if status := f.status("core.debug"); !strings.Contains(status, `"context":2`) {
		t.Fatalf("the status is %s", status)
	}
	if !f.tester.HasText(`  1970-01-01T00:00:00.002000Z info workbench step surface=s1 cids=c1,c2 z=1 a="text"`) {
		t.Fatalf("no context line in %q", f.tester.Texts())
	}
}

func TestTheSelectedRowsAreSavedInTimelineOrder(t *testing.T) {
	f, stored := timelineShell(t, logPage("null", 2, 1))
	f.run("core.debug.timeline.select", map[string]any{"row": 1, "selected": true})
	f.run("core.debug.timeline.select", map[string]any{"row": 0, "selected": true})
	f.do("core.debug.timeline.save", nil)
	lines := strings.Split(strings.TrimSpace(stored.debug.texts[0]), "\n")
	if len(lines) != 2 || !strings.HasPrefix(lines[0], "1970-01-01T00:00:00.001000Z") {
		t.Fatalf("saved %q", lines)
	}
	if status := f.status("core.debug"); !strings.Contains(status, `"action":"save-rows"`) || !strings.Contains(status, `"state":"done"`) {
		t.Fatalf("the status is %s", status)
	}
}

func TestASaveWithoutASelectedRowFails(t *testing.T) {
	f, _ := timelineShell(t, logPage("null", 1))
	if err := f.later("core.debug.timeline.save", nil); err == nil || err.Error() != "no timeline row is selected" {
		t.Fatalf("the save fails with %v", err)
	}
	if status := f.status("core.debug"); !strings.Contains(status, `"error":"save-rows: no timeline row is selected"`) {
		t.Fatalf("the status is %s", status)
	}
}

func TestSaveAllFollowsTheEventsOfTheHost(t *testing.T) {
	f, stored := debugShell(t)
	stored.debug.saveAll = "/saved/logs.tgz"
	f.do("core.debug.save-all", nil)
	if err := f.later("core.debug.save-all", nil); err == nil || !strings.Contains(err.Error(), "is running: /saved/logs.tgz") {
		t.Fatalf("the second save fails with %v", err)
	}
	f.shell.Event("debug-save-progress", []any{map[string]any{"saved": "/saved/logs.tgz", "written": 1024, "total": 2048}})
	f.flush()
	f.shell.Event("debug-save-done", []any{map[string]any{"saved": "/saved/logs.tgz", "error": nil}})
	f.flush()
	if status := f.status("core.debug"); !strings.Contains(status, `"state":"done","written":2048,"total":2048`) {
		t.Fatalf("the status is %s", status)
	}
}

func TestASaveOfAFileIsAnOperation(t *testing.T) {
	f, stored := debugShell(t)
	f.do("core.debug.save", map[string]string{"path": "logs/app.log"})
	if len(stored.debug.saved) != 1 {
		t.Fatalf("saved %v", stored.debug.saved)
	}
	stored.debug.failing = map[string]error{"debugSave": errors.New("no room")}
	if err := f.later("core.debug.save", map[string]string{"path": "logs/app.log"}); err == nil {
		t.Fatal("the save did not fail")
	}
	if !showsError(f.tester, "save: no room") {
		t.Fatalf("the view shows %q", f.tester.Texts())
	}
}

// A refused save is an error notice and a record when it fails, not when the view draws it next: a close of the view that comes
// before the next frame still leaves the notice of the save.
func TestARefusedSaveShowsItsErrorWhenTheViewClosesBeforeTheNextFrame(t *testing.T) {
	f, stored := debugShell(t)
	stored.debug.failing = map[string]error{"debugSave": errors.New("no room")}
	var failed error
	f.shell.Registry().RunLater("core.debug.save", json.RawMessage(`{"path":"logs/app.log"}`), func(_ any, err error) { failed = err })
	f.pending.drain(t)
	if failed == nil {
		t.Fatal("the save did not fail")
	}
	f.shell.Registry().RunLater("core.debug.close", json.RawMessage(`null`), func(any, error) {})
	f.flush()
	if status := f.status("core.debug"); !strings.Contains(status, `"open":false`) {
		t.Fatalf("the debug view did not close: %s", status)
	}
	if notices := f.status("core.notices"); !strings.Contains(notices, `"text":"no room","title":"save"`) {
		t.Fatalf("the notices %s hold no notice of the refused save", notices)
	}
}

// The first focus of the debug view is its card, so a key presses no control before Tab or a press reaches one.
func TestEnterInAnOpenedDebugViewClosesNothing(t *testing.T) {
	f, _ := debugShell(t)
	f.tester.Key(0, ui.KeyEnter)
	f.settle()
	if !strings.Contains(f.status("core.debug"), `"open":true`) {
		t.Fatal("Enter closed the debug view")
	}
}

// The debug view has the card of the settings tab: its place, the head with the close switch, and the rows of the page.
func TestTheDebugViewIsDrawnAsThePage(t *testing.T) {
	f, _ := debugShell(t)
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	metric := func(name string) float32 {
		value, ok := declared.Metric(name)
		if !ok {
			t.Fatalf("no metric %s", name)
		}
		return float32(value)
	}
	card := f.box("core.debug.card", "")
	if card.Y != metric("set-card-top") || card.W != metric("dbg-card-w") {
		t.Fatalf("the card is at %v wide %v", card.Y, card.W)
	}
	closing := f.box("core.debug.close", "")
	if closing.W != metric("act-w") || closing.H != metric("act-h") {
		t.Fatalf("the close switch is %v by %v", closing.W, closing.H)
	}
	row := f.box("core.debug.file", "logs/app.log")
	if row.H != metric("dbg-row-h") {
		t.Fatalf("the row of a file is %v high", row.H)
	}
	view := f.box("core.debug.view", "logs/app.log")
	save := f.box("core.debug.save", "logs/app.log")
	if view.W != metric("dbg-act-w") || save.X-view.X != metric("dbg-act-w")+metric("u-4") {
		t.Fatalf("the actions of a file are %+v and %+v", view, save)
	}
}

// shownToken is the color of token in the theme and the mode that the settings of f apply.
func shownToken(t *testing.T, f *shellFixture, token string) color.RGBA {
	t.Helper()
	values := status[map[string]any](t, f, "core.settings")["values"].(map[string]any)
	return themeToken(t, values["theme"].(string), values["mode"].(string), token)
}

// A text filter of the timeline is controlsTextInput of docs/spec/components/controls.json (.set-input of the page): its field has the
// background bg of the theme.
func TestAFilterOfTheTimelineHasTheBackgroundOfThePage(t *testing.T) {
	f, _ := timelineShell(t, logPage("null", 2, 1))
	node, ok := exposedNode(f.tester.ElementTree(), "core.debug.timeline.class", "")
	if !ok {
		t.Fatalf("no filter in %q", f.tester.Texts())
	}
	want := shownToken(t, f, "bg")
	if got := f.pixelOf(node.Bounds.X+node.Bounds.W-6, node.Bounds.Y+node.Bounds.H/2); got != want {
		t.Fatalf("the filter has the background %v, not %v", got, want)
	}
}

// A focused text filter of the timeline takes the focus of controlsTextInput, as .set-input:focus of the page: the border in rail and
// a ring of set-focus-ring in acc-soft outside it.
func TestAFocusedFilterOfTheTimelineTakesTheRingOfTheSystem(t *testing.T) {
	f, _ := timelineShell(t, logPage("null", 2, 1))
	name := "core.debug.timeline.class"
	node, ok := exposedNode(f.tester.ElementTree(), name, "")
	if !ok {
		t.Fatalf("no filter in %q", f.tester.Texts())
	}
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	width := float32(declared.ChromeNumber("set-focus-ring", "px"))
	x, y := node.Bounds.X+node.Bounds.W/2, node.Bounds.Y
	around := f.pixelOf(x, y-width-.5)
	f.run("core.focus.set", map[string]any{"name": name, "index": 0})
	f.settle()
	// acc-soft is a translucent token, so the ring is acc-soft over what lies around the field.
	values := status[map[string]any](t, f, "core.settings")["values"].(map[string]any)
	var soft ui.Color
	for _, theme := range declaredThemes(t) {
		if theme["name"] == values["theme"] {
			soft = ui.Hex(theme[values["mode"].(string)].(map[string]any)["acc-soft"].(string))
		}
	}
	over := func(top, under uint8) float64 {
		return float64(top)*float64(soft.A)/255 + float64(under)*(1-float64(soft.A)/255)
	}
	got := f.pixelOf(x, y-width/2)
	for i, pair := range [][3]float64{{float64(got.R), over(soft.R, around.R)}, {float64(got.G), over(soft.G, around.G)}, {float64(got.B), over(soft.B, around.B)}} {
		if math.Abs(pair[0]-pair[1]) > 1.5 {
			t.Fatalf("the ring is %v, not acc-soft %v over %v (channel %d)", got, soft, around, i)
		}
	}
	if got := f.pixelOf(x, y-width-.5); got != around {
		t.Fatalf("outside the ring lies %v, not %v", got, around)
	}
}

// The filters of the timeline flow as those of the page: debugFilterRow of docs/spec/components/debug.json (.dbg-card__filters > *,
// flex 1 1 w-sort) starts each item at w-sort and grows the items of a line alike, so the selects of the first line are equally wide.
func TestTheFiltersOfTheTimelineFlowAsOnThePage(t *testing.T) {
	f, _ := timelineShell(t, logPage("null", 2, 1))
	bounds := func(name string) ui.Rect {
		t.Helper()
		node, ok := exposedNode(f.tester.ElementTree(), "core.debug.timeline."+name, "")
		if !ok {
			t.Fatalf("no filter %s in %q", name, f.tester.Texts())
		}
		return node.Bounds
	}
	channel, level, layer, text := bounds("channel"), bounds("level"), bounds("layer"), bounds("text")
	class, event, prefix, surface := bounds("class"), bounds("event"), bounds("event-prefix"), bounds("surface")
	if want := inputHeight(t); class.H != want {
		t.Fatalf("an input is %v high, not %v", class.H, want)
	}
	if channel.W != level.W || layer.W != channel.W {
		t.Fatalf("the selects are %v, %v and %v wide", channel.W, level.W, layer.W)
	}
	// The text field of the rows sits in the bar above the filters and fills the rest of the bar (docs/spec/debug.md, debug-ui.js).
	if text.Y+text.H > channel.Y {
		t.Fatalf("the text stands at %+v, not in the bar above the selects at %+v", text, channel)
	}
	if class.Y <= channel.Y || class.X != channel.X {
		t.Fatalf("the class stands at %+v under the first line at %+v", class, channel)
	}
	if event.Y != class.Y || prefix.Y != class.Y || event.W != class.W || prefix.W != class.W || surface.Y <= class.Y {
		t.Fatalf("three inputs do not share the line: %+v %+v %+v, then %+v", class, event, prefix, surface)
	}
	if end := text.X + text.W - layer.X - layer.W; end < -.5 || end > .5 {
		t.Fatalf("the text ends at %v and the filters under it at %v", text.X+text.W, layer.X+layer.W)
	}
}

func TestDebugTextOpensAtItsRenderedTailAndDoesNotPinLaterScroll(t *testing.T) {
	f, stored := debugShell(t)
	text := strings.Repeat("long diagnostic line with actual glyphs\n", 200) + "FINAL DIAGNOSTIC LINE"
	stored.debug.files["logs/long-tail.log"] = text
	f.do("core.debug.view", map[string]string{"path": "logs/long-tail.log"})
	readScroll := func() float32 {
		t.Helper()
		var observed struct {
			Scroll  float32 `json:"scroll"`
			Viewing *struct {
				Path string `json:"path"`
			} `json:"viewing"`
		}
		if err := json.Unmarshal([]byte(f.status("core.debug")), &observed); err != nil {
			t.Fatal(err)
		}
		if observed.Viewing == nil || observed.Viewing.Path != "logs/long-tail.log" {
			t.Fatalf("actual text view not shown: %+v", observed)
		}
		return observed.Scroll
	}
	tail := readScroll()
	if tail <= 0 {
		t.Fatalf("a long debug text must open at its rendered tail, public scroll=%v", tail)
	}
	card := f.box("core.debug.card", "")
	shown := f.box("core.debug.text", "")
	if shown.Y+shown.H > card.Y+card.H || shown.Y+shown.H <= card.Y {
		t.Fatalf("the actual text tail is not within the rendered debug card: text=%+v card=%+v", shown, card)
	}
	f.tester.Scroll(card.X+card.W/2, card.Y+card.H/2, 0, -80)
	f.settle()
	moved := readScroll()
	if moved < 0 || moved >= tail {
		t.Fatalf("user scroll must move above the tail: before=%v after=%v", tail, moved)
	}
	f.tester.Frame()
	f.settle()
	if got := readScroll(); got != moved {
		t.Fatalf("a later frame pinned text back to its tail: user=%v next=%v", moved, got)
	}
}

// A command that moves the focus off the open select of the compared state file closes its list
// (docs/spec/components/controls.json controlsSelect).
func TestAFocusCommandClosesTheOpenStateSelect(t *testing.T) {
	f, _ := debugShell(t)
	f.do("core.debug.state", map[string]string{"path": "logs/state-a.json"})
	f.settle()
	offered := func() int { return strings.Count(strings.Join(f.tester.Texts(), "\n"), "비교 안 함") }
	pressPositional(t, f.tester, "core.debug.state.with", 0)
	f.settle()
	// The box shows the empty choice 비교 안 함, and the open list offers it once more.
	if offered() != 2 {
		t.Fatalf("the press did not open the list: %q", f.tester.Texts())
	}
	f.run("core.focus.set", map[string]any{"name": "core.debug.state.list"})
	f.tester.Frame()
	f.settle()
	if offered() != 1 {
		t.Fatalf("the focus command left the list open: %q", f.tester.Texts())
	}
}

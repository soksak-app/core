// The owner's input, send, sendnow and read of an owned session, the input that core.session.open declares, which core.sessions lists
// and an adopted session keeps, and the program state that the sidecar reports to the owner (docs/spec/plugins.md#owned-sessions,
// docs/spec/persistent-services.md#owned-session-messages, docs/spec/persistent-services.md#owned-sessions).
package workbench_test

import (
	"encoding/json"
	"os"
	"path/filepath"
	"testing"
)

// runRead calls Read of the owned sessions, runs the steps it posted, and returns the screen and the error that Read answered.
func (f *ownedFixture) runRead(caller, session string) (json.RawMessage, error) {
	f.t.Helper()
	return f.runReadRows(caller, session, nil, nil)
}

// runReadRows calls Read with the raw from and count members of core.session.read, nil for an absent member.
func (f *ownedFixture) runReadRows(caller, session string, from, count json.RawMessage) (json.RawMessage, error) {
	f.t.Helper()
	var screen json.RawMessage
	var got error
	answered := false
	f.sessions.Read(caller, session, from, count, func(body json.RawMessage, err error) {
		screen, got, answered = body, err, true
	})
	f.pending.drain(f.t)
	if !answered {
		f.t.Fatal("read did not answer")
	}
	return screen, got
}

func TestInputByAnotherSurfaceIsRefusedBeforeARequest(t *testing.T) {
	f := newOwnedFixture(t)
	openFixtureSession(t, f)
	err := f.run(func(answer func(error)) { f.sessions.Input("other-tab", "s-1", "ls", answer) })
	if err == nil || err.Error() != "session s-1 is owned by owner-tab" {
		t.Fatalf("input error = %v", err)
	}
	equal(t, len(f.host.sent()), 0)
}

func TestInputByTheOwnerSendsTheTextAsGiven(t *testing.T) {
	f := newOwnedFixture(t)
	openFixtureSession(t, f)
	f.host.reply = func(op string, body map[string]any) map[string]any {
		return map[string]any{"session": body["session"]}
	}
	if err := f.run(func(answer func(error)) { f.sessions.Input("owner-tab", "s-1", "ls\r", answer) }); err != nil {
		t.Fatalf("input: %v", err)
	}
	sends := f.host.sent()
	equal(t, len(sends), 1)
	equal(t, sends[0].surface, "owner-tab")
	equal(t, sends[0].body, map[string]any{"operation": "input", "session": "s-1", "text": "ls\r"})
}

// A refusal of the sidecar that states its rule and reason reaches the caller with them, so the person reads why the input was
// refused (docs/spec/plugins.md#owned-sessions).
func TestARefusedInputNamesTheRuleAndReasonOfTheSidecar(t *testing.T) {
	f := newOwnedFixture(t)
	openFixtureSession(t, f)
	f.host.reply = func(op string, body map[string]any) map[string]any {
		return map[string]any{"error": "guardRefused", "rule": "untracked", "reason": "the line is not followed"}
	}
	err := f.run(func(answer func(error)) { f.sessions.Input("owner-tab", "s-1", "\r", answer) })
	if err == nil || err.Error() != "guardRefused: untracked: the line is not followed" {
		t.Fatalf("the refusal is %v, want guardRefused: untracked: the line is not followed", err)
	}
}

func TestSendAndSendNowRefuseTextWithALineEndBeforeAnyRequest(t *testing.T) {
	f := newOwnedFixture(t)
	openFixtureSessionWith(t, f, `{"steer":"\r","sendNow":"\u0018\u0013"}`)
	err := f.run(func(answer func(error)) { f.sessions.Send("owner-tab", "s-1", "ls\n", answer) })
	if err == nil || err.Error() != "core.session.send text must not contain CR or LF" {
		t.Fatalf("send error = %v", err)
	}
	err = f.run(func(answer func(error)) { f.sessions.SendNow("owner-tab", "s-1", "ls\r", answer) })
	if err == nil || err.Error() != "core.session.sendnow text must not contain CR or LF" {
		t.Fatalf("sendnow error = %v", err)
	}
	equal(t, len(f.host.sent()), 0)
}

// A session whose open declared no input has the steer input Enter and no sendNow: send pastes the text and then sends Enter, and
// sendnow is refused before any request (docs/spec/plugins.md#owned-sessions).
func TestSendByTheOwnerPastesTheTextThenSendsEnterWithoutADeclaredInput(t *testing.T) {
	f := newOwnedFixture(t)
	openFixtureSession(t, f)
	f.host.reply = func(op string, body map[string]any) map[string]any {
		return map[string]any{"session": body["session"]}
	}
	if err := f.run(func(answer func(error)) { f.sessions.Send("owner-tab", "s-1", "ls", answer) }); err != nil {
		t.Fatalf("send: %v", err)
	}
	sends := f.host.sent()
	equal(t, len(sends), 2)
	equal(t, sends[0].body, map[string]any{"operation": "paste", "session": "s-1", "text": "ls"})
	equal(t, sends[1].body, map[string]any{"operation": "input", "session": "s-1", "text": "\r"})
	err := f.run(func(answer func(error)) { f.sessions.SendNow("owner-tab", "s-1", "ls", answer) })
	if err == nil || err.Error() != "session s-1 declares no sendNow input" {
		t.Fatalf("sendnow error = %v", err)
	}
	equal(t, len(f.host.sent()), 2)
}

// The input that the open declared is what send and sendnow type after the paste, each as a separate input after the reply of the paste.
func TestSendAndSendNowTypeTheDeclaredInputAfterThePaste(t *testing.T) {
	f := newOwnedFixture(t)
	openFixtureSessionWith(t, f, `{"steer":"\u001b\r","sendNow":"\u0018\u0013"}`)
	f.host.reply = func(op string, body map[string]any) map[string]any {
		return map[string]any{"session": body["session"]}
	}
	if err := f.run(func(answer func(error)) { f.sessions.Send("owner-tab", "s-1", "ls", answer) }); err != nil {
		t.Fatalf("send: %v", err)
	}
	if err := f.run(func(answer func(error)) { f.sessions.SendNow("owner-tab", "s-1", "stop", answer) }); err != nil {
		t.Fatalf("sendnow: %v", err)
	}
	sends := f.host.sent()
	equal(t, len(sends), 4)
	equal(t, sends[0].body, map[string]any{"operation": "paste", "session": "s-1", "text": "ls"})
	equal(t, sends[1].body, map[string]any{"operation": "input", "session": "s-1", "text": "\x1b\r"})
	equal(t, sends[2].body, map[string]any{"operation": "paste", "session": "s-1", "text": "stop"})
	equal(t, sends[3].body, map[string]any{"operation": "input", "session": "s-1", "text": "\x18\x13"})
	err := f.run(func(answer func(error)) { f.sessions.SendNow("other-tab", "s-1", "stop", answer) })
	if err == nil || err.Error() != "session s-1 is owned by owner-tab" {
		t.Fatalf("sendnow of another surface = %v", err)
	}
	equal(t, len(f.host.sent()), 4)
}

func TestReadByAnotherSurfaceIsRefusedBeforeARequest(t *testing.T) {
	f := newOwnedFixture(t)
	openFixtureSession(t, f)
	_, err := f.runRead("other-tab", "s-1")
	if err == nil || err.Error() != "session s-1 is owned by owner-tab" {
		t.Fatalf("read error = %v", err)
	}
	equal(t, len(f.host.sent()), 0)
}

func TestReadByTheOwnerReturnsTheScreenOfTheSidecar(t *testing.T) {
	f := newOwnedFixture(t)
	openFixtureSession(t, f)
	f.host.reply = func(op string, body map[string]any) map[string]any {
		return map[string]any{"from": 40, "rows": []any{"$ ls", "README.md"}, "cells": readCells(), "cursor": map[string]any{"row": 1, "column": 0}}
	}
	screen, err := f.runRead("owner-tab", "s-1")
	if err != nil {
		t.Fatalf("read: %v", err)
	}
	var got map[string]any
	if err := json.Unmarshal(screen, &got); err != nil {
		t.Fatalf("screen: %v", err)
	}
	equal(t, got, map[string]any{"from": float64(40), "rows": []any{"$ ls", "README.md"}, "cells": readCells(),
		"cursor": map[string]any{"row": float64(1), "column": float64(0)}})
	sends := f.host.sent()
	equal(t, len(sends), 1)
	equal(t, sends[0].body, map[string]any{"operation": "read", "session": "s-1"})
}

// A screen reply of the sidecar whose from is absent or not an integer of 0 or more is refused with the text of the page
// (docs/spec/plugins.md#owned-sessions).
func TestReadRefusesAScreenReplyWithoutAValidFrom(t *testing.T) {
	for _, from := range []any{nil, -1, 1.5, "0", 9007199254740992.0} {
		f := newOwnedFixture(t)
		openFixtureSession(t, f)
		f.host.reply = func(op string, body map[string]any) map[string]any {
			reply := map[string]any{"rows": []any{"$ ls"}, "cursor": map[string]any{"row": 0, "column": 4}}
			if from != nil {
				reply["from"] = from
			}
			return reply
		}
		_, err := f.runRead("owner-tab", "s-1")
		if err == nil || err.Error() != "core.session.read: the sidecar reply from must be an integer of 0 or more" {
			t.Fatalf("read of a reply with from %v: error = %v", from, err)
		}
	}
}

// readCells are the cells of the rows "$ ls" and "README.md" of a screen reply of the sidecar, in the form of the rows of screen.rows: the
// dim text of the second row is a suggestion that the program draws.
func readCells() []any {
	cell := func(ch string, dim bool) any {
		cell := map[string]any{"width": float64(1), "bold": false, "italic": false, "underline": false, "inverse": false, "dim": dim}
		if ch != "" {
			cell["ch"] = ch
		}
		return cell
	}
	first := []any{cell("$", false), cell("", false), cell("l", false), cell("s", false)}
	var second []any
	for _, character := range "README.md" {
		second = append(second, cell(string(character), true))
	}
	return []any{first, second}
}

// A screen reply of the sidecar without one array of cells for each row of rows is refused, so an owner reads the style of each row it
// reads (docs/spec/plugins.md#owned-sessions).
func TestReadRefusesAScreenReplyWithoutCellsForEachRow(t *testing.T) {
	for _, cells := range []any{nil, "cells", []any{}, []any{[]any{}}, []any{[]any{}, "row"}} {
		f := newOwnedFixture(t)
		openFixtureSession(t, f)
		f.host.reply = func(op string, body map[string]any) map[string]any {
			reply := map[string]any{"from": 0, "rows": []any{"$ ls", ""}, "cursor": map[string]any{"row": 0, "column": 4}}
			if cells != nil {
				reply["cells"] = cells
			}
			return reply
		}
		_, err := f.runRead("owner-tab", "s-1")
		if err == nil || err.Error() != "core.session.read: the sidecar reply cells must hold an array of cells for each row of rows" {
			t.Fatalf("read of a reply with cells %v: error = %v", cells, err)
		}
	}
}

// A read with from and count asks the sidecar for those retained rows and answers its reply {from, count, rows} unchanged
// (docs/spec/plugins.md#owned-sessions).
func TestReadWithFromAndCountReturnsTheRetainedRowsOfTheSidecar(t *testing.T) {
	f := newOwnedFixture(t)
	openFixtureSession(t, f)
	f.host.reply = func(op string, body map[string]any) map[string]any {
		return map[string]any{"from": body["from"], "count": body["count"], "rows": []any{"$ ls", "README.md"}}
	}
	screen, err := f.runReadRows("owner-tab", "s-1", json.RawMessage(`120`), json.RawMessage(`2`))
	if err != nil {
		t.Fatalf("read: %v", err)
	}
	var got map[string]any
	if err := json.Unmarshal(screen, &got); err != nil {
		t.Fatalf("rows: %v", err)
	}
	equal(t, got, map[string]any{"from": float64(120), "count": float64(2), "rows": []any{"$ ls", "README.md"}})
	sends := f.host.sent()
	equal(t, len(sends), 1)
	equal(t, sends[0].body, map[string]any{"operation": "read", "session": "s-1", "from": float64(120), "count": float64(2)})
}

// Invalid from and count are refused with the text of the page before any sidecar request (docs/spec/plugins.md#owned-sessions).
func TestReadRefusesInvalidFromAndCountBeforeARequest(t *testing.T) {
	cases := []struct {
		from, count json.RawMessage
		want        string
	}{
		{json.RawMessage(`0`), nil, "core.session.read from and count are required together"},
		{nil, json.RawMessage(`1`), "core.session.read from and count are required together"},
		{json.RawMessage(`-1`), json.RawMessage(`1`), "core.session.read from must be an integer of 0 or more"},
		{json.RawMessage(`1.5`), json.RawMessage(`1`), "core.session.read from must be an integer of 0 or more"},
		{json.RawMessage(`"0"`), json.RawMessage(`1`), "core.session.read from must be an integer of 0 or more"},
		{json.RawMessage(`null`), json.RawMessage(`1`), "core.session.read from must be an integer of 0 or more"},
		{json.RawMessage(`9007199254740992`), json.RawMessage(`1`), "core.session.read from must be an integer of 0 or more"},
		{json.RawMessage(`0`), json.RawMessage(`0`), "core.session.read count must be an integer from 1 to 200"},
		{json.RawMessage(`0`), json.RawMessage(`201`), "core.session.read count must be an integer from 1 to 200"},
		{json.RawMessage(`0`), json.RawMessage(`2.5`), "core.session.read count must be an integer from 1 to 200"},
	}
	for _, c := range cases {
		f := newOwnedFixture(t)
		openFixtureSession(t, f)
		_, err := f.runReadRows("owner-tab", "s-1", c.from, c.count)
		if err == nil || err.Error() != c.want {
			t.Fatalf("read of from %s and count %s: error = %v, want %s", c.from, c.count, err, c.want)
		}
		equal(t, len(f.host.sent()), 0)
	}
}

func TestSessionProgressSetsTheProgramStateOfTheOwnersSession(t *testing.T) {
	f := newOwnedFixture(t)
	openFixtureSession(t, f)
	f.surfaceMessage("owner-tab", `{"event":"session.program","session":"s-1","state":"working"}`)
	equal(t, f.sessions.Status()[0]["program"], map[string]any{"state": "working"})
	f.surfaceMessage("owner-tab", `{"event":"session.program","session":"s-1","state":"idle"}`)
	equal(t, f.sessions.Status()[0]["program"], map[string]any{"state": "idle"})
	equal(t, f.failures, []string(nil))
}

func TestSessionProgressWithAnInvalidStateIsLoggedAndChangesNothing(t *testing.T) {
	f := newOwnedFixture(t)
	openFixtureSession(t, f)
	f.surfaceMessage("owner-tab", `{"event":"session.program","session":"s-1","state":"busy"}`)
	equal(t, f.failures, []string{"core.session.program: invalid session.program body: state"})
	equal(t, f.sessions.Status()[0]["program"], nil)
}

func TestSessionProgressOfAnotherOwnerIsRefused(t *testing.T) {
	f := newOwnedFixture(t)
	openFixtureSession(t, f)
	f.host.reply = func(op string, body map[string]any) map[string]any {
		return map[string]any{"session": "s-2", "creation": body["session"].(map[string]any)["creation"]}
	}
	if _, err := f.open("other-tab", "terminal", `{}`, cardSize); err != nil {
		t.Fatalf("open of the other owner: %v", err)
	}
	f.surfaceMessage("owner-tab", `{"event":"session.program","session":"s-2","state":"working"}`)
	equal(t, f.failures, []string{"core.session.program s-2: surface owner-tab does not own session s-2"})
	equal(t, f.sessions.Status()[1]["program"], nil)
}

func TestAcceptedProgressChangePublishesTheEvent(t *testing.T) {
	f := newOwnedFixture(t)
	openFixtureSession(t, f)
	f.surfaceMessage("owner-tab", `{"event":"session.program","session":"s-1","state":"working"}`)
	f.surfaceMessage("owner-tab", `{"event":"session.program","session":"s-1","state":"idle"}`)
	f.surfaceMessage("owner-tab", `{"event":"session.program","session":"s-1","state":null}`)
	equal(t, f.eventsNamed("workbench.session.program"), []map[string]any{
		{"session": "s-1", "state": "working"}, {"session": "s-1", "state": "idle"}, {"session": "s-1", "state": nil},
	})
}

func TestRepeatedProgressStateChangesNothingAndPublishesNothing(t *testing.T) {
	f := newOwnedFixture(t)
	openFixtureSession(t, f)
	f.surfaceMessage("owner-tab", `{"event":"session.program","session":"s-1","state":"working"}`)
	f.surfaceMessage("owner-tab", `{"event":"session.program","session":"s-1","state":"working"}`)
	equal(t, f.failures, []string(nil))
	equal(t, len(f.eventsNamed("workbench.session.program")), 1)
}

func TestRefusedProgressReportPublishesNothing(t *testing.T) {
	f := newOwnedFixture(t)
	openFixtureSession(t, f)
	f.surfaceMessage("owner-tab", `{"event":"session.program","session":"s-1","state":"busy"}`)
	f.surfaceMessage("owner-tab", `{"event":"session.program","session":"s-9","state":"idle"}`)
	equal(t, len(f.failures), 2)
	equal(t, len(f.eventsNamed("workbench.session.program")), 0)
}

// The shared cases of the program state reports (docs/spec/cases/session-program.json), which packages/workbench meets in the page-wire
// case owned-sessions-program too: the reports apply in order to ses-keep of tab-aaaaa1 and ses-other of tab-bbbbb1.
// contract: session.program.cases-apply-the-reports
func TestSessionProgramMeetsTheSharedCases(t *testing.T) {
	text, err := os.ReadFile(filepath.Join("..", "..", "..", "docs", "spec", "cases", "session-program.json"))
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Cases []struct {
			Name    string          `json:"name"`
			Surface string          `json:"surface"`
			Body    json.RawMessage `json:"body"`
			Program map[string]any  `json:"program"`
			Failure *struct {
				Where string `json:"where"`
				Text  string `json:"text"`
			} `json:"failure"`
			Published map[string]any `json:"published"`
		} `json:"cases"`
	}
	if err := json.Unmarshal(text, &file); err != nil {
		t.Fatal(err)
	}
	f := newOwnedFixture(t)
	f.layout["tab-aaaaa1"], f.layout["tab-bbbbb1"] = "terminal", "terminal"
	for _, open := range []struct{ owner, session string }{{"tab-aaaaa1", "ses-keep"}, {"tab-bbbbb1", "ses-other"}} {
		f.host.reply = func(op string, body map[string]any) map[string]any {
			return map[string]any{"session": open.session, "creation": body["session"].(map[string]any)["creation"]}
		}
		if session, err := f.open(open.owner, "terminal", `{}`, cardSize); err != nil || session != open.session {
			t.Fatalf("open = %q, %v; want %s", session, err, open.session)
		}
	}
	f.host.reply = nil
	programOf := func(session string) any {
		for _, entry := range f.sessions.Status() {
			if entry["session"] == session {
				return entry["program"]
			}
		}
		t.Fatalf("session %s is not open", session)
		return nil
	}
	for _, c := range file.Cases {
		failures, published := len(f.failures), len(f.eventsNamed("workbench.session.program"))
		f.surfaceMessage(c.Surface, string(c.Body))
		var program any
		if c.Program != nil {
			program = c.Program
		}
		if got := programOf("ses-keep"); !equalJSON(got, program) {
			t.Errorf("%s: program %v, want %v", c.Name, got, program)
		}
		if got := programOf("ses-other"); got != nil {
			t.Errorf("%s: program of ses-other %v, want nil", c.Name, got)
		}
		wantFailures := []string{}
		if c.Failure != nil {
			wantFailures = []string{c.Failure.Where + ": " + c.Failure.Text}
		}
		if got := append([]string{}, f.failures[failures:]...); !equalJSON(got, wantFailures) {
			t.Errorf("%s: failures %v, want %v", c.Name, got, wantFailures)
		}
		wantPublished := []map[string]any{}
		if c.Published != nil {
			wantPublished = []map[string]any{c.Published}
		}
		if got := append([]map[string]any{}, f.eventsNamed("workbench.session.program")[published:]...); !equalJSON(got, wantPublished) {
			t.Errorf("%s: published %v, want %v", c.Name, got, wantPublished)
		}
	}
}

// equalJSON tells whether two values have the same JSON text, so a nil map and an absent program compare as JSON null.
func equalJSON(a, b any) bool {
	left, errLeft := json.Marshal(a)
	right, errRight := json.Marshal(b)
	return errLeft == nil && errRight == nil && string(left) == string(right)
}

const inputOpenParams = `{"plugin":"term","params":{},"size":{"width":640,"height":384,"scale":2},"input":{"steer":"\r","sendNow":"\u0018\u0013"}}`

func TestOpenSendsTheDeclaredInputAndTheStatusListsIt(t *testing.T) {
	f, owned, _ := deferredShell(t)
	if _, err := runOn(t, f, "core.session.open", "tab-owner", inputOpenParams); err != nil {
		t.Fatalf("core.session.open: %v", err)
	}
	equal(t, owned.sent()[0].body["input"], map[string]any{"steer": "\r", "sendNow": "\x18\x13"})
	equal(t, f.status("core.sessions"), `[{"input":{"sendNow":"\u0018\u0013","steer":"\r"},"owner":"tab-owner","params":{},"plugin":"term","program":null,"session":"s-1","shownBy":null}]`)
}

func TestOpenWithoutInputSendsNoInputMemberAndListsEnter(t *testing.T) {
	f, owned, _ := deferredShell(t)
	if _, err := runOn(t, f, "core.session.open", "tab-owner", plainOpenParams); err != nil {
		t.Fatalf("core.session.open: %v", err)
	}
	if input, has := owned.sent()[0].body["input"]; has {
		t.Fatalf("the open message carries input %v; want no input member", input)
	}
	equal(t, f.status("core.sessions"), `[{"input":{"steer":"\r"},"owner":"tab-owner","params":{},"plugin":"term","program":null,"session":"s-1","shownBy":null}]`)
}

func TestOpenRefusesAnInputThatIsNotSteerAndSendNowTextsBeforeAnyRequest(t *testing.T) {
	// An input that is no object is refused by the params schema of the command (invalid params for core.session.open), before the
	// command runs; an object is checked by the command.
	for _, input := range []string{`{}`, `{"steer":""}`, `{"steer":13}`, `{"steer":"\r","sendNow":""}`,
		`{"steer":"\r","sendNow":null}`, `{"steer":"\r","queue":"\t"}`} {
		f, owned, _ := deferredShell(t)
		_, err := runOn(t, f, "core.session.open", "tab-owner", `{"plugin":"term","params":{},"size":{"width":640,"height":384,"scale":2},"input":`+input+`}`)
		if err == nil || err.Error() != "core.session.open input must be {steer, sendNow?} with non-empty texts" {
			t.Fatalf("core.session.open input %s error = %v", input, err)
		}
		equal(t, len(owned.sent()), 0)
	}
}

func TestSendAndSendNowTypeTheInputOfTheOpenAfterThePaste(t *testing.T) {
	f, owned, _ := deferredShell(t)
	if _, err := runOn(t, f, "core.session.open", "tab-owner", inputOpenParams); err != nil {
		t.Fatalf("core.session.open: %v", err)
	}
	if value, err := runOn(t, f, "core.session.send", "tab-owner", `{"session":"s-1","text":"ls"}`); err != nil {
		t.Fatalf("core.session.send: %v", err)
	} else {
		equal(t, value, map[string]any{})
	}
	if _, err := runOn(t, f, "core.session.sendnow", "tab-owner", `{"session":"s-1","text":"stop"}`); err != nil {
		t.Fatalf("core.session.sendnow: %v", err)
	}
	sends := owned.sent()[1:]
	equal(t, len(sends), 4)
	equal(t, sends[0].body, map[string]any{"operation": "paste", "session": "s-1", "text": "ls"})
	equal(t, sends[1].body, map[string]any{"operation": "input", "session": "s-1", "text": "\r"})
	equal(t, sends[2].body, map[string]any{"operation": "paste", "session": "s-1", "text": "stop"})
	equal(t, sends[3].body, map[string]any{"operation": "input", "session": "s-1", "text": "\x18\x13"})
}

func TestSendNowOfASessionWithoutSendNowIsRefusedBeforeAnyRequest(t *testing.T) {
	f, owned, _ := deferredShell(t)
	if _, err := runOn(t, f, "core.session.open", "tab-owner", plainOpenParams); err != nil {
		t.Fatalf("core.session.open: %v", err)
	}
	if _, err := runOn(t, f, "core.session.sendnow", "tab-owner", `{"session":"s-1","text":"stop"}`); err == nil || err.Error() != "session s-1 declares no sendNow input" {
		t.Fatalf("core.session.sendnow error = %v", err)
	}
	equal(t, len(owned.sent()), 1)
}

// core.session.submit was renamed core.session.send without an alias.
func TestSubmitIsNoCommand(t *testing.T) {
	f, _, _ := deferredShell(t)
	if _, err := runOn(t, f, "core.session.submit", "tab-owner", `{"session":"s-1","text":"ls"}`); err == nil {
		t.Fatal("core.session.submit answered; want no such command")
	}
}

func TestAdoptionKeepsTheInputThatTheServiceListsAndTheDefaultWithoutIt(t *testing.T) {
	f := newOwnedFixture(t)
	size := map[string]any{"width": 640, "height": 384, "scale": 2}
	f.host.sessions = []map[string]any{
		{"session": "s-3", "deferred": false, "started": true, "surface": "kept-tab", "root": "/work", "creation": "c3", "size": size, "plugin": "terminal", "program": nil, "params": nil,
			"input": map[string]any{"steer": "\r", "sendNow": "\x18\x13"}},
		{"session": "s-4", "deferred": false, "started": true, "surface": "kept-tab", "root": "/work", "creation": "c4", "size": size, "plugin": "terminal", "program": nil, "params": nil},
	}
	if err := f.run(func(answer func(error)) {
		f.sessions.Adopt(func(surface string) bool { return surface == "kept-tab" }, answer)
	}); err != nil {
		t.Fatalf("adopt = %v", err)
	}
	equal(t, f.sessions.Status(), []map[string]any{
		{"session": "s-3", "plugin": "terminal", "owner": "kept-tab", "shownBy": nil, "program": nil, "params": nil, "input": map[string]any{"steer": "\r", "sendNow": "\x18\x13"}},
		{"session": "s-4", "plugin": "terminal", "owner": "kept-tab", "shownBy": nil, "program": nil, "params": nil, "input": map[string]any{"steer": "\r"}},
	})
	err := f.run(func(answer func(error)) { f.sessions.SendNow("kept-tab", "s-4", "stop", answer) })
	if err == nil || err.Error() != "session s-4 declares no sendNow input" {
		t.Fatalf("sendnow of the session without sendNow = %v", err)
	}
}

func TestAdoptionRefusesAListedInputThatIsNotSteerAndSendNowTexts(t *testing.T) {
	f := newOwnedFixture(t)
	f.host.sessions = []map[string]any{
		{"session": "s-3", "deferred": false, "started": true, "surface": "kept-tab", "root": "/work", "creation": "c3", "size": map[string]any{"width": 640, "height": 384, "scale": 2},
			"plugin": "terminal", "program": nil, "params": nil, "input": map[string]any{"steer": ""}},
	}
	err := f.run(func(answer func(error)) {
		f.sessions.Adopt(func(surface string) bool { return surface == "kept-tab" }, answer)
	})
	if err == nil || err.Error() != "invalid message: sessions input is not {steer, sendNow?} with non-empty texts" {
		t.Fatalf("adopt = %v", err)
	}
	equal(t, f.sessions.Status(), []map[string]any{})
}

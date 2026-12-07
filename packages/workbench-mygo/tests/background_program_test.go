// A background session runs the program of a hidden tab without a page, so no surface reports the program of the tab and nothing of its
// plugin answers for it (docs/spec/plugins.md#background-sessions). The sidecar reports the program state value of the session with the
// event program.state, which the window gives to core.grid until the surface of the tab mounts, and core.tab.read reads the screen of the
// session through screen.read (F1869).
package workbench_test

import (
	"encoding/json"
	"os"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// questionScreen is the full form of the screen of a question of the program, which the sidecar answers to screen.read: three rows of
// twelve cells, one wide character, and the cursor in the last row.
func questionScreen() json.RawMessage {
	cell := func(grapheme string, width int) map[string]any {
		return map[string]any{"grapheme": grapheme, "width": width, "fg": nil, "bg": nil, "attributes": 0}
	}
	row := func(text string) []map[string]any {
		var cells []map[string]any
		for _, character := range text {
			switch {
			case character == '한':
				cells = append(cells, cell(string(character), 2), cell("", 0))
			case character == ' ':
				cells = append(cells, cell("", 1))
			default:
				cells = append(cells, cell(string(character), 1))
			}
		}
		for len(cells) < 12 {
			cells = append(cells, cell("", 1))
		}
		return cells
	}
	// The last row is the input line of the program: a prompt, a dim suggestion and a cell of the other attributes with a link.
	input := []map[string]any{cell(">", 1), cell("", 1)}
	for _, character := range "hint" {
		dim := cell(string(character), 1)
		dim["fg"], dim["attributes"] = "#808080", 0x02
		input = append(input, dim)
	}
	styled := cell("L", 1)
	styled["attributes"], styled["link"] = 0x01|0x04|0x08|0x20, "https://example.com/"
	input = append(input, cell("", 1), styled)
	for len(input) < 12 {
		input = append(input, cell("", 1))
	}
	cells := append(append(row("Do it? 한글"), row(" > 1. Yes")...), input...)
	message, err := json.Marshal(map[string]any{"event": "screen", "sequence": 7, "segment": "boot-1", "number": 3, "base": true, "rows": 3,
		"cols": 12, "cursor": map[string]any{"visible": true, "row": 2, "col": 2}, "cells": cells})
	if err != nil {
		panic(err)
	}
	return message
}

// questionCells are the cells of core.tab.read for questionScreen, in the form of the rows of terminal.screen.rows: a blank cell has no
// ch, the continuation cell of a wide character has width 0, a row ends at its last cell that is not a blank of the default colors
// without attribute, and the attributes are booleans (docs/spec/plugins.md#background-sessions).
func questionCells() []any {
	cell := func(ch string, width int, flags ...string) map[string]any {
		cell := map[string]any{"width": float64(width), "bold": false, "italic": false, "underline": false, "inverse": false, "dim": false}
		if ch != "" {
			cell["ch"] = ch
		}
		for _, flag := range flags {
			cell[flag] = true
		}
		return cell
	}
	text := func(text string) []any {
		var cells []any
		for _, character := range text {
			switch character {
			case '한':
				cells = append(cells, cell(string(character), 2), cell("", 0))
			case ' ':
				cells = append(cells, cell("", 1))
			default:
				cells = append(cells, cell(string(character), 1))
			}
		}
		return cells
	}
	input := []any{cell(">", 1), cell("", 1)}
	for _, character := range "hint" {
		input = append(input, cell(string(character), 1, "dim"))
	}
	styled := cell("L", 1, "bold", "italic", "underline", "inverse")
	styled["link"] = "https://example.com/"
	input = append(input, cell("", 1), styled)
	return []any{text("Do it? 한글"), text(" > 1. Yes"), input}
}

func read(t *testing.T, h *backgroundHarness, tab string) (any, error) {
	t.Helper()
	var result any
	var failure error
	answered := false
	h.sessions.Read(tab, func(value any, err error) { result, failure, answered = value, err, true })
	h.pending.drain(t)
	if !answered {
		t.Fatal("core.tab.read did not answer")
	}
	return result, failure
}

func TestABackgroundSessionGivesTheProgramAndTheScreenOfAHiddenTab(t *testing.T) {
	h := newBackground()
	h.tabs = twoTabs()
	h.mounted["shown"] = true
	h.sidecar.answer = questionScreen()
	h.sync(t)
	equal(t, h.sessions.Holds("hidden"), true)
	equal(t, h.sessions.Holds("shown"), false)

	// The sidecar reports the program of the session: the window keeps it for core.grid.
	blocked := `{"state":"blocked","pid":4242,"app":"claude-code"}`
	h.deliver(t, "hidden", `{"event":"program.state","program":`+blocked+`}`)
	equal(t, h.programs, []string{"set hidden " + backgroundSidecar + " " + blocked})
	// The sidecar reports the activity of the session: the window keeps it for core.activity.
	h.deliver(t, "hidden", `{"event":"activity","activity":"attention"}`)
	equal(t, h.programs[len(h.programs)-1], "activity hidden "+backgroundSidecar+` "attention"`)

	// core.tab.read reads the screen of the session through screen.read and answers its rows as text and as cells.
	value, err := read(t, h, "hidden")
	if err != nil {
		t.Fatal(err)
	}
	answer, err := json.Marshal(value)
	if err != nil {
		t.Fatal(err)
	}
	var got map[string]any
	if err := json.Unmarshal(answer, &got); err != nil {
		t.Fatal(err)
	}
	equal(t, got["rows"], any([]any{"Do it? 한글", " > 1. Yes", "> hint L"}))
	equal(t, got["cursor"], any(map[string]any{"row": float64(2), "column": float64(2)}))
	equal(t, got["cells"], any(questionCells()))
	sends := h.sidecar.opened()
	equal(t, sends[len(sends)-1], sentMessage{"hidden", `{"operation":"screen.read"}`})
	equal(t, h.sidecar.asks, [][]string{{"bg-1"}})
	_, err = read(t, h, "shown")
	equal(t, err.Error(), "core.tab.read: tab shown has no background session")
	_, err = read(t, h, "absent")
	equal(t, err.Error(), "core.tab.read: tab absent is not open")

	// A reply that states an error is refused with its rule and reason.
	h.sidecar.answer = json.RawMessage(`{"error":"invalidParams","reason":"Session not open"}`)
	_, err = read(t, h, "hidden")
	equal(t, err.Error(), "core.tab.read: invalidParams: Session not open")

	// The tab is shown: its surface mounts and reports the program again, so the program of the background session ends.
	h.tabs[0].Active, h.tabs[1].Active = false, true
	h.mounted["hidden"] = true
	h.sync(t)
	equal(t, h.programs[len(h.programs)-1], "end hidden")
	equal(t, h.sessions.Holds("hidden"), false)
	equal(t, len(h.reports), 0)
}

// The read of the screen refuses a message with the texts of applyScreenMessage, judged on the shared cases of the screen message.
func TestTheScreenReadOfABackgroundSessionRefusesAMessageAsThePageDoes(t *testing.T) {
	raw, err := os.ReadFile("../../../docs/spec/cases/log-contract/replay/screen-message.json")
	if err != nil {
		t.Fatal(err)
	}
	var cases struct {
		Vectors []struct {
			Name    string          `json:"name"`
			Message json.RawMessage `json:"message"`
		} `json:"vectors"`
		Rejected []struct {
			Name    string          `json:"name"`
			Message json.RawMessage `json:"message"`
			Error   string          `json:"error"`
		} `json:"rejected"`
	}
	if err := json.Unmarshal(raw, &cases); err != nil {
		t.Fatal(err)
	}
	for _, vector := range cases.Vectors {
		if _, err := workbench.ScreenRead(vector.Message); err != nil {
			t.Errorf("%s: %v", vector.Name, err)
		}
	}
	for _, rejected := range cases.Rejected {
		_, err := workbench.ScreenRead(rejected.Message)
		if err == nil || err.Error() != rejected.Error {
			t.Errorf("%s: found %v, want %s", rejected.Name, err, rejected.Error)
		}
	}
}

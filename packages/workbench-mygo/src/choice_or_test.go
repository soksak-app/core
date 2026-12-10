package workbench

import (
	"encoding/json"
	"testing"
	"time"
)

// A choice param of a generated component takes one of its values in every host: a value that is none of them records one error of the
// writer and draws the default, and the same wrong value again records nothing (docs/spec/components/controls.json, F1987-38.47).
func TestAnOutOfChoiceValueRecordsOneErrorAndDrawsTheFallback(t *testing.T) {
	shell := &Shell{events: NewEvents(EventsOptions{
		Post:   func(func()) {},
		Report: func(line string) { t.Errorf("the writer reported %q", line) },
		Now:    time.Now,
		After:  func(time.Duration, func()) {},
	})}
	choices := []string{"secondary", "primary", "ghost", "danger"}
	if got := shell.choiceOr("controlsButton", "variant", "loud-f1987-38-47", "secondary", choices...); got != "secondary" {
		t.Fatalf("an out-of-choice variant draws %q, want the default secondary", got)
	}
	if got := shell.choiceOr("controlsButton", "variant", "ghost", "secondary", choices...); got != "ghost" {
		t.Fatalf("a value of the choices draws %q, want ghost", got)
	}
	shell.choiceOr("controlsButton", "variant", "loud-f1987-38-47", "secondary", choices...)
	var refusals int
	for _, entry := range shell.events.queue {
		var fields struct {
			Where string `json:"where"`
			Text  string `json:"text"`
		}
		if err := json.Unmarshal(entry.fields, &fields); err != nil {
			t.Fatalf("the stored fields %s are not a record: %v", entry.fields, err)
		}
		if fields.Where == "controlsButton" && fields.Text == "variant loud-f1987-38-47 is not one of secondary, primary, ghost, danger" {
			refusals++
		}
	}
	if refusals != 1 {
		t.Fatalf("the writer holds %d records of the refusal, want exactly one: %+v", refusals, shell.events.queue)
	}
}

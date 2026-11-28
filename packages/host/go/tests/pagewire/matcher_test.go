package pagewire_test

import (
	"encoding/json"
	"strings"
	"testing"

	"github.com/soksak-app/core/packages/host/go/tests/pagewire"
)

// matcherCase is a case with one call of the page that carries a variable identifier and one reply step.
func matcherCase(reply *pagewire.Reply) pagewire.Case {
	return pagewire.Case{
		Name:      "matcher-case",
		Variables: map[string]pagewire.VariableSpec{"generated-1": {Type: json.RawMessage(`"string"`), Example: json.RawMessage(`"c-example"`), Source: "page"}},
		Steps: []pagewire.Step{
			{Call: &pagewire.Call{Name: "workspace", Payload: json.RawMessage(`{"kind":"snapshot"}`), Cids: []string{"$generated-1"}}},
			{Reply: reply},
		},
	}
}

// contract: page.wire.matches-each-call-line-with-the-next-step
// The matcher compares each call line of the page with the next unplayed call step: the name, the payload, the identifiers and the reply.
func TestTheMatcherAcceptsTheLineOfTheNextCall(t *testing.T) {
	matcher, err := pagewire.NewMatcher(matcherCase(&pagewire.Reply{Result: json.RawMessage(`{"kind":"snapshot"}`)}))
	if err != nil {
		t.Fatal(err)
	}
	line := []byte(`{"name":"workspace","payload":{"kind":"snapshot"},"cids":["c-1"],"result":{"kind":"snapshot"}}`)
	if difference := matcher.Check(line); difference != "" {
		t.Fatalf("the matching line is refused: %s", difference)
	}
}

// contract: page.wire.matches-each-call-line-with-the-next-step
// The matcher fails at the first difference and names the call step, numbered as the producer numbers the steps of a case, and the field that differs.
func TestTheMatcherFailsAtTheFirstDifference(t *testing.T) {
	cases := map[string]struct {
		reply *pagewire.Reply
		line  string
		want  string
	}{
		"name":    {&pagewire.Reply{Result: json.RawMessage(`null`)}, `{"name":"log","payload":{"kind":"snapshot"},"cids":["c-1"],"result":null}`, "step 0"},
		"payload": {&pagewire.Reply{Result: json.RawMessage(`null`)}, `{"name":"workspace","payload":{"kind":"tabState"},"cids":["c-1"],"result":null}`, "step 0"},
		"result":  {&pagewire.Reply{Result: json.RawMessage(`{"kind":"snapshot"}`)}, `{"name":"workspace","payload":{"kind":"snapshot"},"cids":["c-1"],"result":{"kind":"other"}}`, "step 0"},
		"error":   {&pagewire.Reply{Error: stringPointer("boom")}, `{"name":"workspace","payload":{"kind":"snapshot"},"cids":["c-1"],"result":null}`, "step 0"},
	}
	for name, c := range cases {
		t.Run(name, func(t *testing.T) {
			matcher, err := pagewire.NewMatcher(matcherCase(c.reply))
			if err != nil {
				t.Fatal(err)
			}
			difference := matcher.Check([]byte(c.line))
			if !strings.Contains(difference, c.want) {
				t.Fatalf("the difference %q does not name %q", difference, c.want)
			}
		})
	}
}

// contract: page.wire.matches-each-call-line-with-the-next-step
// A call after the last step of the case is a difference, and a case with a notice step is refused before the first line.
func TestTheMatcherRefusesACallThatTheCaseDoesNotRecord(t *testing.T) {
	matcher, err := pagewire.NewMatcher(matcherCase(&pagewire.Reply{Result: json.RawMessage(`null`)}))
	if err != nil {
		t.Fatal(err)
	}
	line := `{"name":"workspace","payload":{"kind":"snapshot"},"cids":["c-1"],"result":null}`
	if difference := matcher.Check([]byte(line)); difference != "" {
		t.Fatalf("the first call is refused: %s", difference)
	}
	if difference := matcher.Check([]byte(line)); !strings.Contains(difference, "the case records no call") {
		t.Fatalf("a call after the last step gave %q", difference)
	}
	notice := pagewire.Case{Steps: []pagewire.Step{{Notice: &pagewire.Notice{Event: "workspace-changed"}}}}
	if _, err := pagewire.NewMatcher(notice); err == nil {
		t.Fatal("a case with a notice step is accepted, the windowed producer cannot match it yet")
	}
}

func stringPointer(text string) *string { return &text }

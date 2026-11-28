package pagewire_test

import (
	"encoding/json"
	"strings"
	"testing"

	"github.com/soksak-app/core/packages/host/go/tests/pagewire"
)

// windowCase is a case with the calls and the replies of the given steps.
func windowCase(steps []pagewire.Step) pagewire.Case {
	return pagewire.Case{
		Name:      "window-case",
		Variables: map[string]pagewire.VariableSpec{"text-1": {Type: json.RawMessage(`"string"`), Source: "host"}},
		Steps:     steps,
	}
}

// callStep is a call of the page with its reply.
func callStep(name, payload, result string) []pagewire.Step {
	reply := pagewire.Reply{Result: json.RawMessage(result)}
	return []pagewire.Step{
		{Call: &pagewire.Call{Name: name, Payload: json.RawMessage(payload)}},
		{Reply: &reply},
	}
}

func join(parts ...[]pagewire.Step) []pagewire.Step {
	var steps []pagewire.Step
	for _, part := range parts {
		steps = append(steps, part...)
	}
	return steps
}

// contract: page.wire.window-matches-calls-by-identity
// The window matcher accepts the calls of the page in any order, each call matching the first unplayed step with its name and payload.
func TestTheWindowMatcherAcceptsCallsInAnyOrder(t *testing.T) {
	kase := windowCase(join(callStep("appearance", "null", `{"mode":"dark"}`), callStep("workspace", `{"kind":"snapshot"}`, "null")))
	matcher, err := pagewire.NewWindowMatcher(nil, kase)
	if err != nil {
		t.Fatal(err)
	}
	if difference := matcher.Check([]byte(`{"name":"workspace","payload":{"kind":"snapshot"},"cids":[],"result":null}`)); difference != "" {
		t.Fatalf("the workspace call is refused: %s", difference)
	}
	if difference := matcher.Check([]byte(`{"name":"appearance","payload":null,"cids":[],"result":{"mode":"dark"}}`)); difference != "" {
		t.Fatalf("the appearance call is refused: %s", difference)
	}
	if difference := matcher.Finish(); difference != "" {
		t.Fatalf("the case is complete but Finish reports %s", difference)
	}
}

// contract: page.wire.window-matches-calls-by-identity
// Identical calls match among themselves in the order of the case, so the reply of the first call is the reply of the first step.
func TestTheWindowMatcherMatchesIdenticalCallsInCaseOrder(t *testing.T) {
	kase := windowCase(join(callStep("workspace", `{"kind":"snapshot"}`, `"first"`), callStep("workspace", `{"kind":"snapshot"}`, `"second"`)))
	matcher, err := pagewire.NewWindowMatcher(nil, kase)
	if err != nil {
		t.Fatal(err)
	}
	if difference := matcher.Check([]byte(`{"name":"workspace","payload":{"kind":"snapshot"},"cids":[],"result":"second"}`)); difference == "" {
		t.Fatal("the first call accepted the reply of the second step")
	}
}

// contract: page.wire.window-matches-calls-by-identity
// A call with no unplayed step that it matches fails at once, and the failure names the call.
func TestTheWindowMatcherFailsAtOnceForAnUnrecordedCall(t *testing.T) {
	kase := windowCase(callStep("appearance", "null", `{"mode":"dark"}`))
	matcher, err := pagewire.NewWindowMatcher(nil, kase)
	if err != nil {
		t.Fatal(err)
	}
	difference := matcher.Check([]byte(`{"name":"performance","payload":{"action":"off"},"cids":[],"result":null}`))
	if !strings.Contains(difference, "performance") {
		t.Fatalf("the difference %q does not name the unrecorded call", difference)
	}
}

// contract: page.wire.window-matches-calls-by-identity
// A step that is still unplayed when the case ends fails the case, and the failure names the step.
func TestTheWindowMatcherFailsAtTheEndForAnUnplayedStep(t *testing.T) {
	kase := windowCase(callStep("appearance", "null", `{"mode":"dark"}`))
	matcher, err := pagewire.NewWindowMatcher(nil, kase)
	if err != nil {
		t.Fatal(err)
	}
	if difference := matcher.Finish(); !strings.Contains(difference, "step 0") {
		t.Fatalf("Finish reports %q, want the unplayed step 0", difference)
	}
}

// contract: page.wire.window-matches-calls-by-identity
// The flush calls of log (clock and batch) are not matched: their timer decides how many there are.
func TestTheWindowMatcherIgnoresTheFlushStream(t *testing.T) {
	matcher, err := pagewire.NewWindowMatcher(nil, windowCase(nil))
	if err != nil {
		t.Fatal(err)
	}
	if difference := matcher.Check([]byte(`{"name":"log","payload":{"action":"clock"},"cids":[],"result":{"ts_us":1}}`)); difference != "" {
		t.Fatalf("a flush call is refused: %s", difference)
	}
	if difference := matcher.Finish(); difference != "" {
		t.Fatalf("a case without steps fails on a flush call: %s", difference)
	}
}

// contract: page.wire.window-matches-calls-by-identity
// A step is ready for its notice or command when every call step before its index is played.
func TestTheWindowMatcherReadinessFollowsThePlayedSteps(t *testing.T) {
	notice := pagewire.Step{Notice: &pagewire.Notice{Event: "settings"}}
	kase := windowCase(join(callStep("appearance", "null", `{"mode":"dark"}`), []pagewire.Step{notice}, callStep("performance", `{"action":"off"}`, "null")))
	matcher, err := pagewire.NewWindowMatcher(nil, kase)
	if err != nil {
		t.Fatal(err)
	}
	if matcher.Ready(2) {
		t.Fatal("the notice at index 2 is ready before the call at index 0 is played")
	}
	if difference := matcher.Check([]byte(`{"name":"appearance","payload":null,"cids":[],"result":{"mode":"dark"}}`)); difference != "" {
		t.Fatalf("the appearance call is refused: %s", difference)
	}
	if !matcher.Ready(2) {
		t.Fatal("the notice at index 2 is not ready after the call at index 0 is played")
	}
	if matcher.Ready(4) {
		t.Fatal("the step at index 4 is ready before the call at index 3 is played")
	}
}

// tempDirError is the error of a call whose text names the config folder of the run, followed by the rest of the text.
const tempDirError = "$temp-dir/plugins/registry.json does not exist; run sok registry use <index.json>"

// tempDirCase is a case whose call records the error tempDirError.
func tempDirCase(text string) pagewire.Case {
	return pagewire.Case{
		Name:      "temp-dir-case",
		Variables: map[string]pagewire.VariableSpec{"temp-dir": {Type: json.RawMessage(`"string"`), Source: "host"}},
		Steps: []pagewire.Step{
			{Call: &pagewire.Call{Name: "appUpdateState"}},
			{Reply: &pagewire.Reply{Error: &text}},
		},
	}
}

// contract: page.wire.window-matches-calls-by-identity
// An error text of a case matches the error of the call when the variable inside the text stands for a string and the rest of the text is
// the same.
func TestTheWindowMatcherMatchesAnErrorTextAroundItsVariable(t *testing.T) {
	matcher, err := pagewire.NewWindowMatcher(nil, tempDirCase(tempDirError))
	if err != nil {
		t.Fatal(err)
	}
	line := `{"name":"appUpdateState","payload":null,"cids":[],"error":"/private/var/folders/x/T/run/001/plugins/registry.json does not exist; run sok registry use <index.json>"}`
	if difference := matcher.Check([]byte(line)); difference != "" {
		t.Fatalf("the error text with the variable is refused: %s", difference)
	}
}

// contract: page.wire.window-matches-calls-by-identity
// An error text that differs from the text of the case fails, even when the variable part of it matches.
func TestTheWindowMatcherRefusesAnErrorTextThatDiffers(t *testing.T) {
	matcher, err := pagewire.NewWindowMatcher(nil, tempDirCase(tempDirError))
	if err != nil {
		t.Fatal(err)
	}
	line := `{"name":"appUpdateState","payload":null,"cids":[],"error":"/private/var/folders/x/T/run/001/plugins/other.json does not exist; run sok registry use <index.json>"}`
	if difference := matcher.Check([]byte(line)); difference == "" {
		t.Fatal("an error text with a different rest is accepted")
	}
}

// contract: page.wire.window-matches-calls-by-identity
// An error text that is only a variable is refused when the matcher is built, because it would match any text.
func TestTheWindowMatcherRefusesAnErrorThatIsOnlyAVariable(t *testing.T) {
	if _, err := pagewire.NewWindowMatcher(nil, tempDirCase("$temp-dir")); err == nil {
		t.Fatal("an error text that is only a variable is accepted")
	}
}

// contract: page.wire.window-matches-calls-by-identity
// A listen step records no call: host.on registers through the native listener of the page, so the window passes over the step, and a
// call named listen is refused because no step records it.
// contract: pagewire.window.listen-step-records-no-call
func TestTheWindowMatcherPassesOverAListenStep(t *testing.T) {
	kase := windowCase([]pagewire.Step{{Listen: &pagewire.Listen{Event: "settings"}}})
	matcher, err := pagewire.NewWindowMatcher(nil, kase)
	if err != nil {
		t.Fatal(err)
	}
	if finish := matcher.Finish(); finish != "" {
		t.Fatalf("the case with only a listen step does not end: %s", finish)
	}
	if difference := matcher.Check([]byte(`{"name":"listen","payload":{"event":"settings"},"cids":[],"result":null}`)); difference == "" {
		t.Fatal("a listen call that no step records is accepted")
	}
}

// contract: pagewire.window.filtered-call-passes-over
func TestTheWindowMatcherPassesOverAFilteredCall(t *testing.T) {
	kase := windowCase(callStep("appearance", "null", `{"mode":"dark"}`))
	kase.Filter = []string{"notificationState"}
	matcher, err := pagewire.NewWindowMatcher(nil, kase)
	if err != nil {
		t.Fatal(err)
	}
	if difference := matcher.Check([]byte(`{"name":"notificationState","payload":null,"cids":[],"result":null}`)); difference != "" {
		t.Fatalf("the window matcher reported the filtered call: %s", difference)
	}
	if difference := matcher.Check([]byte(`{"name":"appearance","payload":null,"cids":[],"result":{"mode":"dark"}}`)); difference != "" {
		t.Fatalf("the window matcher did not match the recorded call after the filtered one: %s", difference)
	}
	if finish := matcher.Finish(); finish != "" {
		t.Fatalf("the case is not finished: %s", finish)
	}
}

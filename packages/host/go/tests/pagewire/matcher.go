package pagewire

import (
	"encoding/json"
	"errors"
	"fmt"
	"regexp"
	"slices"
	"strings"
)

// Matcher holds the position of the windowed producer in a case and its start case. The steps of the start case play before the steps of
// the case. Each call step is followed by its reply step (docs/spec/cases/page-wire/README.md#producer-runs). The flush calls of the host
// method log (clock and batch) keep a cursor of their own, and the other calls keep a second cursor.
type Matcher struct {
	flushes   []pair
	others    []pair
	nextFlush int
	nextOther int
	// variables holds the variables of the start case and of the case; the variables of the case take the names of the start case.
	variables map[string]VariableSpec
}

// pair is one call step with its reply step and the index of the call step in the steps of the start case and the case together.
type pair struct {
	index int
	call  *Call
	reply *Reply
}

// NewMatcher returns the matcher of a case, after the steps of start when start is not nil. A step that the windowed producer does not
// match yet is refused: a notice, a listen, a change or a close needs the channel of the notices and the window.
func NewMatcher(start *Case, kase Case) (*Matcher, error) {
	var steps []Step
	if start != nil {
		steps = append(steps, start.Steps...)
	}
	steps = append(steps, kase.Steps...)
	if len(steps)%2 != 0 {
		return nil, errors.New("the steps are not call and reply pairs")
	}
	for i, step := range steps {
		switch {
		case step.Notice != nil:
			return nil, fmt.Errorf("step %d is a notice, which the windowed producer does not match yet", i)
		case step.Listen != nil:
			return nil, fmt.Errorf("step %d is a listen, which the windowed producer does not match yet", i)
		case len(step.Change) > 0 && string(step.Change) != "null":
			return nil, fmt.Errorf("step %d is a change, which the windowed producer does not match yet", i)
		case len(step.Close) > 0 && string(step.Close) != "null":
			return nil, fmt.Errorf("step %d is a close, which the windowed producer does not match yet", i)
		}
	}
	m := &Matcher{variables: map[string]VariableSpec{}}
	if start != nil {
		for name, spec := range start.Variables {
			m.variables[name] = spec
		}
	}
	for name, spec := range kase.Variables {
		m.variables[name] = spec
	}
	for i := 0; i < len(steps); i += 2 {
		if steps[i].Call == nil || steps[i+1].Reply == nil {
			return nil, fmt.Errorf("step %d is not a call followed by its reply", i)
		}
		p := pair{index: i, call: steps[i].Call, reply: steps[i+1].Reply}
		if isFlushCall(p.call.Name, p.call.Payload) {
			m.flushes = append(m.flushes, p)
		} else {
			m.others = append(m.others, p)
		}
	}
	return m, nil
}

// callLine is one call line of the page: the call and the reply that the host gave.
type callLine struct {
	Name    string          `json:"name"`
	Payload json.RawMessage `json:"payload"`
	Cids    []string        `json:"cids"`
	Result  json.RawMessage `json:"result"`
	Error   *string         `json:"error"`
}

// isFlushCall reports whether a call is a flush of the log: the host method log with the action clock or batch.
func isFlushCall(name string, payload json.RawMessage) bool {
	if name != "log" || len(payload) == 0 {
		return false
	}
	var request struct {
		Action string `json:"action"`
	}
	if err := json.Unmarshal(payload, &request); err != nil {
		return false
	}
	return request.Action == "clock" || request.Action == "batch"
}

// Check compares one call line with the next unplayed call step of its stream and that step's reply. It returns "" on a match and the first
// difference otherwise.
func (m *Matcher) Check(line []byte) string {
	var got callLine
	if err := json.Unmarshal(line, &got); err != nil {
		return fmt.Sprintf("the call line is not JSON: %v", err)
	}
	var list []pair
	var cursor *int
	if isFlushCall(got.Name, got.Payload) {
		list, cursor = m.flushes, &m.nextFlush
	} else {
		list, cursor = m.others, &m.nextOther
	}
	if *cursor >= len(list) {
		return fmt.Sprintf("the case records no call, the page calls %s", got.Name)
	}
	p := list[*cursor]
	*cursor++
	return p.check(got, m.variables)
}

// check compares a call line with one call step and its reply.
func (p pair) check(got callLine, variables map[string]VariableSpec) string {
	i, call, reply := p.index, p.call, p.reply
	if got.Name != call.Name {
		return fmt.Sprintf("step %d: the page calls %s, the case records %s", i, got.Name, call.Name)
	}
	payload, err := decodeOptional(got.Payload)
	if err != nil {
		return fmt.Sprintf("step %d: the payload is not JSON: %v", i, err)
	}
	if difference := Difference(call.Payload, payload, variables); difference != "" {
		return fmt.Sprintf("step %d: %s: %s", i, call.Name, difference)
	}
	if len(got.Cids) != len(call.Cids) {
		return fmt.Sprintf("step %d: %s carries %d identifiers, the case records %d", i, call.Name, len(got.Cids), len(call.Cids))
	}
	for j := range call.Cids {
		if difference := match(fmt.Sprintf("cids[%d]", j), call.Cids[j], got.Cids[j], variables); difference != "" {
			return fmt.Sprintf("step %d: %s: %s", i, call.Name, difference)
		}
	}
	if reply.Error != nil {
		if got.Error == nil || errorDifference(*reply.Error, *got.Error, variables) != "" {
			return fmt.Sprintf("step %d: %s returned %s, the case records the error %q", i, call.Name, errorText(got.Error), *reply.Error)
		}
		return ""
	}
	if got.Error != nil {
		return fmt.Sprintf("step %d: %s returned the error %q, the case records the result %s", i, call.Name, *got.Error, reply.Result)
	}
	result, err := decodeOptional(got.Result)
	if err != nil {
		return fmt.Sprintf("step %d: the result is not JSON: %v", i, err)
	}
	if difference := Difference(reply.Result, result, variables); difference != "" {
		return fmt.Sprintf("step %d: %s: %s", i, call.Name, difference)
	}
	return ""
}

// decodeOptional decodes the JSON value of a line, and an absent value is nil.
func decodeOptional(data json.RawMessage) (any, error) {
	if len(data) == 0 {
		return nil, nil
	}
	return decodeWithNumbers(data)
}

// errorText is the text of an error of a line, or "no error" when the line has none.
func errorText(text *string) string {
	if text == nil {
		return "no error"
	}
	return fmt.Sprintf("the error %q", *text)
}

// errorVariable is a variable inside an error text of a case.
var errorVariable = regexp.MustCompile(`\$[a-z][a-z0-9-]*`)

// errorDifference compares the error text of a case with the error of a call. Each variable inside the text stands for a string of
// its own type, and the rest of the text must be the same, so the case names only the part of the text that the run chooses.
func errorDifference(want, got string, variables map[string]VariableSpec) string {
	tokens := errorVariable.FindAllStringIndex(want, -1)
	if len(tokens) == 0 {
		if want == got {
			return ""
		}
		return fmt.Sprintf("the error is %q, the case records %q", got, want)
	}
	var pattern strings.Builder
	pattern.WriteString("^")
	last := 0
	for _, token := range tokens {
		pattern.WriteString(regexp.QuoteMeta(want[last:token[0]]))
		name := want[token[0]+1 : token[1]]
		spec, declared := variables[name]
		if !declared {
			return fmt.Sprintf("the variable $%s is not declared", name)
		}
		if !slices.Contains(spec.Types(), "string") {
			return fmt.Sprintf("the variable $%s is not a string, which an error text needs", name)
		}
		pattern.WriteString("(.+?)")
		last = token[1]
	}
	pattern.WriteString(regexp.QuoteMeta(want[last:]) + "$")
	if !regexp.MustCompile(pattern.String()).MatchString(got) {
		return fmt.Sprintf("the error is %q, the case records %q", got, want)
	}
	return ""
}

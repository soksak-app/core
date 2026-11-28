package pagewire

import (
	"encoding/json"
	"errors"
	"fmt"
)

// Matcher holds the position of the windowed producer in a case: the call steps that the page has played in order. Each call step
// is followed by its reply step (docs/spec/cases/page-wire/README.md#producer-runs).
type Matcher struct {
	kase Case
	next int
}

// NewMatcher returns the matcher of a case. A case with a step that the windowed producer does not match yet is refused: a notice, a
// listen, a change or a close needs the channel of the notices and the window, and the steps are call and reply pairs.
func NewMatcher(kase Case) (*Matcher, error) {
	if len(kase.Steps)%2 != 0 {
		return nil, errors.New("the steps are not call and reply pairs")
	}
	for i, step := range kase.Steps {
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
		if i%2 == 0 && (step.Call == nil || kase.Steps[i+1].Reply == nil) {
			return nil, fmt.Errorf("step %d is not a call followed by its reply", i)
		}
	}
	return &Matcher{kase: kase}, nil
}

// callLine is one call line of the page: the call and the reply that the host gave.
type callLine struct {
	Name    string          `json:"name"`
	Payload json.RawMessage `json:"payload"`
	Cids    []string        `json:"cids"`
	Result  json.RawMessage `json:"result"`
	Error   *string         `json:"error"`
}

// Check compares one call line with the next unplayed call step and its reply. It returns "" on a match and the first difference
// otherwise, and a difference of a call after the last step names the call.
func (m *Matcher) Check(line []byte) string {
	var got callLine
	if err := json.Unmarshal(line, &got); err != nil {
		return fmt.Sprintf("the call line is not JSON: %v", err)
	}
	i := m.next * 2
	if i >= len(m.kase.Steps) {
		return fmt.Sprintf("the case records no call after step %d, the page calls %s", i-1, got.Name)
	}
	m.next++
	call, reply := m.kase.Steps[i].Call, m.kase.Steps[i+1].Reply
	if got.Name != call.Name {
		return fmt.Sprintf("step %d: the page calls %s, the case records %s", i, got.Name, call.Name)
	}
	payload, err := decodeOptional(got.Payload)
	if err != nil {
		return fmt.Sprintf("step %d: the payload is not JSON: %v", i, err)
	}
	if difference := Difference(call.Payload, payload, m.kase.Variables); difference != "" {
		return fmt.Sprintf("step %d: %s: %s", i, call.Name, difference)
	}
	if len(got.Cids) != len(call.Cids) {
		return fmt.Sprintf("step %d: %s carries %d identifiers, the case records %d", i, call.Name, len(got.Cids), len(call.Cids))
	}
	for j := range call.Cids {
		if difference := match(fmt.Sprintf("cids[%d]", j), call.Cids[j], got.Cids[j], m.kase.Variables); difference != "" {
			return fmt.Sprintf("step %d: %s: %s", i, call.Name, difference)
		}
	}
	if reply.Error != nil {
		if got.Error == nil || *got.Error != *reply.Error {
			return fmt.Sprintf("step %d: %s returned %v, the case records the error %q", i, call.Name, errorText(got.Error), *reply.Error)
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
	if difference := Difference(reply.Result, result, m.kase.Variables); difference != "" {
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

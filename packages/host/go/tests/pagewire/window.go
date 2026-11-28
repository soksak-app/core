package pagewire

import (
	"encoding/json"
	"fmt"
)

// WindowMatcher matches the call lines of a page in a window by identity, not by order (docs/spec/cases/page-wire/README.md#producer-runs).
// Each call line matches the first unplayed step with its name and payload, so identical calls match in the order of the case. A call
// line that no unplayed step records fails at once, and a step that stays unplayed fails the case at its end. The flush calls of log
// (clock and batch) are not matched, because the timer of the batcher decides how many of them the page sends.
type WindowMatcher struct {
	entries   []windowEntry
	variables map[string]VariableSpec
	// filter holds the call names that the case answers without a step (docs/spec/cases/page-wire/README.md#members), so a call of
	// one of them is not matched.
	filter map[string]bool
}

// windowEntry is one call step with its reply, or one listen step as a call, and whether the page has made the call.
type windowEntry struct {
	pair   pair
	played bool
}

// NewWindowMatcher returns the matcher of a case in a window, after the steps of start when start is not nil. A change or a close step is
// refused: the window producer does not change the state of the window yet.
func NewWindowMatcher(start *Case, kase Case) (*WindowMatcher, error) {
	var steps []Step
	if start != nil {
		steps = append(steps, start.Steps...)
	}
	steps = append(steps, kase.Steps...)
	m := &WindowMatcher{variables: map[string]VariableSpec{}, filter: map[string]bool{}}
	if start != nil {
		for name, spec := range start.Variables {
			m.variables[name] = spec
		}
		for _, name := range start.Filter {
			m.filter[name] = true
		}
	}
	for _, name := range kase.Filter {
		m.filter[name] = true
	}
	for name, spec := range kase.Variables {
		m.variables[name] = spec
	}
	for i := 0; i < len(steps); i++ {
		step := steps[i]
		switch {
		case len(step.Change) > 0 && string(step.Change) != "null":
			// The window run writes the stored workspace of a change before the notice that follows it; no other state is written.
			_, isWorkspace, err := WorkspaceChange(step.Change)
			if err != nil {
				return nil, fmt.Errorf("step %d: %w", i, err)
			}
			if !isWorkspace {
				return nil, fmt.Errorf("step %d is a change of another state than workspace, which the window producer does not write", i)
			}
		case len(step.Close) > 0 && string(step.Close) != "null":
			return nil, fmt.Errorf("step %d is a close, which the window producer does not match yet", i)
		case step.Notice != nil:
			// A notice is written to the child when its ready (Ready), and the page does not call for it.
		case step.Listen != nil:
			// host.on registers through the native listener of the page and makes no host call, so the window has no call to match.
		case step.Call != nil:
			if i+1 >= len(steps) || steps[i+1].Reply == nil {
				return nil, fmt.Errorf("step %d is a call that is not followed by its reply", i)
			}
			if !isFlushCall(step.Call.Name, step.Call.Payload) {
				m.entries = append(m.entries, windowEntry{pair: pair{index: i, call: step.Call, reply: steps[i+1].Reply}})
			}
			i++
		default:
			return nil, fmt.Errorf("step %d is a reply without its call", i)
		}
	}
	for _, entry := range m.entries {
		if entry.pair.reply.Error != nil && variablePattern.MatchString(*entry.pair.reply.Error) {
			return nil, fmt.Errorf("step %d: the error text %s is only a variable, which would match any text: name the text around the variable", entry.pair.index, *entry.pair.reply.Error)
		}
	}
	return m, nil
}

// Check compares one call line with the first unplayed step that has its name and payload, and returns "" on a match. A line that no
// unplayed step records returns its difference at once.
func (m *WindowMatcher) Check(line []byte) string {
	var got callLine
	if err := json.Unmarshal(line, &got); err != nil {
		return fmt.Sprintf("the call line is not JSON: %v", err)
	}
	if isFlushCall(got.Name, got.Payload) || m.filter[got.Name] {
		return ""
	}
	payload, err := decodeOptional(got.Payload)
	if err != nil {
		return fmt.Sprintf("the payload is not JSON: %v", err)
	}
	nearest := -1
	for i := range m.entries {
		entry := &m.entries[i]
		if entry.played || entry.pair.call.Name != got.Name {
			continue
		}
		if Difference(entry.pair.call.Payload, payload, m.variables) != "" {
			if nearest < 0 {
				nearest = i
			}
			continue
		}
		entry.played = true
		return entry.pair.check(got, m.variables)
	}
	if nearest >= 0 {
		entry := m.entries[nearest]
		return fmt.Sprintf("step %d: %s: %s", entry.pair.index, got.Name, Difference(entry.pair.call.Payload, payload, m.variables))
	}
	return fmt.Sprintf("the page calls %s, which no unplayed step records", got.Name)
}

// Ready reports whether a notice or a command at the step with the index index may be written: every call step before that index is
// played.
func (m *WindowMatcher) Ready(index int) bool {
	for _, entry := range m.entries {
		if entry.pair.index < index && !entry.played {
			return false
		}
	}
	return true
}

// Finish returns "" when every step is played, and the first step that the page did not call otherwise.
func (m *WindowMatcher) Finish() string {
	for _, entry := range m.entries {
		if !entry.played {
			return fmt.Sprintf("step %d: the case records %s, which the page did not call", entry.pair.index, entry.pair.call.Name)
		}
	}
	return ""
}

package workbench

import (
	"encoding/json"
	"fmt"
)

// backgroundPrograms holds the program state of each tab that holds a background session, from the event program.state of its sidecar,
// and the shown error of an invalid value, by tab id (docs/spec/program-state.md#background-sessions), and its activity from the event
// activity with the shown error of an invalid value (docs/spec/activity.md#activity-of-a-tab).
type backgroundPrograms struct {
	states         map[string]*ProgramState
	errors         map[string]string
	activities     map[string]string
	activityErrors map[string]string
}

// backgroundActivity keeps the value of the event activity that the sidecar of the background session of tab sent, shows or withdraws
// the error of an invalid value, and derives the activities of the window again.
func (s *Shell) backgroundActivity(tab, sidecar string, raw json.RawMessage) {
	held := &s.background
	if held.activities == nil {
		held.activities, held.activityErrors = map[string]string{}, map[string]string{}
	}
	var value any
	text := ""
	level := ""
	if err := json.Unmarshal(raw, &value); err != nil {
		text = fmt.Sprintf("%s reports activity on tab %s: %s", sidecar, tab, err)
	} else if got, err := BackgroundActivity(sidecar, tab, value); err != nil {
		text = err.Error()
	} else {
		level = got
	}
	before := held.activities[tab]
	if level == "" {
		delete(held.activities, tab)
	} else {
		held.activities[tab] = level
	}
	if text != held.activityErrors[tab] {
		if text == "" {
			delete(held.activityErrors, tab)
		} else {
			held.activityErrors[tab] = text
		}
		s.backgroundActivityError(tab, text)
	}
	if level != before {
		s.activity.Refresh()
	}
}

// backgroundProgram keeps the value of the event program.state that the sidecar of the background session of tab sent, and shows or
// withdraws the error of an invalid value.
func (s *Shell) backgroundProgram(tab, sidecar string, raw json.RawMessage) {
	held := &s.background
	if held.states == nil {
		held.states, held.errors = map[string]*ProgramState{}, map[string]string{}
	}
	var value any
	text := ""
	program := (*ProgramState)(nil)
	if err := json.Unmarshal(raw, &value); err != nil {
		text = fmt.Sprintf("%s reports program.state on tab %s: %s", sidecar, tab, err)
	} else if state, problem := ProgramValue(value); problem != "" {
		text = fmt.Sprintf("%s reports program.state on tab %s: %s", sidecar, tab, problem)
	} else {
		program = state
	}
	if program == nil {
		delete(held.states, tab)
	} else {
		held.states[tab] = program
	}
	if text != held.errors[tab] {
		if text == "" {
			delete(held.errors, tab)
		} else {
			held.errors[tab] = text
		}
		s.programError(tab, text)
	}
	s.activityChanged()
}

// backgroundProgramEnd ends the program state and the activity of the background session of tab, which ended because its surface mounted
// or the tab left the window; the mounted surface reports them again.
func (s *Shell) backgroundProgramEnd(tab string) {
	held := &s.background
	_, had := held.states[tab]
	delete(held.states, tab)
	if _, shown := held.errors[tab]; shown {
		delete(held.errors, tab)
		s.programError(tab, "")
	}
	_, leveled := held.activities[tab]
	delete(held.activities, tab)
	if _, shown := held.activityErrors[tab]; shown {
		delete(held.activityErrors, tab)
		s.backgroundActivityError(tab, "")
	}
	if leveled {
		s.activity.Refresh()
	}
	if had {
		s.activityChanged()
	}
}

// tabProgram is the program state of a tab for core.grid and the tab overlays: the value of the declared status of its mounted surface,
// else the value of its background session, or nil (docs/spec/program-state.md#background-sessions).
func (s *Shell) tabProgram(tab string) *ProgramState {
	if program := s.activity.Programs()[tab]; program != nil {
		return program
	}
	return s.background.states[tab]
}

// registerBackgroundRead registers core.tab.read, which any surface may call (docs/spec/plugins.md#background-sessions).
func (s *Shell) registerBackgroundRead() {
	type readParam struct {
		Tab string `json:"tab"`
	}
	s.registry.CommandLater("core.tab.read", func(raw json.RawMessage, answer func(any, error)) {
		value, err := params[readParam](raw)
		if err != nil {
			answer(nil, fmt.Errorf("core.tab.read: %w", err))
			return
		}
		s.tabs.background.Read(value.Tab, answer)
	})
}

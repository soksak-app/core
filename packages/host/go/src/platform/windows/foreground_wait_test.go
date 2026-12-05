package windows

import (
	"errors"
	"reflect"
	"testing"
	"time"
)

// foregroundStage is a source of a wait for the foreground that a test drives: the test sets the foreground, sends the changes and
// fires the bound, and the stage records each watch, stop, bound and cancel.
type foregroundStage struct {
	foreground uintptr
	refuse     error
	changed    func()
	bound      func()
	log        []string
	answers    []error
}

func (s *foregroundStage) source() foregroundSource {
	return foregroundSource{
		read: func() uintptr {
			s.log = append(s.log, "read")
			return s.foreground
		},
		watch: func(changed func()) (func(), error) {
			if s.refuse != nil {
				return nil, s.refuse
			}
			s.log = append(s.log, "watch")
			s.changed = changed
			return func() { s.log = append(s.log, "stop") }, nil
		},
		after: func(wait time.Duration, fire func()) func() {
			s.log = append(s.log, "bound "+wait.String())
			s.bound = fire
			return func() { s.log = append(s.log, "cancel") }
		},
	}
}

func (s *foregroundStage) wait(window uintptr) {
	waitForeground(window, s.source(), 5*time.Second, func(err error) {
		s.log = append(s.log, "done")
		s.answers = append(s.answers, err)
	})
}

// contract: platform.windows.foreground.change-ends-the-wait
func TestAForegroundChangeToTheWindowEndsTheWait(t *testing.T) {
	stage := &foregroundStage{foreground: 1}
	stage.wait(7)
	stage.foreground = 3
	stage.changed()
	stage.foreground = 7
	stage.changed()
	stage.changed()
	want := []string{"watch", "read", "bound 5s", "read", "read", "stop", "cancel", "done"}
	if !reflect.DeepEqual(stage.log, want) || !reflect.DeepEqual(stage.answers, []error{nil}) {
		t.Fatalf("log %v answers %v, want %v and one nil", stage.log, stage.answers, want)
	}
}

// contract: platform.windows.foreground.window-in-front-ends-at-once
func TestAWindowThatHoldsTheForegroundEndsTheWaitAtOnce(t *testing.T) {
	stage := &foregroundStage{foreground: 7}
	stage.wait(7)
	want := []string{"watch", "read", "stop", "done"}
	if !reflect.DeepEqual(stage.log, want) || !reflect.DeepEqual(stage.answers, []error{nil}) || stage.bound != nil {
		t.Fatalf("log %v answers %v bound %v, want %v, one nil and no bound", stage.log, stage.answers, stage.bound != nil, want)
	}
}

// contract: platform.windows.foreground.bound-ends-the-wait
func TestTheBoundEndsAWaitThatNoChangeEnds(t *testing.T) {
	stage := &foregroundStage{foreground: 1}
	stage.wait(7)
	stage.bound()
	stage.foreground = 7
	stage.changed()
	want := []string{"watch", "read", "bound 5s", "stop", "cancel", "done"}
	if !reflect.DeepEqual(stage.log, want) || len(stage.answers) != 1 || stage.answers[0] == nil ||
		stage.answers[0].Error() != "the system did not give the window the foreground within 5s" {
		t.Fatalf("log %v answers %v, want %v and the bound error", stage.log, stage.answers, want)
	}
}

// contract: platform.windows.foreground.refused-watch-fails-the-wait
func TestARefusedWatchFailsTheWaitWithoutABound(t *testing.T) {
	stage := &foregroundStage{foreground: 1, refuse: errors.New("SetWinEventHook: refused")}
	stage.wait(7)
	if !reflect.DeepEqual(stage.log, []string{"done"}) || len(stage.answers) != 1 || stage.answers[0] == nil ||
		stage.answers[0].Error() != "foreground watch: SetWinEventHook: refused" {
		t.Fatalf("log %v answers %v, want only done with the watch error", stage.log, stage.answers)
	}
}

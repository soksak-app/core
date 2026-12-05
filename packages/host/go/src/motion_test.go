package host

import (
	"reflect"
	"testing"
)

// motionWindow is a window of a test that records the events that the host emits to it.
type motionWindow struct {
	frontendNumbered
	events []map[string]any
}

func (w *motionWindow) Emit(name string, data ...any) {
	if name == "motion" {
		w.events = append(w.events, data[0].(map[string]any))
	}
}

// The reduced motion override of a window is the platform value until it is set; each set records the override and emits the
// motion event with {reduce}, and nil restores the platform value with reduce null (docs/spec/endpoint.md#diagnostic-builds).
// contract: diagnostics.motion.override-is-the-platform-value-until-set
func TestTheMotionOverrideIsRecordedAndEmittedWithEachSet(t *testing.T) {
	window := &motionWindow{frontendNumbered: frontendNumbered{id: 4}}
	s := &Surfaces{window: window}
	h := &Host{windows: map[uint]*Surfaces{4: s}}
	if got := ReduceMotionOf(h, window); got != nil {
		t.Fatalf("a new window has the override %v, want the platform value", *got)
	}
	reduce := true
	s.SetReduceMotion(&reduce)
	if got := ReduceMotionOf(h, window); got == nil || !*got {
		t.Fatalf("the override after reduce true is %v, want true", got)
	}
	s.SetReduceMotion(nil)
	if got := s.ReduceMotion(); got != nil {
		t.Fatalf("the override after nil is %v, want the platform value", *got)
	}
	want := []map[string]any{{"reduce": &reduce}, {"reduce": (*bool)(nil)}}
	if !reflect.DeepEqual(window.events, want) {
		t.Fatalf("the motion events are %v, want reduce true then null", window.events)
	}
}

// A window that the host does not hold has no override.
// contract: diagnostics.motion.window-not-held-has-no-override
func TestAWindowThatTheHostDoesNotHoldHasNoMotionOverride(t *testing.T) {
	h := &Host{windows: map[uint]*Surfaces{}}
	if got := ReduceMotionOf(h, &motionWindow{frontendNumbered: frontendNumbered{id: 9}}); got != nil {
		t.Fatalf("an unknown window has the override %v", *got)
	}
}

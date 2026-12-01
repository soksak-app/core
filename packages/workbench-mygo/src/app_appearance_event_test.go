package workbench

import (
	"testing"
	"time"
)

// The host announces each change of the application appearance to every window as the event appearance. This workbench follows the
// appearance through the watch of the application (ObserveAppearance), so a window leaves the event and records no error for it; an
// event that no part of the workbench knows is still recorded as an error.
func TestAWindowLeavesTheAppearanceEventOfTheHost(t *testing.T) {
	shell := &Shell{events: NewEvents(EventsOptions{
		Post:   func(func()) {},
		Report: func(line string) { t.Errorf("the writer reported %q", line) },
		Now:    time.Now,
		After:  func(time.Duration, func()) {},
	})}
	shell.eventLeft("appearance")
	if count := len(shell.events.queue); count != 0 {
		t.Fatalf("the event appearance of the host stored %d events, want none", count)
	}
	shell.eventLeft("never-announced")
	if count := len(shell.events.queue); count != 1 {
		t.Fatalf("an unknown event stored %d events, want its error", count)
	}
}

package workbench

import "testing"

// Each segment of a Segmented is one choice entry of the status, with its label, its on state and the command of its setting with its value, and
// it lists no options (docs/spec/settings.md#controls). The setting focusInd is the two-value Segmented of the look page, border and corner.
func TestEachSegmentIsOneChoiceEntryOfItsSetting(t *testing.T) {
	store, err := NewSettingsStore(nil, nil)
	if err != nil {
		t.Fatalf("the settings store is refused: %v", err)
	}
	s := &Shell{settings: store, settingsState: newSettingsTab()}
	b := &settingsBuilder{model: &settingsModel{labels: map[string]string{}}, counts: map[string]int{}, descriptions: map[string]string{}}
	if err := s.buildLook(b); err != nil {
		t.Fatalf("the look page is refused: %v", err)
	}
	var entries []*SettingsControl
	for _, control := range b.model.controls {
		if control.Name == "core.settings-tab.choice" && control.Key != nil && *control.Key == "focusInd" {
			entries = append(entries, control)
		}
	}
	want := []string{"border", "corner"}
	if len(entries) != len(want) {
		t.Fatalf("the status lists %d choice entries of focusInd, want %d, one per segment", len(entries), len(want))
	}
	on := 0
	for index, entry := range entries {
		if entry.Label != want[index] {
			t.Fatalf("choice entry %d of focusInd has label %q, want %q", index, entry.Label, want[index])
		}
		if entry.On == nil {
			t.Fatalf("the choice entry %q of focusInd has no on state", entry.Label)
		}
		if *entry.On {
			on++
		}
		if entry.Options != nil {
			t.Fatalf("the choice entry %q of focusInd lists options %v, want none", entry.Label, entry.Options)
		}
		if entry.Command == nil || entry.Command.Name != "core.settings.change" {
			t.Fatalf("the choice entry %q of focusInd has command %+v, want core.settings.change", entry.Label, entry.Command)
		}
		// The command of a segment carries the value that the segment writes, as the page reports it.
		if got := entry.Command.Params["value"]; got != want[index] {
			t.Fatalf("the command of the choice entry %q of focusInd writes the value %v, want %q", entry.Label, got, want[index])
		}
	}
	if on != 1 {
		t.Fatalf("%d choice entries of focusInd are on, want 1", on)
	}
}

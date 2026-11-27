package workbench

import "testing"

// Each segment of a Segmented is one choice entry of the status, with its label, its on state and the command of its setting, and
// it lists no options (docs/spec/settings.md#controls).
func TestEachSegmentIsOneChoiceEntryOfItsSetting(t *testing.T) {
	store, err := NewSettingsStore(nil, nil)
	if err != nil {
		t.Fatalf("the settings store is refused: %v", err)
	}
	s := &Shell{settings: store, settingsTab: newSettingsTab()}
	b := &settingsBuilder{model: &settingsModel{labels: map[string]string{}}, counts: map[string]int{}, descriptions: map[string]string{}}
	if err := s.buildLook(b); err != nil {
		t.Fatalf("the look page is refused: %v", err)
	}
	var entries []*SettingsControl
	for _, control := range b.model.controls {
		if control.Name == "core.settings-tab.choice" && control.Key != nil && *control.Key == "mode" {
			entries = append(entries, control)
		}
	}
	if len(entries) != 2 {
		t.Fatalf("the status lists %d choice entries of mode, want 2, one per segment", len(entries))
	}
	on := 0
	for _, entry := range entries {
		if entry.Label != "어두움" && entry.Label != "밝음" {
			t.Fatalf("a choice entry of mode has label %q, want 어두움 or 밝음", entry.Label)
		}
		if entry.On == nil {
			t.Fatalf("the choice entry %q of mode has no on state", entry.Label)
		}
		if *entry.On {
			on++
		}
		if entry.Options != nil {
			t.Fatalf("the choice entry %q of mode lists options %v, want none", entry.Label, entry.Options)
		}
		if entry.Command == nil || entry.Command.Name != "core.settings.change" {
			t.Fatalf("the choice entry %q of mode has command %+v, want core.settings.change", entry.Label, entry.Command)
		}
	}
	if on != 1 {
		t.Fatalf("%d choice entries of mode are on, want 1", on)
	}
}

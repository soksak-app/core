package workbench

import "testing"

// Each segment of a Segmented is one choice entry of the status, with its label, its on state and the command of its setting, and
// it lists no options (docs/spec/settings.md#controls). The setting mode declares the three values of the design: dark, light and system.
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
	want := []string{"어두움", "밝음", "시스템 따름"}
	if len(entries) != len(want) {
		t.Fatalf("the status lists %d choice entries of mode, want %d, one per segment", len(entries), len(want))
	}
	on := 0
	for index, entry := range entries {
		if entry.Label != want[index] {
			t.Fatalf("choice entry %d of mode has label %q, want %q", index, entry.Label, want[index])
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

package workbench

import "testing"

// The box of a Segmented is a control of the status: its element is core.settings-tab.segmented with the key of its setting, and
// the page lists it as the web page does (docs/spec/settings.md#controls). Its label is the labels of the two declared segments of focusInd.
func TestTheSegmentedBoxIsListedAsAControlOfItsSetting(t *testing.T) {
	store, err := NewSettingsStore(nil, nil)
	if err != nil {
		t.Fatalf("the settings store is refused: %v", err)
	}
	s := &Shell{settings: store, settingsState: newSettingsTab()}
	b := &settingsBuilder{model: &settingsModel{labels: map[string]string{}}, counts: map[string]int{}, descriptions: map[string]string{}}
	if err := s.buildLook(b); err != nil {
		t.Fatalf("the look page is refused: %v", err)
	}
	var boxes []*SettingsControl
	for _, control := range b.model.controls {
		if control.Name == "core.settings-tab.segmented" && control.Key != nil && *control.Key == "focusInd" {
			boxes = append(boxes, control)
		}
	}
	if len(boxes) != 1 {
		t.Fatalf("the status lists %d boxes of focusInd, want 1", len(boxes))
	}
	if want := "bordercorner"; boxes[0].Label != want {
		t.Fatalf("the box of focusInd has label %q, want %q", boxes[0].Label, want)
	}
}

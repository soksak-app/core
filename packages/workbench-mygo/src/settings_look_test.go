package workbench

import "testing"

// lookModel builds the look page of the settings tab on a shell of the declared catalog and returns its groups.
func lookModel(t *testing.T) []settingsGroup {
	t.Helper()
	store, err := NewSettingsStore(nil, nil)
	if err != nil {
		t.Fatalf("the settings store is refused: %v", err)
	}
	s := &Shell{settings: store, settingsState: newSettingsTab()}
	b := &settingsBuilder{model: &settingsModel{labels: map[string]string{}}, counts: map[string]int{}, descriptions: map[string]string{}}
	if err := s.buildLook(b); err != nil {
		t.Fatalf("the look page is refused: %v", err)
	}
	return b.model.groups
}

// lookControl returns the control of the key on the look page, or nil when no row of the page holds it.
func lookControl(groups []settingsGroup, key string) (*SettingsControl, string) {
	for _, group := range groups {
		for _, row := range group.rows {
			for _, control := range row.controls {
				if control.Key != nil && *control.Key == key {
					return control, row.name
				}
			}
		}
	}
	return nil, ""
}

// The choices of focusInd and fullRule are shown by their values, because the page declares no label for them (docs/spec/settings.md#pages).
func TestTheFocusAndRuleChoicesAreShownByTheirValues(t *testing.T) {
	groups := lookModel(t)
	for _, key := range []string{"focusInd", "fullRule"} {
		control, _ := lookControl(groups, key)
		if control == nil {
			t.Fatalf("the look page has no control for %s", key)
		}
		for _, value := range control.Options {
			if got := control.labels[value]; got != value {
				t.Fatalf("the label of %s choice %s is %q; the spec shows the value", key, value, got)
			}
		}
	}
}

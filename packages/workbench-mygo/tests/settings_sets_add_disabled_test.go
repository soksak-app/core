package workbench_test

import "testing"

// TestTheAddSectionSelectIsDisabledWhenTheSetHoldsEverySection checks that the select labelled Add section… of an edited set takes no press
// once the set contains every registered section (docs/spec/settings.md).
func TestTheAddSectionSelectIsDisabledWhenTheSetHoldsEverySection(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "sets"})
	f.click("core.settings-tab.create", "")
	for {
		status := f.modal()
		var options []string
		for _, control := range status.Controls {
			if control.Name == "core.settings-tab.add" && control.Key != nil && *control.Key == "add:set-2" {
				options = control.Options
			}
		}
		// The first option is the prompt to add a section with the empty value, and the registered sections follow (docs/spec/settings.md#status).
		if len(options) == 0 || options[0] != "" {
			t.Fatalf("the options of 섹션 추가… are %q, want the empty prompt first", options)
		}
		if len(options) == 1 {
			break
		}
		f.run("core.settings.sets.row", map[string]any{"id": "set-2", "action": "add", "section": options[1]})
	}
	for _, control := range f.modal().Controls {
		if control.Name == "core.settings-tab.add" && control.Key != nil && *control.Key == "add:set-2" {
			if !control.Disabled {
				t.Fatal("the select 섹션 추가… takes a press although the set holds every section")
			}
			return
		}
	}
	t.Fatal("the select 섹션 추가… of the edited set is not drawn")
}

// TestTheAddSectionSelectIsNamedAddSectionAndShowsItsPrompt checks that the select of an edited set has the accessible name of the add-section label and
// shows the add-section prompt (the label of the empty value) while nothing is chosen (docs/spec/settings.md).
func TestTheAddSectionSelectIsNamedAddSectionAndShowsItsPrompt(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "sets"})
	f.click("core.settings-tab.create", "")
	for _, control := range f.modal().Controls {
		if control.Name == "core.settings-tab.add" && control.Key != nil && *control.Key == "add:set-2" {
			if control.Label != "섹션 추가" {
				t.Errorf("the select of the sections is named %q, want 섹션 추가", control.Label)
			}
			node, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.select-value", "add:set-2")
			if !ok || node.Text != "섹션 추가…" {
				t.Errorf("the select of the sections shows %q (drawn %v), want the prompt 섹션 추가…", node.Text, ok)
			}
			return
		}
	}
	t.Fatal("the select 섹션 추가… of the edited set is not drawn")
}

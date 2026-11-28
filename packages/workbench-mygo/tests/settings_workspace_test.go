package workbench_test

import "testing"

// openWorkspace opens the page workspace of the settings tab in the scope.
func openWorkspace(t *testing.T, scope string) *shellFixture {
	t.Helper()
	f := openedShell(t)
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.scope", map[string]any{"scope": scope})
	f.run("core.settings-tab.nav", map[string]any{"page": "workspace"})
	f.settle()
	return f
}

// The row projectOpening is a Select of its three declared values (docs/spec/settings.md#workspace, docs/spec/settings.md#controls).
func TestTheOpeningRowOffersTheThreeSpecifiedValues(t *testing.T) {
	f := openWorkspace(t, "common")
	for _, control := range f.modal().Controls {
		if control.Name == "core.settings-tab.choice" && control.Key != nil && *control.Key == "projectOpening" {
			if len(control.Options) != 3 {
				t.Fatalf("the row 열기 방식 offers %d values, want the three declared values: %q", len(control.Options), control.Options)
			}
			return
		}
	}
	t.Fatal("the row 열기 방식 has no choice control")
}

// The row projectOpening is global: in project scope it stays drawn and takes no press (docs/spec/settings.md#workspace).
func TestTheOpeningRowIsDisabledInProjectScope(t *testing.T) {
	f := openWorkspace(t, "project")
	var found bool
	for _, control := range f.modal().Controls {
		if control.Name == "core.settings-tab.choice" && control.Key != nil && *control.Key == "projectOpening" {
			found = true
			if !control.Disabled {
				t.Fatal("the row 열기 방식 takes a press in project scope")
			}
		}
	}
	if !found {
		t.Fatal("the row 열기 방식 is not drawn in project scope")
	}
}

// The section project-folder draws its description and its row in both scopes; its row is global (docs/spec/settings.md#workspace).
func TestTheProjectFolderGroupIsDrawnInBothScopes(t *testing.T) {
	for _, scope := range []string{"common", "project"} {
		f := openWorkspace(t, scope)
		if !hasText(f, "프로젝트 폴더") || !hasText(f, "새 프로젝트와 Git 저장소 가져오기가 시작하는 폴더. 모든 프로젝트에 적용된다.") {
			t.Fatalf("scope %s: the group 프로젝트 폴더 is not drawn with its description", scope)
		}
	}
}

// The button core.settings-tab.choose-folder of the folder row is global: it takes a press in the common scope and none in the project scope.
func TestTheProjectFolderButtonIsGlobal(t *testing.T) {
	for scope, disabled := range map[string]bool{"common": false, "project": true} {
		f := openWorkspace(t, scope)
		var found bool
		for _, control := range f.modal().Controls {
			if control.Name == "core.settings-tab.choose-folder" && control.Key != nil && *control.Key == "projectsFolder" {
				found = true
				if control.Disabled != disabled {
					t.Fatalf("scope %s: the button 찾아보기 is disabled %v, want %v", scope, control.Disabled, disabled)
				}
			}
		}
		if !found {
			t.Fatalf("scope %s: the button 찾아보기 of the folder row is not drawn", scope)
		}
	}
}

// The three widths keep the scopes common and project, so their sliders take a press in project scope (docs/spec/settings.md#workspace).
func TestTheSidebarWidthsAreDisabledInProjectScope(t *testing.T) {
	f := openWorkspace(t, "project")
	for _, key := range []string{"sidebarMinWidth", "sidebarMaxWidth", "sidebarWidth"} {
		var found bool
		for _, control := range f.modal().Controls {
			if control.Name == "core.settings-tab.set" && control.Key != nil && *control.Key == key {
				found = true
				// The widths are common-only settings: the project scope disables them (docs/spec/settings.md#scope-of-a-control).
				if !control.Disabled {
					t.Fatalf("the width %s takes a press in project scope, want disabled", key)
				}
			}
		}
		if !found {
			t.Fatalf("the width %s is not drawn in project scope", key)
		}
	}
}

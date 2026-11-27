package workbench_test

import (
	"slices"
	"testing"
)

// workspaceTab opens the settings tab on the workspace page of a shell with one open project and no plugin installed, so the page shows
// only core rows and the project scope is available.
func workspaceTab(t *testing.T) *shellFixture {
	t.Helper()
	f := openedShell(t)
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.nav", map[string]any{"page": "workspace"})
	f.tester.SetSize(1200, 3200)
	f.settle()
	return f
}

// The window opening row is a common-only setting: in the project scope it stays on the page, disabled, with the badge 전역 전용
// (docs/spec/settings.md#scope-of-a-control, docs/spec/settings.md#pages).
func TestTheWindowOpeningRowIsDisabledInTheProjectScope(t *testing.T) {
	f := workspaceTab(t)
	f.run("core.settings-tab.scope", map[string]any{"scope": "project"})
	status := f.modal()
	index := -1
	for i, control := range status.Controls {
		if control.Name == "core.settings-tab.choice" && control.Key != nil && *control.Key == "projectOpening" {
			index = i
		}
	}
	if index < 0 {
		t.Fatal("the project scope shows no 열기 방식 control, want a disabled segment")
	}
	if !status.Controls[index].Disabled {
		t.Fatal("the 열기 방식 segment is enabled in the project scope, want disabled")
	}
	if !slices.Contains(status.labels("core.settings-tab.badge"), "전역 전용") {
		t.Fatal("the project scope shows no 전역 전용 badge on the workspace page")
	}
}

// The segment of 열기 방식 names its values with the labels of the declaration: tabs is 현재 창의 새 탭 (docs/spec/settings.md#pages).
func TestTheWindowOpeningSegmentUsesTheDeclaredLabels(t *testing.T) {
	f := workspaceTab(t)
	node, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.choice", "projectOpening:tabs")
	if !ok {
		t.Fatal("the 열기 방식 segment shows no button for tabs")
	}
	if node.Label != "현재 창의 새 탭" {
		t.Fatalf("the tabs button is labelled %q, want 현재 창의 새 탭", node.Label)
	}
}

// The folder row of 프로젝트 폴더 is common only: in the project scope its choose button is disabled and the row shows the badge
// 전역 전용 (docs/spec/settings.md#pages, docs/spec/settings.md#scope-of-a-control).
func TestTheProjectsFolderRowShowsTheCommonOnlyBadgeInTheProjectScope(t *testing.T) {
	f := workspaceTab(t)
	f.run("core.settings-tab.scope", map[string]any{"scope": "project"})
	status := f.modal()
	choose := -1
	for i, control := range status.Controls {
		if control.Name == "core.settings-tab.choose-folder" {
			choose = i
		}
	}
	if choose < 0 {
		t.Fatal("the project scope shows no 찾아보기 button of 프로젝트 폴더")
	}
	if !status.Controls[choose].Disabled {
		t.Fatal("the 찾아보기 button of 프로젝트 폴더 is enabled in the project scope, want disabled")
	}
	badges := 0
	for _, label := range status.labels("core.settings-tab.badge") {
		if label == "전역 전용" {
			badges++
		}
	}
	if badges < 2 {
		t.Fatalf("the project scope shows %d 전역 전용 badges, want one for 열기 방식 and one for 프로젝트 폴더", badges)
	}
}

// The three sidebar size rows are common only: in the project scope their controls are disabled and show the badge 전역 전용
// (docs/spec/settings.md#pages).
func TestTheSidebarSizeRowsAreCommonOnly(t *testing.T) {
	sizes := []string{"sidebarMinWidth", "sidebarMaxWidth", "sidebarWidth"}
	for _, scope := range []string{"common", "project"} {
		f := workspaceTab(t)
		f.run("core.settings-tab.scope", map[string]any{"scope": scope})
		status := f.modal()
		for _, key := range sizes {
			found := false
			for _, control := range status.Controls {
				if control.Name == "core.settings-tab.step" && control.Key != nil && *control.Key == key {
					found = true
					if want := scope == "project"; control.Disabled != want {
						t.Fatalf("%s: the size control %s disabled is %v, want %v", scope, key, control.Disabled, want)
					}
				}
			}
			if !found {
				t.Fatalf("%s: the size control %s is not on the workspace page", scope, key)
			}
		}
		if scope == "project" && !slices.Contains(status.labels("core.settings-tab.badge"), "전역 전용") {
			t.Fatal("the project scope shows no 전역 전용 badge on the sidebar size rows")
		}
	}
}

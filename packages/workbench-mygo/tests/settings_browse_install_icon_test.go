package workbench_test

import "testing"

// TestTheBrowseInstallButtonDrawsThePlusIcon checks that the button 설치 of a catalog row that is not installed draws the declared
// icon settings-plus before its label (docs/spec/settings.md#plugins).
func TestTheBrowseInstallButtonDrawsThePlusIcon(t *testing.T) {
	f := browseFixture(t, []string{"aaa"})
	for _, control := range f.modal().Controls {
		if control.Name == "core.settings-tab.plugins.action" && control.Key != nil && *control.Key == "aaa:install" {
			if control.Icon != "settings-plus" {
				t.Fatalf("the button 설치 of the catalog row draws icon %q, want settings-plus", control.Icon)
			}
			return
		}
	}
	t.Fatal("the button 설치 of the catalog row is not drawn on the page Browse")
}

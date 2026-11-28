package workbench

import (
	"encoding/json"
	"testing"
)

// The menu of the settings tab is the settingsMenu of the declaration: its groups in order with their labels, and in each group its pages
// with the label and the icon of their settingsPages entry (docs/spec/settings.md#menu). The fixture renames the plugin group and the page
// installed, and moves browse before installed, so a menu that keeps its own list shows the old names and order.
func TestTheSettingsMenuIsTheDeclaredMenu(t *testing.T) {
	store, err := NewSettingsStore(nil, nil)
	if err != nil {
		t.Fatalf("the settings store is refused: %v", err)
	}
	catalog := store.Catalog
	for i := range catalog.SettingsMenu {
		if catalog.SettingsMenu[i].ID == "plugins" {
			catalog.SettingsMenu[i].Label = "확장"
			catalog.SettingsMenu[i].Pages = []string{"browse", "installed"}
		}
	}
	for i, raw := range catalog.SettingsPages {
		var page map[string]any
		if err := json.Unmarshal(raw, &page); err != nil {
			t.Fatal(err)
		}
		if page["id"] != "installed" {
			continue
		}
		page["label"] = "설치한 플러그인"
		edited, err := json.Marshal(page)
		if err != nil {
			t.Fatal(err)
		}
		catalog.SettingsPages[i] = edited
	}
	groups, err := catalog.menu()
	if err != nil {
		t.Fatalf("the declared menu is refused: %v", err)
	}
	if len(groups) != 2 || groups[0].Label != "설정" || groups[1].Label != "확장" {
		t.Fatalf("the menu groups are %+v, want 설정 and 확장", groups)
	}
	plugins := groups[1].Pages
	if len(plugins) != 2 || plugins[0].ID != "browse" || plugins[1].ID != "installed" {
		t.Fatalf("the pages of the group 확장 are %+v, want browse then installed", plugins)
	}
	if plugins[1].Name != "설치한 플러그인" || plugins[1].Icon != "settings-installed" || plugins[0].Name != "찾아보기" || plugins[0].Icon != "search" {
		t.Fatalf("the pages of the group 확장 are %+v, want the declared labels and icons", plugins)
	}
	if first := groups[0].Pages[0]; first.ID != "look" || first.Name != "모양" || first.Icon != "settings-look" {
		t.Fatalf("the first page of the group 설정 is %+v, want look 모양 with settings-look", first)
	}
}

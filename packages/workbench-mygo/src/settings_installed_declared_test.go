package workbench

import (
	"encoding/json"
	"testing"
)

// installedModel builds the page Installed on a shell of the declared catalog whose installed page the change edits, and returns its
// groups.
func installedModel(t *testing.T, change func(page map[string]any)) []settingsGroup {
	t.Helper()
	store, err := NewSettingsStore(nil, nil)
	if err != nil {
		t.Fatalf("the settings store is refused: %v", err)
	}
	for i, raw := range store.Catalog.SettingsPages {
		var page map[string]any
		if err := json.Unmarshal(raw, &page); err != nil {
			t.Fatal(err)
		}
		if page["id"] != "installed" {
			continue
		}
		change(page)
		edited, err := json.Marshal(page)
		if err != nil {
			t.Fatal(err)
		}
		store.Catalog.SettingsPages[i] = edited
	}
	s := &Shell{settings: store, settingsState: newSettingsTab()}
	s.pluginOperations = NewPluginOperations(nil, nil, func() []LoadedPlugin { return nil }, func() map[string]bool { return nil },
		func() map[string]string { return nil }, func() {})
	s.appUpdates = NewAppUpdates(nil, nil, s.pluginOperations.State, func() {})
	b := &settingsBuilder{model: &settingsModel{labels: map[string]string{}}, counts: map[string]int{}, descriptions: map[string]string{}}
	if err := s.buildInstalled(b); err != nil {
		t.Fatalf("the page Installed is refused: %v", err)
	}
	return b.model.groups
}

// hasTool tells whether a group of the page holds the toolbar of the PluginHead.
func hasTool(groups []settingsGroup) bool {
	for _, group := range groups {
		for _, row := range group.rows {
			if row.tool {
				return true
			}
		}
	}
	return false
}

// The page Installed is drawn from its declaration in workbench.json: the label and the description of its section, the toolbar of its
// PluginHead item and the card of its InstalledList item (docs/spec/settings.md#special-components).
func TestThePageInstalledIsDrawnFromItsDeclaration(t *testing.T) {
	section := func(page map[string]any) map[string]any { return page["sections"].([]any)[0].(map[string]any) }
	groups := installedModel(t, func(page map[string]any) {
		section(page)["label"] = "선언된 묶음"
		section(page)["description"] = "선언된 설명."
	})
	if len(groups) != 1 || groups[0].name != "선언된 묶음" || groups[0].text != "선언된 설명." {
		t.Fatalf("the groups of Installed are %+v; want the declared section 선언된 묶음", groups)
	}
	if !hasTool(groups) {
		t.Fatal("the page Installed draws no toolbar for its PluginHead item")
	}
	groups = installedModel(t, func(page map[string]any) {
		items := section(page)["items"].([]any)
		section(page)["items"] = items[1:]
	})
	if hasTool(groups) {
		t.Fatal("the page Installed draws the toolbar without its PluginHead item")
	}
	groups = installedModel(t, func(map[string]any) {})
	want := "켜고 끄기, 업데이트, 문제 고치기. 하나를 누르면 그 플러그인의 정보와 설정이 한 페이지에 있다. 새로 찾는 일은 ‘찾아보기’ 화면에서 한다."
	if len(groups) != 1 || groups[0].name != "설치된 플러그인" || groups[0].text != want || !hasTool(groups) {
		t.Fatalf("the declared page Installed is %+v", groups)
	}
}

// The card below the rows of Installed is the browse card of the specification: titled with the browse label, with the text that names the
// catalog count, the plugins left to install, the filters and the check before an install, and the primary browse button with the
// search icon (docs/spec/settings.md#installed).
func TestTheBrowseCardOfInstalledIsTheSpecifiedCard(t *testing.T) {
	groups := installedModel(t, func(map[string]any) {})
	var card *settingsRow
	for _, group := range groups {
		for i := range group.rows {
			if group.rows[i].browse {
				card = &group.rows[i]
			}
		}
	}
	if card == nil {
		t.Fatal("the page Installed draws no browse card")
	}
	if card.name != "플러그인 찾아보기" || card.description != "카탈로그 0개 중 0개를 더 설치할 수 있다. 분류·만든 이로 거르고, 설치 전에 필요한 것을 확인한다." {
		t.Fatalf("the browse card is titled %q and says %q", card.name, card.description)
	}
	if len(card.controls) != 1 || card.controls[0].Label != "찾아보기" || !card.controls[0].Primary || card.controls[0].Icon != "search" {
		t.Fatalf("the browse card has the controls %+v; want the primary button 찾아보기 with the search icon", card.controls)
	}
}

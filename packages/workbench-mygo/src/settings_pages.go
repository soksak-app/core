package workbench

import (
	"fmt"
	"strconv"
	"strings"
)

// The pages of the settings tab (docs/spec/settings.md#pages). Each builder adds the groups of one page in document order. A builder
// fails only when the stored choices or the catalog name no label.

// themeRow is the row of the Theme component: one swatch per theme of the catalog, whose press runs core.settings.theme with its name
// (docs/spec/settings.md#controls). The row is the key of the theme, so the search finds it on its page (docs/spec/settings.md#search).
func (s *Shell) themeRow(b *settingsBuilder) settingsRow {
	themeScope := s.controlScope("theme")
	theme := settingsRow{key: "theme", wide: true}
	for i := range s.settings.Catalog.Themes {
		item := &s.settings.Catalog.Themes[i]
		swatch := b.pressedButton("theme:"+item.Name, "core.settings-tab.theme", "", "core.settings.theme",
			map[string]any{"name": item.Name, "scope": themeScope}, item.Name == s.value("theme"))
		swatch.kind, swatch.theme, swatch.Label = controlSwatch, item, item.Name
		theme.controls = append(theme.controls, swatch)
	}
	theme.controls = append(theme.controls, s.overrideControls(b, "theme", "전역 테마 사용")...)
	return theme
}

// themeRow is the row of the Theme component: one swatch per theme of the catalog, whose press runs core.settings.theme with its name
// (docs/spec/settings.md#controls). The row is the key of the theme, so the search finds it on its page (docs/spec/settings.md#search).
func (s *Shell) themeRow(b *settingsBuilder) settingsRow {
	themeScope := s.controlScope("theme")
	theme := settingsRow{key: "theme"}
	for i := range s.settings.Catalog.Themes {
		item := &s.settings.Catalog.Themes[i]
		swatch := b.pressedButton("theme:"+item.Name, "core.settings-tab.theme", "", "core.settings.theme",
			map[string]any{"name": item.Name, "scope": themeScope}, item.Name == s.value("theme"))
		swatch.kind, swatch.theme, swatch.Label = controlSwatch, item, item.Name
		theme.controls = append(theme.controls, swatch)
	}
	theme.controls = append(theme.controls, s.overrideControls(b, "theme", "전역 테마 사용")...)
	return theme
}

// themeRow is the row of the Theme component: one swatch per theme of the catalog, whose press runs core.settings.theme with its name
// (docs/spec/settings.md#controls). The row is the key of the theme, so the search finds it on its page (docs/spec/settings.md#search).
func (s *Shell) themeRow(b *settingsBuilder) settingsRow {
	themeScope := s.controlScope("theme")
	theme := settingsRow{key: "theme"}
	for i := range s.settings.Catalog.Themes {
		item := &s.settings.Catalog.Themes[i]
		swatch := b.pressedButton("theme:"+item.Name, "core.settings-tab.theme", "", "core.settings.theme",
			map[string]any{"name": item.Name, "scope": themeScope}, item.Name == s.value("theme"))
		swatch.kind, swatch.theme, swatch.Label = controlSwatch, item, item.Name
		theme.controls = append(theme.controls, swatch)
	}
	theme.controls = append(theme.controls, s.overrideControls(b, "theme", "전역 테마 사용")...)
	return theme
}

// themeRow is the row of the Theme component: one swatch per theme of the catalog, whose press runs core.settings.theme with its name
// (docs/spec/settings.md#controls). The row is the key of the theme, so the search finds it on its page (docs/spec/settings.md#search).
func (s *Shell) themeRow(b *settingsBuilder) settingsRow {
	themeScope := s.controlScope("theme")
	theme := settingsRow{key: "theme"}
	for i := range s.settings.Catalog.Themes {
		item := &s.settings.Catalog.Themes[i]
		swatch := b.pressedButton("theme:"+item.Name, "core.settings-tab.theme", "", "core.settings.theme",
			map[string]any{"name": item.Name, "scope": themeScope}, item.Name == s.value("theme"))
		swatch.kind, swatch.theme, swatch.Label = controlSwatch, item, item.Name
		theme.controls = append(theme.controls, swatch)
	}
	theme.controls = append(theme.controls, s.overrideControls(b, "theme", "전역 테마 사용")...)
	return theme
}

// themeRow is the row of the Theme component: one swatch per theme of the catalog, whose press runs core.settings.theme with its name
// (docs/spec/settings.md#controls). The row is the key of the theme, so the search finds it on its page (docs/spec/settings.md#search).
func (s *Shell) themeRow(b *settingsBuilder) settingsRow {
	themeScope := s.controlScope("theme")
	theme := settingsRow{key: "theme"}
	for i := range s.settings.Catalog.Themes {
		item := &s.settings.Catalog.Themes[i]
		swatch := b.pressedButton("theme:"+item.Name, "core.settings-tab.theme", "", "core.settings.theme",
			map[string]any{"name": item.Name, "scope": themeScope}, item.Name == s.value("theme"))
		swatch.kind, swatch.theme, swatch.Label = controlSwatch, item, item.Name
		theme.controls = append(theme.controls, swatch)
	}
	theme.controls = append(theme.controls, s.overrideControls(b, "theme", "전역 테마 사용")...)
	return theme
}

// themeRow is the row of the Theme component: one swatch per theme of the catalog, whose press runs core.settings.theme with its name
// (docs/spec/settings.md#controls). The row is the key of the theme, so the search finds it on its page (docs/spec/settings.md#search).
func (s *Shell) themeRow(b *settingsBuilder) settingsRow {
	themeScope := s.controlScope("theme")
	theme := settingsRow{key: "theme"}
	for i := range s.settings.Catalog.Themes {
		item := &s.settings.Catalog.Themes[i]
		swatch := b.pressedButton("theme:"+item.Name, "core.settings-tab.theme", "", "core.settings.theme",
			map[string]any{"name": item.Name, "scope": themeScope}, item.Name == s.value("theme"))
		swatch.kind, swatch.theme, swatch.Label = controlSwatch, item, item.Name
		theme.controls = append(theme.controls, swatch)
	}
	theme.controls = append(theme.controls, s.overrideControls(b, "theme", "전역 테마 사용")...)
	return theme
}

// themeRow is the row of the Theme component: one swatch per theme of the catalog, whose press runs core.settings.theme with its name
// (docs/spec/settings.md#controls). The row is the key of the theme, so the search finds it on its page (docs/spec/settings.md#search).
func (s *Shell) themeRow(b *settingsBuilder) settingsRow {
	themeScope := s.controlScope("theme")
	theme := settingsRow{key: "theme"}
	for i := range s.settings.Catalog.Themes {
		item := &s.settings.Catalog.Themes[i]
		swatch := b.pressedButton("theme:"+item.Name, "core.settings-tab.theme", "", "core.settings.theme",
			map[string]any{"name": item.Name, "scope": themeScope}, item.Name == s.value("theme"))
		swatch.kind, swatch.theme, swatch.Label = controlSwatch, item, item.Name
		theme.controls = append(theme.controls, swatch)
	}
	theme.controls = append(theme.controls, s.overrideControls(b, "theme", "전역 테마 사용")...)
	return theme
}

// themeRow is the row of the Theme component: one swatch per theme of the catalog, whose press runs core.settings.theme with its name
// (docs/spec/settings.md#controls). The row is the key of the theme, so the search finds it on its page (docs/spec/settings.md#search).
func (s *Shell) themeRow(b *settingsBuilder) settingsRow {
	themeScope := s.controlScope("theme")
	theme := settingsRow{key: "theme"}
	for i := range s.settings.Catalog.Themes {
		item := &s.settings.Catalog.Themes[i]
		swatch := b.pressedButton("theme:"+item.Name, "core.settings-tab.theme", "", "core.settings.theme",
			map[string]any{"name": item.Name, "scope": themeScope}, item.Name == s.value("theme"))
		swatch.kind, swatch.theme, swatch.Label = controlSwatch, item, item.Name
		theme.controls = append(theme.controls, swatch)
	}
	theme.controls = append(theme.controls, s.overrideControls(b, "theme", "전역 테마 사용")...)
	return theme
}

// buildLook builds Look: the theme and its mode, the shape values and the display choices.
func (s *Shell) buildLook(b *settingsBuilder) error {
	page, ok, err := s.settings.Catalog.declaredPage("look")
	if err != nil {
		return err
	}
	if !ok {
		return fmt.Errorf("the workbench declaration has no settings page look")
	}
	return s.declaredPage(b, page, "")
}

// buildWorkspace builds Workspace: the sections of its declaration in settingsPages, the window sidebars and their sizes among them.
func (s *Shell) buildWorkspace(b *settingsBuilder) error {
	page, ok, err := s.settings.Catalog.declaredPage("workspace")
	if err != nil {
		return err
	}
	if !ok {
		return fmt.Errorf("the workbench declaration has no settings page workspace")
	}
	return s.declaredPage(b, page, "")
}

// folderControl is the Folder of key: the stored path, and the button Browse that runs command with the key and the scope, which stores the
// chosen folder under the key (docs/spec/settings.md#controls).
func (s *Shell) folderControl(b *settingsBuilder, key, command string, disabled bool) *SettingsControl {
	choose := b.add(SettingsControl{Name: "core.settings-tab.choose-folder", Key: text(key), Label: "찾아보기", kind: controlButton,
		Command: settingCommand(command, map[string]any{"key": key, "scope": s.controlScope(key)}), Disabled: disabled})
	return b.add(SettingsControl{Label: valueText(s.value(key)), kind: controlFolder, browse: choose})
}

// buildBehavior builds Behavior: the sections of its declaration in settingsPages, the language, the memory and the notifications
// (docs/spec/settings.md#behavior).
func (s *Shell) buildBehavior(b *settingsBuilder) error {
	page, ok, err := s.settings.Catalog.declaredPage("behavior")
	if err != nil {
		return err
	}
	if !ok {
		return fmt.Errorf("the workbench declaration has no settings page behavior")
	}
	return s.declaredPage(b, page, "")
}

// buildDiag builds Diagnostics: the debug switch, with the group and the label of the declaration (docs/spec/settings.md#pages).
func (s *Shell) buildDiag(b *settingsBuilder) error {
	page, ok, err := s.settings.Catalog.declaredPage("diag")
	if err != nil {
		return err
	}
	if !ok {
		return fmt.Errorf("the workbench declaration has no settings page diag")
	}
	return s.declaredPage(b, page, "")
}

// debugRow is the debug switch of a declared Toggle: on when the trace is on and every class of the policy is at trace, which the
// status core.diagnostics publishes too (docs/spec/settings.md#diagnostic-switch).
func (s *Shell) debugRow(b *settingsBuilder, item DeclaredItem) settingsRow {
	on := s.settings.DebugOn()
	debug := b.add(SettingsControl{Name: "core.settings-tab.debug", Label: item.Label, On: &on, Command: settingCommand("core.settings.debug", nil), kind: controlSwitch, param: "on"})
	return settingsRow{name: item.Label, key: item.Command, controls: []*SettingsControl{debug}}
}

// settingsPageTitle is the title of the page in front: the name of the plugin of a plugin page, or the declared title of a core page
// (docs/spec/settings.md#page-head).
func (s *Shell) settingsPageTitle() string {
	w := s.settingsTab
	if w.page == "plugin" {
		return w.chosen
	}
	// The head of a core page shows its declared title, which can differ from its menu name (docs/spec/settings.md#page-head).
	head, ok, err := s.settings.Catalog.pageHead(w.page)
	if err != nil {
		s.errors.Show("settings title", err.Error(), "")
		return ""
	}
	if ok && head.Title != "" {
		return head.Title
	}
	page, ok, err := s.settings.Catalog.declaredPage(w.page)
	if err != nil {
		s.errors.Show("settings title", err.Error(), "")
		return ""
	}
	if !ok {
		s.errors.Show("settings title", fmt.Sprintf("the workbench declaration has no settings page %s", w.page), "")
		return ""
	}
	return page.Title
}

// settingsPageDescription is the description of the page head: the declared description of a core page, in which the count placeholder
// <N> is replaced by the catalog count, or empty for a page that the declaration does not name (docs/spec/settings.md#page-head).
func (s *Shell) settingsPageDescription() string {
	head, ok, err := s.settings.Catalog.pageHead(s.settingsTab.page)
	if err != nil {
		s.errors.Show("settings description", err.Error(), "")
		return ""
	}
	if !ok {
		return ""
	}
	// <N> is the catalog count, which the declared description of Browse names (docs/spec/settings.md#page-head).
	// silent: the description needs only the catalog count; the matched and the shown rows are not part of the head.
	catalog, _, _ := s.browseMatches()
	return strings.ReplaceAll(head.Description, "<N>", strconv.Itoa(len(catalog)))
}

// buildInstalled builds Installed from its declaration: the PluginHead and InstalledList items of its section
// (docs/spec/settings.md#special-components).
func (s *Shell) buildInstalled(b *settingsBuilder) error {
	page, ok, err := s.settings.Catalog.declaredPage("installed")
	if err != nil {
		return err
	}
	if !ok {
		return fmt.Errorf("the workbench declaration has no settings page installed")
	}
	return s.declaredPage(b, page, "")
}

// buildAgents builds the agents page from its declaration: the SetupStatus and AccountList items of its sections
// (docs/spec/settings.md#agents).
func (s *Shell) buildAgents(b *settingsBuilder) error {
	page, ok, err := s.settings.Catalog.declaredPage("agents")
	if err != nil {
		return err
	}
	if !ok {
		return fmt.Errorf("the workbench declaration has no settings page agents")
	}
	return s.declaredPage(b, page, "")
}

// accountListRows returns the rows of the AccountList component of the agents page: for each loaded plugin that declares accounts, a row
// with its name and the account rows of the plugin (docs/spec/settings.md#agents).
func (s *Shell) accountListRows(b *settingsBuilder) []settingsRow {
	var rows []settingsRow
	for _, id := range s.declaringPlugins() {
		plugin := s.loadedPlugin(id)
		rows = append(rows, settingsRow{name: plugin.Name})
		rows = append(rows, s.accountRows(b, plugin, s.units[id].Accounts)...)
	}
	return rows
}

// buildAgentAccounts adds the group 계정 of the agent page: one account list for each loaded plugin that declares accounts, each headed
// by the plugin name (docs/spec/settings.md#plugin-page). The group is left out while no plugin declares accounts.
func (s *Shell) buildAgentAccounts(b *settingsBuilder) {
	var rows []settingsRow
	for _, id := range s.declaringPlugins() {
		plugin := s.loadedPlugin(id)
		rows = append(rows, settingsRow{name: plugin.Name})
		rows = append(rows, s.accountRows(b, plugin, s.units[id].Accounts)...)
	}
	if len(rows) > 0 {
		b.group("계정", s.settings.Catalog.Rows.Accounts.Description, rows...)
	}
}

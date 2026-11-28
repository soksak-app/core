package workbench

import (
	"fmt"
)

// The pages of the settings tab (docs/spec/settings.md#pages). Each builder adds the groups of one page in document order. A builder
// fails only when the stored choices or the catalog name no label.

// choiceRow is the row of a select control whose choices are the catalog choices of key, labelled by labels.
func (s *Shell) choiceRow(b *settingsBuilder, name, key string, labels map[string]string) (settingsRow, error) {
	options, err := labelled(s.settings.Catalog.choices(key), labels)
	if err != nil {
		return settingsRow{}, err
	}
	control, err := s.choose(b, key, options, valueText(s.value(key)), choiceKind(len(options)))
	if err != nil {
		return settingsRow{}, err
	}
	return s.row(b, name, control), nil
}

// dependentRow is the row of a setting that depends on the boolean parent setting: it is indented under the parent, and disabled
// while the parent is off (docs/spec/settings.md#dependency-and-validation-rules).
// globalOnly disables a row of a setting that only the global scope sets, in a project scope, as the web page does: the row stays drawn
// (docs/spec/settings.md#scope-of-a-control).
func (s *Shell) globalOnly(row settingsRow) settingsRow {
	if s.settingsTab.scope != "project" {
		return row
	}
	row.disabled = true
	for _, item := range row.controls {
		item.Disabled = true
	}
	return row
}

func (s *Shell) dependentRow(b *settingsBuilder, name string, control *SettingsControl, parent string) settingsRow {
	on, _ := s.value(parent).(bool) // silent: the settings store checks the type of the value.
	row := s.row(b, name, control)
	row.indent, row.disabled = true, !on
	for _, item := range row.controls {
		item.Disabled = !on
	}
	return row
}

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

// folderControl is the Folder of key: the stored path, and the button 찾아보기 that runs command with the key and the scope, which stores the
// chosen folder under the key (docs/spec/settings.md#controls).
func (s *Shell) folderControl(b *settingsBuilder, key, command string, disabled bool) *SettingsControl {
	choose := b.add(SettingsControl{Name: "core.settings-tab.choose-folder", Key: text(key), Label: "찾아보기", kind: controlButton,
		Command: settingCommand(command, map[string]any{"key": key, "scope": s.controlScope(key)}), Disabled: disabled})
	return b.add(SettingsControl{Label: valueText(s.value(key)), kind: controlFolder, browse: choose})
}

// buildBehavior builds Behavior: the language, the card arrangement, the memory saver and the error toasts.
func (s *Shell) buildBehavior(b *settingsBuilder) error {
	catalog := s.settings.Catalog
	languages := map[string]string{}
	for id, label := range catalog.Rows.Labels["language"] {
		languages[id] = label
	}
	for _, language := range catalog.MenuLanguages {
		languages[language.ID] = language.Label
	}
	language, err := s.choiceRow(b, "언어", "language", languages)
	if err != nil {
		return err
	}
	b.group("언어", "애플리케이션 메뉴의 언어. 자동은 시스템 언어를 따르고, 목록에 없으면 영어다.", s.globalOnly(language))
	process, err := s.choiceRow(b, "보기 프로세스", "viewProcess", map[string]string{"plugin": "플러그인마다 하나", "view": "카드마다 하나"})
	if err != nil {
		return err
	}
	b.group("메모리", "메모리 절약을 켜면 숨긴 지 정한 시간이 지난 탭을 내리고, 다시 보일 때 저장된 상태로 연다.",
		s.globalOnly(process),
		s.globalOnly(s.row(b, "메모리 절약", s.toggle(b, "memorySaver"))),
		s.globalOnly(s.dependentRow(b, "숨긴 뒤 내리기까지", s.slide(b, "memorySaverDelay", catalog.Settings.MemorySaverDelay, "분"), "memorySaver")))
	return s.buildNotices(b, catalog.Rows)
}

// buildNotices builds the group Notifications of the behavior page from the rows of the workbench declaration, with their labels, descriptions,
// units and dependencies, in the declared order (docs/spec/notifications.md#settings).
func (s *Shell) buildNotices(b *settingsBuilder, rows declaredRows) error {
	group, ok := rows.groupByID("behavior", "notices")
	if !ok {
		return fmt.Errorf("the workbench declaration has no group notices on the page behavior")
	}
	var built []settingsRow
	for _, def := range group.Rows {
		var row settingsRow
		var err error
		switch def.Form {
		case "choice":
			row, err = s.choiceRow(b, def.Label, def.Key, rows.Labels[def.Key])
		case "switch":
			row = s.row(b, def.Label, s.toggle(b, def.Key))
		case "stepper":
			step, err := def.stepValue()
			if err != nil {
				return err
			}
			row = s.dependentRow(b, def.Label, s.stepper(b, def.Key, s.settings.Catalog.Settings.ProblemToastDismissSeconds, def.Unit, step), def.Depends)
		default:
			return fmt.Errorf("the notification row %s has the form %q, which the group 알림 does not draw", def.Key, def.Form)
		}
		if err != nil {
			return err
		}
		row.description = def.Description
		built = append(built, s.globalOnly(row))
	}
	b.group(group.Name, group.Description, built...)
	return nil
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

// settingsPageTitle is the title of the page in front: the title of a plugin list page, its label in the declared menu, or the name of
// the plugin of a plugin page.
func (s *Shell) settingsPageTitle() string {
	w := s.settingsTab
	switch w.page {
	case "plugin":
		return w.chosen
	case "installed":
		// The head titles of the plugin list pages are the titles of the design, which differ from their menu names (docs/spec/settings.md#installed).
		return "설치된 플러그인"
	case "browse":
		return "플러그인 찾아보기"
	}
	page, err := s.settings.Catalog.menuPageOf(w.page)
	if err != nil {
		s.errors.Show("settings title", err.Error(), "")
		return ""
	}
	return page.Name
}

// settingsPageDescription is the description of the page head: on Browse the description of the design with the catalog count, and on
// another page its declared description, or empty for a page that the declaration does not name (docs/spec/settings.md#page-head).
func (s *Shell) settingsPageDescription() string {
	if s.settingsTab.page == "browse" {
		catalog, _, _ := s.browseMatches()
		return fmt.Sprintf("카탈로그 %d개. 분류를 고르고, 하나를 누르면 설치 전에 자세히 본다.", len(catalog))
	}
	return s.settings.Catalog.Rows.pageDescription(s.settingsTab.page)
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

package workbench

import (
	"fmt"
	"strconv"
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
	catalog := s.settings.Catalog
	theme := s.themeRow(b)
	mode, err := s.choiceRow(b, "모드", "mode", map[string]string{"dark": "어두움", "light": "밝음"})
	if err != nil {
		return err
	}
	b.group("테마", "테마가 색과 형태의 기본값을 정하고, 모드는 그 테마의 밝은 쪽과 어두운 쪽을 고른다.", theme, mode)

	fonts := make(map[string]string, len(catalog.Fonts))
	for _, font := range catalog.Fonts {
		fonts[font.ID] = font.Name
	}
	shape := catalog.Settings.ShapeRanges
	font, err := s.choiceRow(b, "폰트", "font", fonts)
	if err != nil {
		return err
	}
	steps := map[string]string{}
	for _, step := range catalog.Settings.TextSteps {
		steps[strconv.FormatFloat(step, 'f', -1, 64)] = strconv.FormatFloat(step, 'f', -1, 64)
	}
	textSize, err := s.choiceRow(b, "글자 크기 단계", "textSize", steps)
	if err != nil {
		return err
	}
	b.group("형태", "테마가 준 값에서 시작한다.",
		s.row(b, "통로", s.slide(b, "gap", shape["gap"], "px")),
		s.row(b, "모서리", s.slide(b, "radius", shape["radius"], "px")),
		font,
		s.row(b, "글자 크기", s.stepper(b, "size", shape["size"], "px", 1)),
		textSize)

	focus, err := s.choiceRow(b, "포커스 표시", "focusInd", nil)
	if err != nil {
		return err
	}
	rule, err := s.choiceRow(b, "경계선", "fullRule", nil)
	if err != nil {
		return err
	}
	b.group("표시", "배치는 그대로 두고 보이는 모습만 바꾼다.", focus, rule, s.row(b, "포커스 밖 흐리게", s.toggle(b, "dim")))
	return nil
}

// buildWorkspace builds Workspace: the project opening, the project tab position, the window sidebars and their sizes.
func (s *Shell) buildWorkspace(b *settingsBuilder) error {
	// The row of projectOpening is global: it is drawn in the project scope too, disabled there (docs/spec/settings.md#workspace).
	opening, err := s.choiceRow(b, "열기 방식", "projectOpening", s.settings.Catalog.Rows.Labels["projectOpening"])
	if err != nil {
		return err
	}
	b.group("프로젝트", "프로젝트를 여는 방식. 모든 프로젝트에 적용되며, 이미 열린 창은 그대로 둔다.", opening)
	folder := s.folderRow(b)
	b.group("프로젝트 폴더", "새 프로젝트와 Git 저장소 가져오기가 시작하는 폴더. 모든 프로젝트에 적용된다.", folder)
	position, err := s.choiceRow(b, "프로젝트 탭 위치", "projectTabs", s.settings.Catalog.Rows.Labels["projectTabs"])
	if err != nil {
		return err
	}
	b.group("위치", "프로젝트 탭이 놓이는 위치. 바꾸면 카드 배치도 함께 바뀐다.", position)
	return s.buildSidebarRows(b)
}

// folderRow is the row of projectsFolder: the path, and the browse button that runs core.settings.choose-folder (docs/spec/settings.md#controls).
func (s *Shell) folderRow(b *settingsBuilder) settingsRow {
	const key = "projectsFolder"
	choose := b.add(SettingsControl{Name: "core.settings-tab.choose-folder", Key: text(key), Label: "찾아보기", kind: controlButton,
		Command: settingCommand("core.settings.choose-folder", map[string]any{"key": key, "scope": s.controlScope(key)}), Disabled: s.controlScope(key) != "common"})
	path := b.add(SettingsControl{Label: valueText(s.value(key)), kind: controlFolder, browse: choose})
	return settingsRow{name: "프로젝트 폴더", controls: []*SettingsControl{path}}
}

// buildSidebarRows builds the group Sidebar and the group Sidebar size of the window sidebars.
func (s *Shell) buildSidebarRows(b *settingsBuilder) error {
	// A link control takes the sets of the scope of the links as its options.
	sets, err := s.settings.Sets(s.controlScope("links"))
	if err != nil {
		return err
	}
	links, err := s.settings.Links(s.controlScope("links"))
	if err != nil {
		return err
	}
	// The order sets which sidebar takes the room of the plane first, so the list shows the sides in the order of sidebarOrder
	// (docs/spec/external-sidebars.md).
	rows, caption, err := s.sideRows(b, sideList{order: "sidebarOrder", switches: true}, sets, links)
	if err != nil {
		return err
	}
	b.sideGroup("사이드바", "위에 있는 줄부터 자리를 잡는다. 먼저 놓인 변이 그 변의 전체 길이를 쓰고, 다음 변은 그만큼 빠진다. 끈 변도 자기 순서를 지킨다.", sideShortcuts, rows...)
	b.model.groups[len(b.model.groups)-1].caption = caption

	widths := s.settings.Catalog.Settings.LayoutRanges
	sizeRows := []settingsRow{
		s.row(b, "최소 폭", s.slide(b, "sidebarMinWidth", widths["sidebarMinWidth"], "pt")),
		s.row(b, "최대 폭", s.slide(b, "sidebarMaxWidth", widths["sidebarMaxWidth"], "pt")),
		s.row(b, "처음 폭", s.slide(b, "sidebarWidth", widths["sidebarWidth"], "pt")),
	}
	sizeRows = append(sizeRows, s.sizeErrorRows(b)...)
	b.group("사이드바 크기", "사이드바의 폭(pt). 처음 폭은 카드 안 사이드바와 저장 크기가 없는 창 사이드바가 여는 크기(위·아래 사이드바는 높이)이며 최소 폭과 최대 폭 사이여야 한다.",
		sizeRows...)
	return nil
}

// sizeErrorWhere is the error place of the sidebar size group (docs/spec/settings.md#pages).
const sizeErrorWhere = "settings sidebar-size"

// sizeErrorRows shows the error of the sidebar size group: the minimum must be below the maximum, and the first width must lie between
// them. A first width outside the range shows its line and the Fit to range button, which runs core.settings.change with the width cut
// to the range (docs/spec/settings.md#pages). A valid group shows no error.
func (s *Shell) sizeErrorRows(b *settingsBuilder) []settingsRow {
	var sizes [3]float64
	for i, key := range []string{"sidebarMinWidth", "sidebarMaxWidth", "sidebarWidth"} {
		size, err := typedSetting[float64](key, s.value(key))
		if err != nil {
			s.errors.Show(sizeErrorWhere, err.Error(), "")
			return nil
		}
		sizes[i] = size
	}
	least, most, width := sizes[0], sizes[1], sizes[2]
	if least >= most {
		s.errors.Show(sizeErrorWhere, fmt.Sprintf("최소 폭(%spt)이 최대 폭(%spt)보다 작아야 한다.", valueText(least), valueText(most)), "")
		return nil
	}
	if width >= least && width <= most {
		s.errors.Hide(sizeErrorWhere)
		return nil
	}
	cut := width
	if cut < least {
		cut = least
	}
	if cut > most {
		cut = most
	}
	s.errors.Show(sizeErrorWhere, fmt.Sprintf("처음 폭 %spt가 범위 %s–%spt 밖이다.", valueText(width), valueText(least), valueText(most)), "")
	fix := b.small("fix", "core.settings-tab.fix", "범위 안으로 맞추기", "core.settings.change",
		map[string]any{"key": "sidebarWidth", "value": cut, "scope": inScope(s.settingsTab.scope)})
	return []settingsRow{{controls: []*SettingsControl{fix}, list: true}}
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
	arrange, err := s.choiceRow(b, "카드 자동 정렬", "cardArrange", map[string]string{"resize": "크기맞춤", "even": "균등"})
	if err != nil {
		return err
	}
	b.group("카드", "resize는 배치를 지키며 카드 크기를 고르게 나눈다. even은 카드를 같은 격자로 놓는다.", arrange)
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
	return settingsRow{name: item.Label, controls: []*SettingsControl{debug}}
}

// settingsPageTitle is the title of the page in front: the label of the menu, or the name of the plugin of a plugin page.
func settingsPageTitle(w *settingsTab) string {
	if w.page == "plugin" {
		return w.chosen
	}
	for _, item := range settingsPages {
		if item[0] == w.page {
			return item[1]
		}
	}
	return ""
}

// buildAgents builds Agent integration: the setup parts of the agent.
func (s *Shell) buildAgents(b *settingsBuilder) error {
	s.buildSetupStatus(b)
	s.buildAgentAccounts(b)
	return nil
}

// buildAgentAccounts adds the accounts group of the agent page: one account list for each loaded plugin that declares accounts, each headed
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

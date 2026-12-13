package workbench

import (
	"fmt"
	"slices"
	"sort"
	"strconv"
	"strings"
)

// The plugin pages of the settings tab: Installed, Browse and the page of one plugin (docs/spec/settings.md#plugins). Their rows come
// from the plugin state of the host (`core.plugins`), and every action runs a declared plugin command.

// pluginEntry is a row of Installed with the facts that its badges, its sort and its filter read.
type pluginEntry struct {
	row     PluginRow
	problem bool
	update  bool
	// development is true when the installed version is newer than the newest published version.
	development bool
	// missing lists the dependencies of the loaded plugin that no installed plugin provides, sorted by id.
	missing []string
}

// missingDependencies returns the dependencies that no installed plugin names, in id order: the Needs of the row, which the state
// publishes for the selected registry version, so an unloaded plugin names them too (docs/spec/settings.md#plugin-page).
func (s *Shell) missingDependencies(row PluginRow) []string {
	return row.Needs
}

// installedEntries returns the rows of Installed sorted as the page shows them: a problem first, then an update, then the rest, each group
// by name (docs/spec/settings.md#plugins).
func (s *Shell) installedEntries(rows []PluginRow) ([]pluginEntry, error) {
	var entries []pluginEntry
	for _, row := range rows {
		if row.State == "available" {
			continue
		}
		update, err := hasUpdate(row)
		if err != nil {
			return nil, err
		}
		development, err := developmentBuild(row)
		if err != nil {
			return nil, err
		}
		missing := s.missingDependencies(row)
		problem := row.State == "requires" || row.State == "refused" || len(missing) > 0
		entries = append(entries, pluginEntry{row: row, problem: problem, update: update, development: development, missing: missing})
	}
	rank := func(entry pluginEntry) int {
		switch {
		case entry.problem:
			return 0
		case entry.update:
			return 1
		}
		return 2
	}
	slices.SortStableFunc(entries, func(a, b pluginEntry) int {
		if d := rank(a) - rank(b); d != 0 {
			return d
		}
		return compareNames(a.row.Name, b.row.Name)
	})
	return entries, nil
}

// installedMatches reports whether a row passes the filter of Installed (docs/spec/settings.md#plugins).
func installedMatches(entry pluginEntry, filter string) bool {
	switch filter {
	case "active":
		return entry.row.State == "loaded"
	case "disabled":
		return entry.row.Installed != nil && !entry.row.Installed.Enabled
	case "updates":
		return entry.update
	case "problems":
		return entry.problem
	}
	return true
}

// installedQueryMatches reports whether a row matches the search text of Installed: its name, its id, its description or the name of one
// of its plugin categories (docs/spec/settings.md#plugins).
func installedQueryMatches(entry pluginEntry, categories []string, query string) bool {
	query = strings.ToLower(strings.TrimSpace(query))
	if query == "" {
		return true
	}
	for _, text := range append([]string{entry.row.Name, entry.row.ID, entry.row.Description}, categories...) {
		if strings.Contains(strings.ToLower(text), query) {
			return true
		}
	}
	return false
}

// pluginBadge is a badge of a row of Installed with its tone (docs/spec/settings.md#plugins).
func pluginBadge(b *settingsBuilder, label, tone string) *SettingsControl {
	return b.add(SettingsControl{Name: "core.settings-tab.badge", Key: text(label), Label: label, tone: tone, kind: controlBadge})
}

// pluginAction is an action button of a plugin row or page, which is disabled while an operation runs. Its key is the plugin and the
// action name, and the status lists it in actions (docs/spec/settings.md#status).
func (s *Shell) pluginAction(b *settingsBuilder, busy bool, plugin, action, label, command string, params map[string]any) *SettingsControl {
	control := b.small(plugin+":"+action, "core.settings-tab.plugins.action", label, command, params)
	control.Disabled = busy
	b.model.actions = append(b.model.actions, settingsActionStatus{Plugin: plugin, Action: action, Disabled: busy})
	return control
}

// pluginRowCommands are the commands of a plugin row by role, from the declared commands of InstalledList by position: 1 install,
// 2 update, 3 enable, 4 disable and 5 open (docs/spec/settings.md#special-components).
type pluginRowCommands struct{ install, update, enable, disable, open string }

// rowCommandsOf takes the row commands from the declared commands of an InstalledList item.
func rowCommandsOf(commands []string) pluginRowCommands {
	return pluginRowCommands{install: commands[0], update: commands[1], enable: commands[2], disable: commands[3], open: commands[4]}
}

// held is the command of the action of a held operation: the row command of the held action.
func (c pluginRowCommands) held(action string) (string, bool) {
	switch action {
	case "install":
		return c.install, true
	case "update":
		return c.update, true
	case "enable":
		return c.enable, true
	}
	return "", false
}

// installedRowCommands are the row commands of the declared InstalledList item of the page installed, which a plugin row outside the
// page runs as well.
func (s *Shell) installedRowCommands() (pluginRowCommands, error) {
	page, ok, err := s.settings.Catalog.declaredPage("installed")
	if err != nil {
		return pluginRowCommands{}, err
	}
	if ok {
		for _, section := range page.Sections {
			for _, item := range section.Items {
				if item.Component == "InstalledList" {
					return rowCommandsOf(item.Commands), nil
				}
			}
		}
	}
	return pluginRowCommands{}, fmt.Errorf("the workbench declaration has no InstalledList on the settings page installed")
}

// pluginSwitch is the switch core.settings-tab.plugins.switch of a plugin: on runs the disable command and off the enable command of
// the row.
func pluginSwitch(b *settingsBuilder, row PluginRow, busy bool, commands pluginRowCommands) *SettingsControl {
	on := row.Installed.Enabled
	command := commands.enable
	if on {
		command = commands.disable
	}
	return b.add(SettingsControl{Name: "core.settings-tab.plugins.switch", Key: text("plugin:" + row.ID), Label: row.Name + " 사용", On: &on,
		Command: settingCommand(command, map[string]any{"plugin": row.ID}), Disabled: busy, kind: controlSwitch, param: "on"})
}

// pluginMeta is the meta line of a row: the category of the plugin when it declares one, its package or its key, the installed version
// or the latest version of an uninstalled plugin, and the maker when it is not soksak, joined with ` · ` and with the parts that have no
// value left out (docs/spec/settings.md#plugins). The category comes from the loaded manifest, and an uninstalled plugin has none.
func pluginMeta(row PluginRow, category string) string {
	version := ""
	switch {
	case row.Installed != nil:
		version = row.Installed.Version
	case row.Latest != nil:
		version = *row.Latest
	}
	// A plugin that the registry does not list has no package, so its key is shown.
	id := row.ID
	if row.Package != nil {
		id = *row.Package
	}
	maker := ""
	if row.Maker != nil && *row.Maker != "soksak" {
		maker = *row.Maker
	}
	var parts []string
	for _, part := range []string{category, id} {
		if part != "" {
			parts = append(parts, part)
		}
	}
	if version != "" {
		parts = append(parts, "v"+version)
	}
	if maker != "" {
		parts = append(parts, maker)
	}
	return strings.Join(parts, " · ")
}

// developmentBuild reports whether the installed version is newer than the newest published version, which the development build badge shows
// (docs/spec/settings.md#plugins).
func developmentBuild(row PluginRow) (bool, error) {
	if row.Installed == nil || row.Latest == nil {
		return false, nil
	}
	order, err := CompareVersions(row.Installed.Version, *row.Latest)
	return order > 0, err
}

// installedRows builds the rows of one installed plugin in Installed and the line of its last operation, when it has one.
func (s *Shell) installedRows(b *settingsBuilder, entry pluginEntry, status PluginsStatus, busy bool, commands pluginRowCommands) []settingsRow {
	row := entry.row
	// The manifest of the loaded plugin names the category, and the registry entry the one of a plugin that the window did not load
	// (docs/spec/settings.md#installed).
	categories := row.Categories
	if loaded := s.loadedPlugin(row.ID); loaded != nil && len(loaded.Categories) > 0 {
		categories = loaded.Categories
	}
	var category string
	if len(categories) > 0 {
		category = s.settings.Catalog.CategoryLabel(categories[0])
	}
	content := settingsRow{name: row.Name, description: pluginMeta(row, category), plugin: row.ID}
	// The row is the element core.settings-tab.plugin-row of the plugin (docs/spec/settings.md#installed).
	b.element("core.settings-tab.plugin-row", "", row.Name)
	if row.Installed != nil && !row.Installed.Enabled {
		content.badges = append(content.badges, pluginBadge(b, "꺼짐", "neutral"))
	}
	if entry.update {
		content.badges = append(content.badges, pluginBadge(b, "업데이트 "+*row.Latest, "acc"))
	}
	if entry.development {
		content.badges = append(content.badges, pluginBadge(b, "개발 빌드", "warn"))
	}
	for _, dependency := range entry.missing {
		content.badges = append(content.badges, pluginBadge(b, dependency+" 필요", "warn"))
	}
	if row.State == "requires" {
		content.badges = append(content.badges, pluginBadge(b, "필요한 플러그인 없음", "warn"))
	}
	if row.State == "reload" {
		content.badges = append(content.badges, pluginBadge(b, "창을 다시 불러오면 적용", "warn"))
	}
	if row.State == "refused" {
		content.badges = append(content.badges, pluginBadge(b, "불러오지 못함", "warn"))
	}
	for _, dependency := range entry.missing {
		content.controls = append(content.controls, s.pluginAction(b, busy, row.ID, "install-dependency", dependency+" 설치", commands.install, map[string]any{"plugin": dependency}))
	}
	if entry.update {
		content.controls = append(content.controls, s.pluginAction(b, busy, row.ID, "update", "업데이트", commands.update, map[string]any{"plugin": row.ID}))
	}
	if row.Installed != nil {
		content.controls = append(content.controls, pluginSwitch(b, row, busy, commands))
	}
	content.controls = append(content.controls, iconControl(b.button("plugin:"+row.ID, "core.settings-tab.plugin", row.Name+" 정보와 설정",
		commands.open, map[string]any{"plugin": row.ID}), "settings-right"))
	content.operation = s.pluginOperationLine(row.ID, status.Operation)
	return []settingsRow{content}
}

// installedState is the state that the head and the list of Installed read: the operations of the plugins, whether one runs, and the
// installed entries in the order of the page.
func (s *Shell) installedState() (PluginsStatus, bool, []pluginEntry, error) {
	status := s.pluginOperations.Status()
	busy := status.Operation != nil && status.Operation.State == "running"
	entries, err := s.installedEntries(s.pluginRowsOf(status))
	return status, busy, entries, err
}

// pluginHeadRows are the rows of the PluginHead of Installed: the update lines of the core and of the outdated sidecars, and the toolbar
// with the search, the filter with its counts and the update of all. Its declared commands are, by position, 1 search, 2 filter,
// 3 update-all, 4 release, 5 app-update and 6 replace (docs/spec/settings.md#special-components).
func (s *Shell) pluginHeadRows(b *settingsBuilder, commands []string) ([]settingsRow, error) {
	searchCommand, filterCommand := commands[0], commands[1]
	w := &s.settingsState
	_, busy, entries, err := s.installedState()
	if err != nil {
		return nil, err
	}
	counts := map[string]int{}
	for _, entry := range entries {
		for _, name := range []string{"all", "active", "disabled", "updates", "problems"} {
			if installedMatches(entry, name) {
				counts[name]++
			}
		}
	}
	rows, all, err := s.installedTopRows(b, entries, busy, commands[2], commands[3], commands[4], commands[5])
	if err != nil {
		return nil, err
	}
	search := b.add(SettingsControl{Name: "core.settings-tab.search", Key: text("plugin-search"), Value: text(w.query), Command: settingCommand(searchCommand, nil),
		kind: controlText, param: "query", searchable: true, Label: "설치된 플러그인 찾기"})
	var chips []*SettingsControl
	// The filters are the segments of one Segmented of the toolbar (docs/spec/settings.md#installed).
	filters := b.element("core.settings-tab.segmented", "filter", "")
	for _, item := range [][2]string{{"all", "전체"}, {"active", "사용 중"}, {"disabled", "꺼짐"}, {"updates", "업데이트"}, {"problems", "문제"}} {
		chips = append(chips, b.pressedButton("filter:"+item[0], "core.settings-tab.filter", fmt.Sprintf("%s %d", item[1], counts[item[0]]),
			filterCommand, map[string]any{"filter": item[0]}, w.filter == item[0]))
	}
	for _, chip := range chips {
		filters.Label += chip.Label
	}
	// The toolbar holds the search, the filter and the button core.settings-tab.plugins.update-all that installedTopRows makes while an update exists.
	tool := settingsRow{name: "거르기", tool: true, controls: append([]*SettingsControl{search}, chips...)}
	if all != nil {
		tool.controls = append(tool.controls, all)
	}
	return append(rows, tool), nil
}

// installedListRows are the rows of the InstalledList of Installed: the rows that the filter and the search keep, and the card that opens
// Browse. Its declared commands are, by position, 1 install, 2 update, 3 enable, 4 disable, 5 open and 6 browse
// (docs/spec/settings.md#special-components).
func (s *Shell) installedListRows(b *settingsBuilder, commands []string) ([]settingsRow, error) {
	rowCommands := rowCommandsOf(commands)
	w := &s.settingsState
	status, busy, entries, err := s.installedState()
	if err != nil {
		return nil, err
	}
	var rows []settingsRow
	shown := 0
	for _, entry := range entries {
		// default: a row of a plugin that is not loaded has no categories.
		var categories []string
		if loaded := s.loadedPlugin(entry.row.ID); loaded != nil {
			categories = loaded.Categories
		}
		if !installedMatches(entry, w.filter) || !installedQueryMatches(entry, categories, w.query) {
			continue
		}
		shown++
		row := entry.row
		b.model.listed = append(b.model.listed, row.ID)
		rows = append(rows, s.installedRows(b, entry, status, busy, rowCommands)...)
	}
	if shown == 0 {
		rows = append(rows, settingsRow{description: "맞는 플러그인이 없다."})
	}
	catalogRows := s.pluginRowsOf(status)
	catalog := len(catalogRows)
	missing := 0
	for _, row := range catalogRows {
		if row.Installed == nil && row.State == "available" {
			missing++
		}
	}
	// The browse card below the rows: its title, its text and the primary browse button with the search icon (docs/spec/settings.md#installed).
	open := b.button("nav:browse", "core.settings-tab.nav", "찾아보기", commands[5], map[string]any{"page": "browse"})
	open.Primary, open.Icon = true, "search"
	browse := settingsRow{browse: true, name: "플러그인 찾아보기",
		description: fmt.Sprintf("카탈로그 %d개 중 %d개를 더 설치할 수 있다. 분류·만든 이로 거르고, 설치 전에 필요한 것을 확인한다.", catalog, missing),
		controls:    []*SettingsControl{open}}
	return append(rows, browse), nil
}

// pluginOperationLine is the line that the operation of a plugin shows under its row: its running action. A failed operation shows its
// error through the error display under the name plugin <id>, and the error leaves when the operation of the plugin ends without a
// failure (docs/spec/settings.md#plugins).
func (s *Shell) pluginOperationLine(id string, operation *PluginOperation) string {
	if operation == nil || operation.Plugin != id {
		return ""
	}
	switch operation.State {
	case "running":
		return id + " " + operation.Action + " 진행 중"
	case "failed":
		s.errors.Show("plugin "+id, operation.Error, "")
	default:
		s.errors.Hide("plugin " + id)
	}
	return ""
}

// installedTopRows builds the lines above the toolbar of Installed, in document order: the core update row with its notices and its
// operation, the outdated sidecars and the held operations, and it gives the button Update all of the toolbar while an update exists
// (docs/spec/settings.md#plugins).
func (s *Shell) installedTopRows(b *settingsBuilder, entries []pluginEntry, busy bool, updateAll, release, appUpdate, replace string) ([]settingsRow, *SettingsControl, error) {
	var rows []settingsRow
	app := s.appUpdates.Status()
	if app.Available != nil {
		// The core update is a plugin row: its name, its meta line and its badge (docs/spec/settings.md#installed).
		meta := "core · v" + app.Version
		row := settingsRow{name: "core", markID: "core", markName: "core", controls: []*SettingsControl{b.add(SettingsControl{Name: "core.settings-tab.plugins.app", Key: text("core"), Label: meta, kind: controlCaption}),
			pluginBadge(b, "업데이트 "+app.Available.Version, "acc")}}
		// Each installed plugin that the available release does not fit has its notice in the core row, before the buttons.
		for _, item := range app.Incompatible {
			version := "버전 없음"
			if item.Compatible != nil {
				version = "최신 버전 " + *item.Compatible
			}
			notice := fmt.Sprintf("%s %s (%s): %s에 맞는 %s", item.ID, item.Installed, item.Range, app.Available.Version, version)
			row.controls = append(row.controls, b.add(SettingsControl{Name: "core.settings-tab.plugins.incompatible", Key: text(item.ID), Label: notice, kind: controlCaption}))
		}
		if app.Available.Release != "" {
			row.controls = append(row.controls, b.button("core:release", "core.settings-tab.plugins.app-release", "릴리스 페이지", release, map[string]any{}))
		}
		row.controls = append(row.controls, b.button("core:update", "core.settings-tab.plugins.app-update", "업데이트", appUpdate, map[string]any{}))
		rows = append(rows, row)
	}
	if app.Operation != nil {
		if app.Operation.State == "failed" {
			s.errors.Show("settings core app", app.Operation.Version+" 업데이트하지 못했습니다: "+app.Operation.Error, "")
		} else {
			step := "적용하는 중"
			if app.Operation.State == "staging" {
				step = "받는 중"
			}
			rows = append(rows, settingsRow{controls: []*SettingsControl{b.add(SettingsControl{Name: "core.settings-tab.plugins.app", Key: text("core:operation"),
				Label: app.Operation.Version + " " + step, kind: controlCaption})}})
		}
	}
	// Update all counts and updates the plugin rows with an update; the core and sidecar rows are not counted (docs/spec/settings.md#installed).
	updates := 0
	for _, entry := range entries {
		if entry.update {
			updates++
		}
	}
	var all *SettingsControl
	if updates > 0 {
		all = b.small("update-all", "core.settings-tab.plugins.update-all", fmt.Sprintf("모두 업데이트 (%d)", updates), updateAll, map[string]any{})
		all.Disabled = busy
	}
	for _, item := range s.pluginOperations.Status().Outdated {
		running, declared, verb := "이전 버전", "선언 없음", "종료"
		if item.Running != nil {
			running = *item.Running
		}
		if item.Installed != nil {
			declared, verb = *item.Installed, "적용"
		}
		// An outdated sidecar is a plugin row: its name, its meta line with the running version, its badge and its button.
		meta := fmt.Sprintf("사이드카 · %s · v%s", item.Sidecar, running)
		if item.Running == nil {
			meta = fmt.Sprintf("사이드카 · %s · %s", item.Sidecar, running)
		}
		row := settingsRow{name: item.Sidecar, markID: item.Sidecar, markName: item.Sidecar, controls: []*SettingsControl{b.add(SettingsControl{Name: "core.settings-tab.plugins.outdated", Key: text(item.Sidecar), Label: meta, kind: controlCaption})}}
		if item.Installed != nil {
			row.controls = append(row.controls, pluginBadge(b, "업데이트 "+declared, "acc"))
		}
		replace := b.add(SettingsControl{Name: "core.settings-tab.plugins.replace", Key: text(item.Sidecar), Label: fmt.Sprintf("세션 %d개를 끝내고 %s", item.Sessions, verb),
			Command: settingCommand(replace, map[string]any{"sidecar": item.Sidecar}), Disabled: busy, kind: controlButton})
		row.controls = append(row.controls, replace)
		rows = append(rows, row)
	}
	held, err := s.heldRows(b, busy)
	if err != nil {
		return nil, nil, err
	}
	return append(rows, held...), all, nil
}

// heldVerbs are the label verbs of the action that ends the sessions of a held operation, by the held action.
var heldVerbs = map[string]string{"update": "업데이트", "install": "설치", "enable": "사용"}

// heldRows builds the error line and the action of each held operation: the error goes through the error display, and the action ends
// the sessions with end true. The action is absent while a sessions count is not known (docs/spec/settings.md#plugins).
func (s *Shell) heldRows(b *settingsBuilder, busy bool) ([]settingsRow, error) {
	var rows []settingsRow
	commands, err := s.installedRowCommands()
	if err != nil {
		return nil, err
	}
	for _, held := range s.pluginOperations.Status().Held {
		verb, ok := heldVerbs[held.Action]
		command, runs := commands.held(held.Action)
		if !ok || !runs {
			return nil, fmt.Errorf("held operation of %s has an unknown action %q", held.Plugin, held.Action)
		}
		s.errors.Show("settings plugin "+held.Plugin, held.Error, "")
		sessions, known := 0, true
		for _, service := range held.Sidecars {
			if service.Sessions == nil {
				known = false
				break
			}
			sessions += *service.Sessions
		}
		row := settingsRow{name: held.Plugin}
		if known {
			control := b.button(held.Plugin, "core.settings-tab.plugins.end", fmt.Sprintf("세션 %d개를 끝내고 %s", sessions, verb), command,
				map[string]any{"plugin": held.Plugin, "end": true})
			control.Disabled = busy
			b.model.actions = append(b.model.actions, settingsActionStatus{Plugin: held.Plugin, Action: "end", Disabled: busy})
			row.controls = []*SettingsControl{control}
		}
		rows = append(rows, row)
	}
	return rows, nil
}

// browseSize is the number of catalog rows that Browse shows at once (docs/spec/settings.md#plugins).
const browseSize = 30

// buildBrowse builds Browse from its declaration: the BrowseHead and BrowseRow items of its section (docs/spec/settings.md#special-components).
func (s *Shell) buildBrowse(b *settingsBuilder) error {
	page, ok, err := s.settings.Catalog.declaredPage("browse")
	if err != nil {
		return err
	}
	if !ok {
		return fmt.Errorf("the workbench declaration has no settings page browse")
	}
	return s.declaredPage(b, page, "")
}

// browseMatches returns the catalog rows of Browse in the chosen order, the rows that the query, the maker and the switch keep, and the
// rows that show (docs/spec/settings.md#browse).
// browseBase returns the catalog rows in the chosen order and the rows that the search, the maker and the switch keep. The chip counts
// read these rows, so a chosen category does not change them (docs/spec/settings.md#plugins).
func (s *Shell) browseBase() (catalog, base []PluginRow) {
	w := &s.settingsState
	query := strings.ToLower(strings.TrimSpace(w.browse.query))
	catalog = slices.Clone(s.pluginRowsOf(s.pluginOperations.Status()))
	sortBrowseCatalog(catalog, w.browse.sort)
	for _, row := range catalog {
		if w.browse.hideInstalled && row.Installed != nil {
			continue
		}
		if !browseMakerMatches(w.browse.maker, row) {
			continue
		}
		if query != "" && !catalogQueryMatches(row, query) {
			continue
		}
		base = append(base, row)
	}
	return catalog, base
}

// browseMatches returns the catalog rows of Browse in the chosen order, the rows that the search, the maker, the switch and the chip
// keep, and the rows that show (docs/spec/settings.md#browse).
func (s *Shell) browseMatches() (catalog, matched, shown []PluginRow) {
	w := &s.settingsState
	catalog, base := s.browseBase()
	for _, row := range base {
		if browseCategoryMatches(w.browse.category, row) {
			matched = append(matched, row)
		}
	}
	limit := w.browse.limit
	if limit < browseSize {
		limit = browseSize
	}
	shown = matched
	if len(shown) > limit {
		shown = shown[:limit]
	}
	return catalog, matched, shown
}

// browseCategoryMatches reports whether a catalog row is in the chosen chip of core.settings-tab.browse-category: all keeps every row, and
// another choice keeps the rows that have that category (docs/spec/settings.md#plugins).
func browseCategoryMatches(choice string, row PluginRow) bool {
	return choice == "all" || slices.Contains(row.Categories, choice)
}

// browseCategoryCounts returns the number of rows that each chip choice keeps, of rows that the search, the maker and the switch kept.
func browseCategoryCounts(rows []PluginRow, choices []string) map[string]int {
	counts := make(map[string]int, len(choices))
	for _, choice := range choices {
		for _, row := range rows {
			if browseCategoryMatches(choice, row) {
				counts[choice]++
			}
		}
	}
	return counts
}

// browseHeadRows are the rows of the BrowseHead item: the search, the segment of the maker, the sort, the switch and the count line. Its
// one declared command is the command of the head (docs/spec/settings.md#special-components).
func (s *Shell) browseHeadRows(b *settingsBuilder, commands []string) []settingsRow {
	w := &s.settingsState
	browse := commands[0]
	// silent: the count line counts the matched rows, so the rows of the first page that browseMatches also returns are not used here.
	catalog, matched, _ := s.browseMatches()
	search := b.add(SettingsControl{Name: "core.settings-tab.browse-search", Key: text("browse-query"), Value: text(w.browse.query),
		Command: settingCommand(browse, nil), kind: controlText, param: "query", searchable: true, Label: "이름, 기능, 만든 이로 찾기"})
	// The makers are the segments of one Segmented, whose box reads their texts (docs/spec/settings.md#browse).
	b.element("core.settings-tab.segmented", "browse-maker", "모두공식커뮤니티")
	makers := b.add(SettingsControl{Name: "core.settings-tab.browse-maker", Key: text("browse-maker"), Value: text(w.browse.maker), Options: settingsBrowseMakers,
		Command: settingCommand(browse, nil), kind: choiceKind(len(settingsBrowseMakers)), param: "maker",
		labels: map[string]string{"all": "모두", "official": "공식", "community": "커뮤니티"}})
	order := b.add(SettingsControl{Name: "core.settings-tab.browse-sort", Key: text("browse-sort"), Value: text(w.browse.sort), Options: settingsBrowseSorts,
		Label: "정렬", Command: settingCommand(browse, nil), kind: controlSelect, param: "sort", browseSort: true,
		labels: map[string]string{"installs": "설치 많은 순", "updated": "최근 업데이트 순", "name": "이름 순"}})
	hide := hideInstalledSwitch(b, w.browse.hideInstalled, browse)
	_, base := s.browseBase()
	choices := s.settings.Catalog.BrowseCategories()
	counts := browseCategoryCounts(base, choices)
	labels := make(map[string]string, len(choices))
	for _, choice := range choices {
		labels[choice] = "전체"
		if choice != "all" {
			labels[choice] = s.settings.Catalog.CategoryLabel(choice)
		}
	}
	category := b.add(SettingsControl{Name: "core.settings-tab.browse-category", Key: text("browse-category"), Value: text(w.browse.category), Options: choices,
		Command: settingCommand(browse, nil), kind: controlChips, param: "category", labels: labels, counts: counts})
	count := fmt.Sprintf("%d개", len(catalog))
	if strings.TrimSpace(w.browse.query) != "" || w.browse.hideInstalled || w.browse.maker != "all" || w.browse.category != "all" {
		// The count line of the design shows the rows that the filter keeps, not the rows of the first page (docs/spec/settings.md#browse).
		count = fmt.Sprintf("%d개 / %d", len(matched), len(catalog))
	}
	// The head is one row of the lines of settingsBrowseHead of the spec: its controls are the search, the sort, the chips, the maker, the
	// switch and the count line, in that order (docs/spec/settings.md#browse).
	caption := b.add(SettingsControl{Label: count, kind: controlCaption})
	return []settingsRow{{browseHead: true, controls: []*SettingsControl{search, order, category, makers, hide, caption}}}
}

// browseListRows are the rows of the BrowseRow item: the catalog rows that show, the line when no row matches, and the button of the next
// rows. Its declared commands are the install, the plugin page and the next rows, by position (docs/spec/settings.md#special-components).
func (s *Shell) browseListRows(b *settingsBuilder, commands []string) []settingsRow {
	install, open, more := commands[0], commands[1], commands[2]
	status := s.pluginOperations.Status()
	busy := status.Operation != nil && status.Operation.State == "running"
	_, matched, shown := s.browseMatches()
	b.model.shown = len(shown)
	rows := make([]settingsRow, 0, len(shown)+1)
	for _, row := range shown {
		b.model.listed = append(b.model.listed, row.ID)
		rows = append(rows, s.catalogRow(b, row, busy, install, open))
	}
	if len(shown) == 0 {
		rows = append(rows, settingsRow{description: "맞는 플러그인이 없다."})
	}
	if len(matched) > len(shown) {
		next := len(matched) - len(shown)
		if next > browseSize {
			next = browseSize
		}
		control := b.button("browse-more", "core.settings-tab.browse-more", fmt.Sprintf("%d개 더 보기", next), more, map[string]any{"more": true})
		rows = append(rows, settingsRow{controls: []*SettingsControl{control}})
	}
	return rows
}

// sortBrowseCatalog orders the catalog rows of Browse: updated puts the newest update date first, with a row without a date last, and
// name orders by name; a tie is ordered by name (docs/spec/settings.md#plugins).
func sortBrowseCatalog(catalog []PluginRow, choice string) {
	sort.SliceStable(catalog, func(i, j int) bool {
		if choice == "installs" && catalog[i].installs != catalog[j].installs {
			return catalog[i].installs > catalog[j].installs
		}
		if choice == "updated" {
			a, b := "", ""
			if catalog[i].Updated != nil {
				a = *catalog[i].Updated
			}
			if catalog[j].Updated != nil {
				b = *catalog[j].Updated
			}
			if a != b {
				return a > b
			}
		}
		return compareNames(catalog[i].Name, catalog[j].Name) < 0
	})
}

// browseMakerMatches reports whether a catalog row is in the chosen maker of the segment core.settings-tab.browse-maker: official is the maker soksak, community
// every other maker, and all every row (docs/spec/settings.md#plugins).
func browseMakerMatches(choice string, row PluginRow) bool {
	switch choice {
	case "official":
		return row.Maker != nil && *row.Maker == "soksak"
	case "community":
		return row.Maker != nil && *row.Maker != "soksak"
	default:
		return true
	}
}

// catalogQueryMatches reports whether a catalog row matches the lower-cased search text: its name, its id, its package, its description or its maker.
func catalogQueryMatches(row PluginRow, query string) bool {
	texts := []string{row.Name, row.ID, row.Description}
	if row.Package != nil {
		texts = append(texts, *row.Package)
	}
	if row.Maker != nil {
		texts = append(texts, *row.Maker)
	}
	for _, text := range texts {
		if strings.Contains(strings.ToLower(text), query) {
			return true
		}
	}
	return false
}

// hideInstalledSwitch is the switch core.settings-tab.browse-hide of Browse, which runs the command of the head.
func hideInstalledSwitch(b *settingsBuilder, on bool, command string) *SettingsControl {
	return b.add(SettingsControl{Name: "core.settings-tab.browse-hide", Key: text("hideInstalled"), Label: "설치한 것 숨기기", On: &on,
		Command: settingCommand(command, nil), kind: controlSwitch, param: "hideInstalled"})
}

// catalogRow is one row of Browse: the name that opens the plugin page, the missing dependencies, the description, the meta line and
// the install action or the state of the installed plugin (docs/spec/settings.md#plugins).
func (s *Shell) catalogRow(b *settingsBuilder, row PluginRow, busy bool, install, open string) settingsRow {
	name := b.button(row.ID, "core.settings-tab.browse-row", row.Name, open, map[string]any{"plugin": row.ID})
	var badges []*SettingsControl
	if row.Maker != nil && *row.Maker == "soksak" {
		badges = append(badges, pluginBadge(b, "공식", "neutral"))
	}
	for _, dependency := range s.missingDependencies(row) {
		badges = append(badges, pluginBadge(b, dependency+" 필요", "warn"))
	}
	var actions []*SettingsControl
	switch {
	case row.Installed == nil:
		// The button Install draws the plus icon, as the web row and the design's install button do (docs/spec/settings.md#browse).
		action := s.pluginAction(b, busy, row.ID, "install", "설치", install, map[string]any{"plugin": row.ID})
		action.Icon = "settings-plus"
		actions = append(actions, action)
	case row.Installed.Enabled:
		actions = append(actions, pluginBadge(b, "설치됨", "ok"))
	default:
		actions = append(actions, pluginBadge(b, "설치됨 · 꺼짐", "neutral"))
	}
	// The head holds the description, core.settings-tab.plugins.about, and the meta line as captions, as the page draws them.
	var lines []*SettingsControl
	if description := strings.TrimSpace(row.Description); description != "" {
		lines = append(lines, b.add(SettingsControl{Name: "core.settings-tab.plugins.about", Key: text(row.ID), Label: description, kind: controlCaption}))
	}
	lines = append(lines, b.add(SettingsControl{Label: s.browseMeta(row), kind: controlCaption}))
	return settingsRow{catalog: true, catalogName: name, catalogLines: lines, markID: row.ID, markName: row.Name, badges: badges, controls: actions}
}

// browseMeta is the meta line of a row of Browse: the category labels of the registry entry, its maker, its installs and its update date;
// a part without a value is left out (docs/spec/settings.md#browse). A row of Browse is a registry entry, which always has its installs.
func (s *Shell) browseMeta(row PluginRow) string {
	var parts []string
	for _, category := range row.Categories {
		parts = append(parts, s.settings.Catalog.CategoryLabel(category))
	}
	if row.Maker != nil && *row.Maker != "" {
		parts = append(parts, *row.Maker)
	}
	parts = append(parts, "설치 "+installsLabel(row.installs))
	if row.updatedDay != nil {
		parts = append(parts, "업데이트 "+s.homeDay(*row.updatedDay))
	}
	if row.Incompatible && row.Latest == nil {
		running := ""
		if core := s.pluginOperations.Status().Core; core != nil {
			running = *core
		}
		parts = append(parts, "core "+running+"에 맞는 버전 없음")
	}
	return strings.Join(parts, " · ")
}

// registryCategories is the category labels of the registry entry of a plugin, or a dash when the index lists none (docs/spec/settings.md#plugin-page).
func (s *Shell) registryCategories(row PluginRow) string {
	var labels []string
	for _, category := range row.Categories {
		labels = append(labels, s.settings.Catalog.CategoryLabel(category))
	}
	if len(labels) == 0 {
		return "—"
	}
	return strings.Join(labels, ", ")
}

// registryMaker is the maker of the registry entry with the official mark after soksak, or a dash when the index lists none.
func registryMaker(row PluginRow) string {
	if row.Maker == nil || *row.Maker == "" {
		return "—"
	}
	if *row.Maker == "soksak" {
		return "soksak (공식)"
	}
	return *row.Maker
}

// requiredRow is the row Needs of a plugin before installation: each dependency of the selected version with its name and its badge
// Present when installed or Installed together when it installs with the plugin, and None when it has none (docs/spec/settings.md#plugin-page).
func (s *Shell) requiredRow(b *settingsBuilder, item PluginRow, rows []PluginRow) settingsRow {
	if len(item.Dependencies) == 0 {
		return settingsRow{name: "필요", description: "없음", needs: true}
	}
	missing := make(map[string]bool, len(item.Needs))
	for _, id := range item.Needs {
		missing[id] = true
	}
	var controls []*SettingsControl
	for _, id := range item.Dependencies {
		controls = append(controls, b.add(SettingsControl{Label: nameOfRow(rows, id), kind: controlCaption}))
		if missing[id] {
			controls = append(controls, pluginBadge(b, "함께 설치됨", "warn"))
		} else {
			controls = append(controls, pluginBadge(b, "있음", "ok"))
		}
	}
	return settingsRow{name: "필요", controls: controls, needs: true}
}

// registryUpdated is the relative day of the update date of the registry entry, or a dash when the index lists none
// (docs/spec/settings.md#plugin-page).
func (s *Shell) registryUpdated(row PluginRow) string {
	if row.updatedDay == nil {
		return "—"
	}
	return s.homeDay(*row.updatedDay)
}

// registryInfo are the rows Category, Author, Installs and Update of an uninstalled plugin, in the order of the design (docs/design/settings-projects-plugins.html, pluginPreviewC).
func (s *Shell) registryInfo(item PluginRow) []settingsRow {
	return []settingsRow{
		{name: "분류", description: s.registryCategories(item)},
		{name: "만든 이", description: registryMaker(item)},
		{name: "설치 수", description: installsLabel(item.installs)},
		{name: "업데이트", description: s.registryUpdated(item)},
	}
}

// installsLabel formats an install count as web's installsLabel does: the plain count below 1000, else thousands with one decimal below
// 10000 and none from 10000 on (docs/spec/settings.md#browse).
func installsLabel(count int64) string {
	if count < 1000 {
		return strconv.FormatInt(count, 10)
	}
	digits := 1
	if count >= 10000 {
		digits = 0
	}
	return strconv.FormatFloat(float64(count)/1000, 'f', digits, 64) + "k"
}

// previewAfter is the line under the box of the page of an uninstalled plugin (docs/spec/settings.md#plugin-page).
const previewAfter = "설치하면 왼쪽 ‘설정이 있는 플러그인’에 들어오고, 이 페이지에 그 설정이 나타난다."

// previewMeta is the meta line of the card of an uninstalled plugin: its package, or its id, and the selected version when the registry
// lists one, joined with ` · ` (docs/spec/settings.md#plugin-page).
func previewMeta(row PluginRow) string {
	parts := []string{row.ID}
	if row.Package != nil && *row.Package != "" {
		parts[0] = *row.Package
	}
	if row.Latest != nil {
		parts = append(parts, "v"+*row.Latest)
	}
	return strings.Join(parts, " · ")
}

// buildPluginTab builds the page of one plugin: the back link, the info card, then the groups Accounts, Settings, Sections, Window sidebars and
// Card sidebar (docs/spec/settings.md#plugin-page). The info card follows the state of the plugin: an uninstalled plugin offers its
// installation, and an installed plugin its switch, its update, its missing dependencies and its removal.
func (s *Shell) buildPluginTab(b *settingsBuilder) error {
	w := &s.settingsState
	status := s.pluginOperations.Status()
	var item *PluginRow
	rows := s.pluginRowsOf(status)
	for i := range rows {
		if rows[i].ID == w.chosen {
			item = &rows[i]
		}
	}
	if item == nil {
		return fmt.Errorf("plugin %s is not in the plugin state", w.chosen)
	}
	busy := status.Operation != nil && status.Operation.State == "running"
	unit := s.loadedPlugin(item.ID)
	backName := "설치된 플러그인"
	if w.back == "browse" {
		backName = "찾아보기"
	}
	back := b.button("plugin-back", "core.settings-tab.back", backName, "core.settings-tab.back", map[string]any{})
	head := &pluginHead{back: back, name: item.Name}
	// The description of the manifest, one paragraph whose line breaks stay inside it, in the head (docs/spec/settings.md#plugin-page).
	if unit != nil {
		head.about = strings.TrimSpace(unit.Description)
	}
	b.model.pluginHead = head
	var info []settingsRow
	preview := false
	if item.Installed == nil {
		// The card row of the design (pluginPreviewC): the name with the badge Official for the soksak maker, the meta line of the package and
		// the selected version, and the install button, which names the dependencies that install with it.
		label := "설치"
		if len(item.Needs) > 0 {
			names := make([]string, 0, len(item.Needs))
			for _, id := range item.Needs {
				names = append(names, nameOfRow(rows, id))
			}
			label = strings.Join(names, ", ") + "와 함께 설치"
		}
		var badges []*SettingsControl
		if item.Maker != nil && *item.Maker == "soksak" {
			badges = append(badges, pluginBadge(b, "공식", "neutral"))
		}
		install := s.pluginAction(b, busy, item.ID, "install", label, "core.plugins.install", map[string]any{"plugin": item.ID})
		// The first row is settingsPluginPreviewRow: the Mark, the name with its badges and the meta line, and the install button.
		info = append(info, settingsRow{preview: true, name: item.Name, markID: item.ID, markName: item.Name, description: previewMeta(*item), badges: badges,
			controls: []*SettingsControl{install}})
		preview = true
		// An uninstalled plugin has no loaded manifest, so it adds no sections, settings or sidecar choices of its own: the add column shows a dash.
		info = append(info, s.registryInfo(*item)...)
		info = append(info, s.requiredRow(b, *item, rows), settingsRow{name: "사이드카", description: sidecarText(item.Sidecars)}, settingsRow{name: "더하는 것", description: "—"})
	} else {
		meta, err := useMeta(s, *item)
		if err != nil {
			return err
		}
		use := settingsRow{name: "사용", description: meta}
		pluginUpdate, err := hasUpdate(*item)
		if err != nil {
			return err
		}
		developing, err := developmentBuild(*item)
		if err != nil {
			return err
		}
		use.controls = []*SettingsControl{}
		if developing {
			use.controls = append(use.controls, pluginBadge(b, "개발 빌드", "warn"))
		}
		// The page runs the row commands of the declared InstalledList, as its use row holds the actions of the plugin row.
		commands, err := s.installedRowCommands()
		if err != nil {
			return err
		}
		use.controls = append(use.controls, pluginSwitch(b, *item, busy, commands))
		if pluginUpdate {
			use.controls = append(use.controls, s.pluginAction(b, busy, item.ID, "update", *item.Latest+"로 업데이트", commands.update, map[string]any{"plugin": item.ID}))
		}
		info = append(info, use)
		for _, dependency := range s.missingDependencies(*item) {
			name := nameOfRow(rows, dependency)
			info = append(info, settingsRow{name: "필요", pluginWarn: true, description: fmt.Sprintf("필요한 %s(%s) 플러그인이 설치되어 있지 않다.", name, dependency),
				controls: []*SettingsControl{s.pluginAction(b, busy, item.ID, "install-dependency", name+" 설치", commands.install, map[string]any{"plugin": dependency})}})
		}
		info = append(info, s.removalRow(b, item.ID))
	}
	contributions, err := s.contributionRows(b, item.ID)
	if err != nil {
		return err
	}
	if len(contributions) > 0 {
		b.group("", "", contributions...)
	}
	// The rows enable, requires and remove of an installed plugin stand in the box of the design (docs/spec/settings.md#plugin-page).
	b.group("", "", info...)
	if preview {
		// The line under the box says what installation adds (docs/spec/settings.md#plugin-page).
		b.model.groups[len(b.model.groups)-1].note = previewAfter
	}
	if declared := s.units[item.ID]; unit != nil && declared != nil && declared.Accounts != nil {
		s.buildAccounts(b, unit, declared.Accounts)
	}
	if err := s.buildPluginSettings(b, item.ID); err != nil {
		return err
	}
	if unit != nil {
		ids := make([]string, len(unit.Sections))
		for i, section := range unit.Sections {
			ids[i] = section.ID
		}
		// Each section is a read-only chip with its name; a plugin without sections says so in a line.
		// The group of a plugin without sections is not drawn (docs/spec/settings.md#plugin-page).
		if len(ids) > 0 {
			names := s.sectionNames(ids)
			chips := make([]*SettingsControl, len(ids))
			for i, id := range ids {
				chips[i] = b.add(SettingsControl{Name: "core.settings-tab.value-chip", Key: text("section:" + id), Label: names[i], kind: controlChip})
			}
			b.group("섹션", "이 플러그인이 사이드바에 제공하는 섹션.", settingsRow{controls: chips, sections: true})
		}
	}
	// The sidebar choices come from the loaded manifest, so a plugin that is not loaded has no sidebar group.
	if unit == nil {
		return nil
	}
	return s.buildPluginSides(b, item.ID, unit.Surface)
}

// contributionStates are the labels of the states of a contribution (docs/spec/settings.md#plugin-page).
var contributionStates = map[string]string{"connected": "연결됨", "provider-missing": "제공자 없음", "version-mismatch": "version 불일치", "invalid": "오류"}

// contributionRows builds one line for each contribution of the plugin: its point, its entry number and its state. An invalid contribution
// shows its reason, which the error display shows under the name plugin <id> contribution <point> <n> (docs/spec/settings.md#plugin-page).
func (s *Shell) contributionRows(b *settingsBuilder, plugin string) ([]settingsRow, error) {
	var rows []settingsRow
	for _, entry := range s.contributions.Status() {
		if entry.Plugin != plugin {
			continue
		}
		number := entry.Index + 1
		where := fmt.Sprintf("plugin %s contribution %s %d", plugin, entry.Point, number)
		var label string
		switch {
		case entry.State == "invalid":
			reason := "invalid"
			if entry.Reason != nil {
				reason = *entry.Reason
			}
			label = fmt.Sprintf("%s 기여 %d: %s", entry.Point, number, reason)
			s.errors.Show(where, label, "")
		case contributionStates[entry.State] != "":
			label = fmt.Sprintf("%s 기여 %d: %s", entry.Point, number, contributionStates[entry.State])
			s.errors.Hide(where)
		default:
			return nil, fmt.Errorf("contribution %s of %s has an unknown state %q", where, plugin, entry.State)
		}
		caption := b.add(SettingsControl{Name: "core.settings-tab.plugins.contribution", Key: text(fmt.Sprintf("%s:%d", entry.Point, entry.Index)), Label: label, kind: controlCaption})
		rows = append(rows, settingsRow{controls: []*SettingsControl{caption}})
	}
	return rows, nil
}

// removalRow is the row Remove of the info card: its description, the button Remove… and, while the removal is asked, the buttons Cancel and Remove.
func (s *Shell) removalRow(b *settingsBuilder, plugin string) settingsRow {
	w := &s.settingsState
	row := settingsRow{name: "제거", description: "설정 값은 남겨 두고, 다시 설치하면 이어서 쓴다.", removal: true}
	// The removal buttons are small buttons of the design: the remove button and its confirmation are danger buttons, and the cancel button is a ghost button.
	if w.confirm.kind == "plugin" && w.confirm.id == plugin {
		no := b.small("plugin-no", "core.settings-tab.confirm-no", "취소", "core.settings-tab.confirm", map[string]any{"kind": "plugin", "id": plugin, "answer": "no"})
		no.variant = "ghost"
		yes := b.small("plugin-yes", "core.settings-tab.confirm-yes", "제거", "core.settings-tab.confirm", map[string]any{"kind": "plugin", "id": plugin, "answer": "yes"})
		yes.variant = "danger"
		row.controls = []*SettingsControl{no, yes}
		return row
	}
	ask := b.small("plugin-ask", "core.settings-tab.delete", "제거…", "core.settings-tab.confirm", map[string]any{"kind": "plugin", "id": plugin, "answer": "ask"})
	ask.variant = "danger"
	row.controls = []*SettingsControl{ask}
	return row
}

// buildPluginSettings builds the settings pages of a plugin, each section a group of its rows (docs/spec/settings.md#plugin-page), or the
// group Settings with the line that it has none.
func (s *Shell) buildPluginSettings(b *settingsBuilder, plugin string) error {
	loaded := s.loadedPlugin(plugin)
	if loaded == nil || len(loaded.Settings) == 0 {
		b.group("설정", "플러그인이 선언한 설정.", settingsRow{description: "이 플러그인에는 설정이 없다."})
		return nil
	}
	for _, page := range loaded.Settings {
		if err := s.declaredPage(b, page, plugin); err != nil {
			return err
		}
	}
	return nil
}

// buildPluginSides builds the groups Window sidebars and, for a plugin with a surface, Card sidebar: the four-row sidebar list of each, without
// switches, with the order of the plugin and the links of its places (docs/spec/settings.md#plugin-page).
func (s *Shell) buildPluginSides(b *settingsBuilder, plugin string, surface bool) error {
	scope := s.controlScope("links")
	sets, err := s.settings.Sets(scope)
	if err != nil {
		return err
	}
	links, err := s.settings.Links(scope)
	if err != nil {
		return err
	}
	window, windowCaption, err := s.sideRows(b, sideList{order: plugin + ".win.order", prefix: "window-", plugin: plugin}, sets, links)
	if err != nil {
		return err
	}
	b.sideGroup("창 사이드바", "이 플러그인의 탭이 포커스 카드의 활성 탭인 동안 쓰는 창 사이드바. 세트를 고른 변만 바뀌고, 위에 있는 줄부터 자리를 잡는다.", window...)
	b.model.groups[len(b.model.groups)-1].caption = windowCaption
	if surface {
		card, cardCaption, err := s.sideRows(b, sideList{order: plugin + ".card.order", prefix: "card-", plugin: plugin}, sets, links)
		if err != nil {
			return err
		}
		b.sideGroup("카드 사이드바", "카드 안쪽 네 변. 세트를 고른 변만 보이고, 위에 있는 줄부터 자리를 잡는다. 순서는 이 플러그인의 카드에만 적용된다.", card...)
		b.model.groups[len(b.model.groups)-1].caption = cardCaption
	}
	return nil
}

// pluginRowsOf returns the rows of the plugin pages. Before the host state is read, as without a host, the rows are the loaded plugins,
// each with the state loaded and no action (docs/spec/settings.md#plugins).
func (s *Shell) pluginRowsOf(status PluginsStatus) []PluginRow {
	if status.Core != nil {
		return status.Plugins
	}
	rows := make([]PluginRow, 0, len(s.plugins))
	for _, plugin := range s.plugins {
		version := plugin.Version
		rows = append(rows, PluginRow{ID: plugin.ID, Name: plugin.Name, Description: plugin.Description, State: "loaded",
			Installed: &PluginInstalled{Version: version, Enabled: true}, Sidecars: []PluginSidecar{}})
	}
	return rows
}

// sidecarText lists the sidecars of a plugin as its name and range, or none without a sidecar (docs/spec/settings.md#plugin-page).
func sidecarText(sidecars []PluginSidecar) string {
	if len(sidecars) == 0 {
		return "없음"
	}
	parts := make([]string, len(sidecars))
	for i, sidecar := range sidecars {
		parts[i] = sidecar.Name
		if sidecar.Range != nil {
			parts[i] += " " + *sidecar.Range
		}
	}
	return strings.Join(parts, ", ")
}

// nameOfRow returns the name of the plugin row with the id, which the state lists for each plugin that the page names.
func nameOfRow(rows []PluginRow, id string) string {
	for _, row := range rows {
		if row.ID == id {
			return row.Name
		}
	}
	return id
}

// useMeta is the meta line of the Use row of a plugin page: its category, its id, its installed version and the latest or published
// version, then its sidecars (docs/spec/settings.md#plugin-page).
func useMeta(s *Shell, row PluginRow) (string, error) {
	var parts []string
	if loaded := s.loadedPlugin(row.ID); loaded != nil && len(loaded.Categories) > 0 {
		parts = append(parts, s.settings.Catalog.CategoryLabel(loaded.Categories[0]))
	}
	// default: a plugin without a registry package shows its id (docs/spec/settings.md#plugin-page).
	pkg := row.ID
	if row.Package != nil && *row.Package != "" {
		pkg = *row.Package
	}
	parts = append(parts, pkg, "설치 "+row.Installed.Version)
	update, err := hasUpdate(row)
	if err != nil {
		return "", err
	}
	if update {
		parts[len(parts)-1] += " · 배포 " + *row.Latest
	} else {
		parts[len(parts)-1] += " · 최신"
	}
	if len(row.Sidecars) > 0 {
		parts = append(parts, "사이드카 "+sidecarText(row.Sidecars))
	}
	contributions, err := s.contributionSummary(row.ID)
	if err != nil {
		return "", err
	}
	parts = append(parts, contributions...)
	return strings.Join(parts, " · "), nil
}

// contributionSummary is the contributions of a plugin for the meta line of its Use row: <point> <n> · <state label> for each
// (docs/spec/settings.md#plugin-page).
func (s *Shell) contributionSummary(plugin string) ([]string, error) {
	var summary []string
	for _, entry := range s.contributions.Status() {
		if entry.Plugin != plugin {
			continue
		}
		label := contributionStates[entry.State]
		if label == "" {
			return nil, fmt.Errorf("contribution %s %d of %s has an unknown state %q", entry.Point, entry.Index+1, plugin, entry.State)
		}
		summary = append(summary, fmt.Sprintf("%s %d · %s", entry.Point, entry.Index+1, label))
	}
	return summary, nil
}

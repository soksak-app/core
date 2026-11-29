package workbench

import (
	"encoding/json"
	"errors"
	"fmt"
	"slices"
	"strings"
)

// declaredRows is the rows section of the workbench declaration: the pages in menu order and the labels of the choices, with the groups of
// each page and their rows, which resolveSectionRows derives from the sections of settingsPages (docs/spec/settings.md#search). The web
// host derives the same rows (settings-rows.js).
type declaredRows struct {
	// Pages are the core pages in menu order, resolved by resolvePages from settingsMenu and settingsPages; no member of the file declares them.
	Pages    []declaredRowsPage `json:"-"`
	Accounts struct {
		Description string `json:"description"`
	} `json:"accounts"`
	Labels map[string]map[string]string `json:"labels"`
	// Groups are the sections of each page of settingsPages with their setting rows; no member of the file declares them.
	Groups map[string][]declaredGroup `json:"-"`
}

// declaredRowsPage is a core page of the menu: its id, name, description and design icon of the menu item (docs/spec/settings.md#menu).
type declaredRowsPage struct {
	ID          string `json:"id"`
	Name        string `json:"name"`
	Description string `json:"description"`
	Icon        string `json:"icon"`
}

// declaredGroup is a section of a page with its id, its label as the group name, its description and its setting rows.
type declaredGroup struct {
	ID          string
	Name        string
	Description string
	Rows        []declaredRow
}

// declaredRow is a setting row of a section: the key of its item, or the command of the debug switch, its label and its description.
type declaredRow struct {
	Key         string
	Label       string
	Description string
}

// declaredPageHead is the head part of a settingsPages entry: its title, label, description and declared icon. Its sections are not read here.
type declaredPageHead struct {
	ID          string `json:"id"`
	Title       string `json:"title"`
	Label       string `json:"label"`
	Description string `json:"description"`
	Icon        string `json:"icon"`
}

// menuGroup is a group of the settings menu: its id, its label and its pages in order (docs/spec/settings.md#menu).
type menuGroup struct {
	ID    string
	Label string
	Pages []declaredRowsPage
}

// menuPage is the menu entry of the page id. The page takes its name, description and icon from its settingsPages entry, which must declare
// the icon (docs/spec/settings.md#menu). The web host resolves the same entry in settings-rows.js.
func (c *SettingsCatalog) menuPage(id string) (declaredRowsPage, error) {
	head, ok, err := c.pageHead(id)
	if err != nil {
		return declaredRowsPage{}, err
	}
	if !ok || head.Icon == "" {
		return declaredRowsPage{}, fmt.Errorf("settingsMenu lists the page %s, whose settingsPages entry declares no icon", id)
	}
	return declaredRowsPage{ID: id, Name: head.Label, Description: head.Description, Icon: head.Icon}, nil
}

// menu is the settings menu of the declaration: the groups of settingsMenu in order with their labels, and their pages (docs/spec/settings.md#menu).
func (c *SettingsCatalog) menu() ([]menuGroup, error) {
	groups := make([]menuGroup, 0, len(c.SettingsMenu))
	for _, declared := range c.SettingsMenu {
		group := menuGroup{ID: declared.ID, Label: declared.Label}
		for _, id := range declared.Pages {
			page, err := c.menuPage(id)
			if err != nil {
				return nil, err
			}
			group.Pages = append(group.Pages, page)
		}
		groups = append(groups, group)
	}
	return groups, nil
}

// menuPageOf is the menu entry of the page id of the declared menu; a page that no group of settingsMenu lists is refused.
func (c *SettingsCatalog) menuPageOf(id string) (declaredRowsPage, error) {
	for _, declared := range c.SettingsMenu {
		if slices.Contains(declared.Pages, id) {
			return c.menuPage(id)
		}
	}
	return declaredRowsPage{}, fmt.Errorf("unknown settings page %s", id)
}

// resolvePages sets the core pages to the pages of the group settings of settingsMenu, in its order.
func (c *SettingsCatalog) resolvePages() error {
	groups, err := c.menu()
	if err != nil {
		return err
	}
	for _, group := range groups {
		if group.ID == "settings" {
			c.Rows.Pages = group.Pages
			return nil
		}
	}
	return errors.New("settingsMenu declares no group settings")
}

// resolveSectionRows gives each page of settingsPages the groups of its sections: each section is a group with its id and label, and each
// item with a key is a row of that key; a Toggle that runs core.settings.debug is the row of its command, which has no key of the values
// table (docs/spec/settings.md#search). An item with neither, such as a preview or a list, is no setting row. The web host derives the
// same rows in settings-rows.js.
func (c *SettingsCatalog) resolveSectionRows() error {
	c.Rows.Groups = map[string][]declaredGroup{}
	c.GlobalKeys = nil
	for _, raw := range c.SettingsPages {
		var page DeclaredPage
		if err := json.Unmarshal(raw, &page); err != nil {
			return fmt.Errorf("settingsPages: %w", err)
		}
		groups := make([]declaredGroup, 0, len(page.Sections))
		for _, section := range page.Sections {
			group := declaredGroup{ID: section.ID, Name: section.Label, Description: section.Description}
			for _, item := range section.Items {
				if item.Scope == "global" {
					c.GlobalKeys = append(c.GlobalKeys, item.Key)
				}
				key := item.Key
				if key == "" && item.Component == "Toggle" && item.Command == "core.settings.debug" {
					key = item.Command
				}
				if key != "" {
					group.Rows = append(group.Rows, declaredRow{Key: key, Label: item.Label, Description: item.Description})
				}
			}
			groups = append(groups, group)
		}
		c.Rows.Groups[page.ID] = groups
	}
	if len(c.GlobalKeys) == 0 {
		return errors.New("settingsPages declares no setting item with scope global")
	}
	return nil
}

// pageHead returns the menu part of the page of settingsPages with the id, or false when the declaration has none.
func (c SettingsCatalog) pageHead(id string) (declaredPageHead, bool, error) {
	for _, raw := range c.SettingsPages {
		var head declaredPageHead
		if err := json.Unmarshal(raw, &head); err != nil {
			return declaredPageHead{}, false, fmt.Errorf("settingsPages: %w", err)
		}
		if head.ID == id {
			return head, true, nil
		}
	}
	return declaredPageHead{}, false, nil
}

// declaredPage returns the page of settingsPages with the id, or false when the declaration has none.
func (c SettingsCatalog) declaredPage(id string) (DeclaredPage, bool, error) {
	for _, raw := range c.SettingsPages {
		var head struct {
			ID string `json:"id"`
		}
		if err := json.Unmarshal(raw, &head); err != nil {
			return DeclaredPage{}, false, fmt.Errorf("settingsPages: %w", err)
		}
		if head.ID != id {
			continue
		}
		var page DeclaredPage
		if err := json.Unmarshal(raw, &page); err != nil {
			return DeclaredPage{}, false, fmt.Errorf("settingsPages %s: %w", id, err)
		}
		return page, true, nil
	}
	return DeclaredPage{}, false, nil
}

// group returns the declared group of the page with the name, or an error when the declaration has none.
func (r declaredRows) groupByID(page, id string) (declaredGroup, bool) {
	for _, group := range r.Groups[page] {
		if group.ID == id {
			return group, true
		}
	}
	return declaredGroup{}, false
}

// rowMatch is a row that a search matched, with the page and the group that draw it.
type rowMatch struct {
	page, group string
	row         declaredRow
}

// match returns the rows that the query matches, in the order of the pages, the groups and the rows. A row matches when the lower-case
// query is a substring of its label, its description, its group name or its key (docs/spec/settings.md#search). The web host matches
// the same rows with the same rule (matchingRowKeys of settings-rows.js).
func (r declaredRows) match(query string) []rowMatch {
	needle := strings.ToLower(query)
	contains := func(text string) bool { return strings.Contains(strings.ToLower(text), needle) }
	var matches []rowMatch
	for _, page := range r.Pages {
		for _, group := range r.Groups[page.ID] {
			for _, row := range group.Rows {
				if contains(row.Label) || contains(row.Description) || contains(group.Name) || contains(row.Key) {
					matches = append(matches, rowMatch{page: page.ID, group: group.Name, row: row})
				}
			}
		}
	}
	return matches
}

// pageDescription returns the description of the page with the id, which the declaration gives under the title of the page, or empty
// for an id that the declaration does not name (docs/spec/settings.md#pages).
func (r declaredRows) pageDescription(id string) string {
	for _, page := range r.Pages {
		if page.ID == id {
			return page.Description
		}
	}
	return ""
}

// pageName returns the name of the page with the id, which the declaration names.
func (r declaredRows) pageName(id string) string {
	for _, page := range r.Pages {
		if page.ID == id {
			return page.Name
		}
	}
	return id
}

// buildSearch draws the results of the query in place of a page (docs/spec/settings.md#search): the heading, the count of the settings and
// of the installed plugins, then one group for each page with its matched rows, the plugin settings with their controls, the installed
// plugins, and the card of the catalog plugins. Each drawn setting row is in the declared rows, so the status lists it.
func (s *Shell) buildSearch(b *settingsBuilder, query string, match settingsMatch) error {
	rows := s.settings.Catalog.Rows
	keys := match.keys()
	caption := fmt.Sprintf("%d개 설정", len(keys))
	if len(match.installed) > 0 {
		caption += fmt.Sprintf(" · 플러그인 %d개", len(match.installed))
	}
	// The body draws the rows of the groups only, so each caption of the head is a row of the first group.
	head := []*SettingsControl{
		b.add(SettingsControl{Label: fmt.Sprintf("“%s” 찾기", query), kind: controlCaption}),
		b.add(SettingsControl{Label: caption, kind: controlCaption}),
	}
	if len(keys) == 0 && len(match.installed) == 0 && len(match.catalog) == 0 {
		head = append(head, b.add(SettingsControl{Label: "일치하는 설정이 없다.", kind: controlCaption}))
	}
	b.Group("", "", settingsRow{controls: head})
	if len(keys) == 0 && len(match.installed) == 0 && len(match.catalog) == 0 {
		return nil
	}
	if err := s.drawCoreMatches(b, rows, match.rows); err != nil {
		return err
	}
	for _, definition := range match.pluginSettings {
		rows, err := s.pluginItemRows(b, definition.Plugin, strings.TrimPrefix(definition.Key, definition.Plugin+"."))
		if err != nil {
			return err
		}
		b.group("플러그인 › "+s.pluginName(definition.Plugin), "", rows...)
	}
	if len(match.installed) > 0 {
		status := s.pluginOperations.Status()
		busy := status.Operation != nil && status.Operation.State == "running"
		entries, err := s.installedEntries(s.pluginRowsOf(status))
		if err != nil {
			return err
		}
		// The rows of the search are the rows of InstalledList and run its declared commands.
		commands, err := s.installedRowCommands()
		if err != nil {
			return err
		}
		var installed []settingsRow
		for _, entry := range entries {
			if slices.Contains(match.installed, entry.row.ID) {
				installed = append(installed, s.installedRows(b, entry, status, busy, commands)...)
			}
		}
		b.Group("설치된 플러그인", "", installed...)
	}
	if len(match.catalog) > 0 {
		names := strings.Join(match.catalog[:min(len(match.catalog), 4)], ", ")
		if len(match.catalog) > 4 {
			names += " …"
		}
		card := settingsRow{controls: []*SettingsControl{
			b.add(SettingsControl{Label: fmt.Sprintf("찾아보기에 %d개 더 있다", len(match.catalog)), kind: controlCaption}),
			b.add(SettingsControl{Label: names, kind: controlCaption}),
			b.small("browse-find", "core.settings-tab.browse-find", "찾아보기에서 보기", "core.settings-tab.browse", map[string]any{"query": query}),
		}}
		b.Group("", "", card)
	}
	return nil
}

// drawCoreMatches draws the matched core rows with their page controls. Each page is built as the settings tab builds it, and the rows
// that hold a matched key are taken from it in the order of the match (docs/spec/settings.md#search).
func (s *Shell) drawCoreMatches(b *settingsBuilder, rows declaredRows, matches []rowMatch) error {
	var pages []string
	for _, match := range matches {
		if !slices.Contains(pages, match.page) {
			pages = append(pages, match.page)
		}
	}
	builders := s.pageBuilders()
	for _, page := range pages {
		scratch := &settingsBuilder{model: &settingsModel{labels: map[string]string{}}, counts: map[string]int{}}
		if err := builders[page](scratch); err != nil {
			return err
		}
		// A row is identified by its group and its place in the group, so a row that holds two matched keys is drawn once.
		type placed struct {
			id    string
			group string
			row   settingsRow
		}
		byKey := map[string][]placed{}
		for _, group := range scratch.model.groups {
			for index, row := range group.rows {
				seen := map[string]bool{}
				for _, key := range rowKeys(row) {
					if !seen[key] {
						seen[key] = true
						byKey[key] = append(byKey[key], placed{id: fmt.Sprintf("%s#%d", group.name, index), group: group.name, row: row})
					}
				}
			}
		}
		drawn := map[string]bool{}
		for _, match := range matches {
			if match.page != page {
				continue
			}
			found, ok := byKey[match.row.Key]
			if !ok {
				return fmt.Errorf("the search matches %s, which the page %s does not draw", match.row.Key, page)
			}
			// The label of a matched setting counts it in the scope segment of the results (docs/spec/settings.md#search).
			if label, ok := scratch.model.labels[match.row.Key]; ok {
				b.model.labels[match.row.Key] = label
			}
			// The rows of one group are drawn in one group, in the order of the page.
			var groupOrder []string
			rowsByGroup := map[string][]settingsRow{}
			for _, item := range found {
				if drawn[item.id] {
					continue
				}
				drawn[item.id] = true
				if _, ok := rowsByGroup[item.group]; !ok {
					groupOrder = append(groupOrder, item.group)
				}
				rowsByGroup[item.group] = append(rowsByGroup[item.group], item.row)
			}
			for _, name := range groupOrder {
				b.Group(rows.pageName(page)+" · "+name, "", rowsByGroup[name]...)
			}
			b.model.declaredRows = append(b.model.declaredRows, settingsRow{key: match.row.Key, controls: found[0].row.controls})
		}
	}
	return nil
}

// rowKeys returns the setting keys of a row: its own key and the keys of its controls.
func rowKeys(row settingsRow) []string {
	var keys []string
	if row.key != "" {
		keys = append(keys, row.key)
	}
	for _, control := range row.controls {
		if control.Key != nil {
			keys = append(keys, *control.Key)
		}
	}
	return keys
}

// pluginName returns the name of a loaded plugin, or its id when it is not loaded.
func (s *Shell) pluginName(id string) string {
	for _, plugin := range s.plugins {
		if plugin.ID == id {
			return plugin.Name
		}
	}
	return id
}

// settingsMatch is the match of a query over the core rows, the plugin settings, the installed plugins and the catalog plugins
// (docs/spec/settings.md#search). The web host matches the same inputs with the same rule (matchSettings of settings-match.js).
type settingsMatch struct {
	rows           []rowMatch
	pluginSettings []SettingDefinition
	installed      []string
	catalog        []string
}

// keys returns the keys of the matched settings: the core rows in the order of the table, then the plugin settings.
func (m settingsMatch) keys() []string {
	keys := []string{}
	for _, match := range m.rows {
		keys = append(keys, match.row.Key)
	}
	for _, definition := range m.pluginSettings {
		keys = append(keys, definition.Key)
	}
	return keys
}

// matchSettings matches the query. A plugin setting matches by its label, its description or the name of its plugin; an installed or
// catalog plugin row matches by its name, its id or its description. The rows come from the plugin status of the production reader, so the
// installed plugins are the rows that are not available and the catalog plugins are the available ones.
func (s *Shell) matchSettings(store *SettingsStore, query string) settingsMatch {
	needle := strings.ToLower(query)
	contains := func(texts ...string) bool {
		for _, text := range texts {
			if strings.Contains(strings.ToLower(text), needle) {
				return true
			}
		}
		return false
	}
	match := settingsMatch{rows: store.Catalog.Rows.match(query), installed: []string{}}
	names := map[string]string{}
	for _, plugin := range s.plugins {
		names[plugin.ID] = plugin.Name
	}
	for _, definition := range store.Definitions {
		if contains(definition.Label, definition.Description, names[definition.Plugin]) {
			match.pluginSettings = append(match.pluginSettings, definition)
		}
	}
	for _, row := range s.pluginOperations.Status().Plugins {
		texts := []string{row.Name, row.ID, row.Description}
		// A row matches by the categories of its loaded plugin (docs/spec/settings.md#plugins); a row without a loaded plugin has none.
		if loaded := s.loadedPlugin(row.ID); loaded != nil {
			texts = append(texts, loaded.Categories...)
		}
		if !contains(texts...) {
			continue
		}
		if row.State == "available" {
			match.catalog = append(match.catalog, row.Name)
		} else {
			match.installed = append(match.installed, row.ID)
		}
	}
	return match
}

package workbench

import (
	"encoding/json"
	"errors"
	"fmt"
	"maps"
	"slices"
	"strings"
	"time"
)

// The commands of the settings tab that change its state, and the toast of the last change (docs/spec/settings.md#saving-and-undo,
// #search and #status).

// settingsUndoDelay is the time the toast of a change stays on the tab (docs/spec/settings.md#saving-and-undo).
const settingsUndoDelay = 5 * time.Second

// registerSettingsTabCommands registers the commands of the settings tab that are not the commands of the page builders.
func (s *Shell) registerSettingsTabCommands() {
	w := &s.settingsState
	search := func(value windowParam) error {
		if value.Query == nil {
			return Refuse(InvalidParams, "query must be a string")
		}
		w.query = *value.Query
		return nil
	}
	windowAct(s, "core.settings-tab.search", search)
	windowAct(s, "core.settings-tab.browse", func(value windowParam) error {
		if value.Query != nil {
			w.browse.query = *value.Query
			w.browse.limit = settingsBrowseFirst
		}
		if value.HideInstalled != nil {
			w.browse.hideInstalled = *value.HideInstalled
			w.browse.limit = settingsBrowseFirst
		}
		if value.Maker != nil {
			if !slices.Contains(settingsBrowseMakers, *value.Maker) {
				return oneOf("maker", settingsBrowseMakers)
			}
			w.browse.maker = *value.Maker
			w.browse.limit = settingsBrowseFirst
		}
		if value.Sort != nil {
			if !slices.Contains(settingsBrowseSorts, *value.Sort) {
				return oneOf("sort", settingsBrowseSorts)
			}
			w.browse.sort = *value.Sort
			w.browse.limit = settingsBrowseFirst
		}
		if value.Category != nil {
			if !slices.Contains(s.settings.Catalog.BrowseCategories(), *value.Category) {
				return oneOf("category", s.settings.Catalog.BrowseCategories())
			}
			w.browse.category = *value.Category
			w.browse.limit = settingsBrowseFirst
		}
		if value.More != nil {
			if !*value.More {
				return Refuse(InvalidParams, "more must be true")
			}
			w.browse.limit += settingsBrowseFirst
		}
		// The command opens the page Browse from any page, with no chosen plugin and no find text (docs/spec/settings.md#browse).
		w.page, w.chosen, w.find = "browse", "", ""
		return nil
	})
	windowAct(s, "core.settings-tab.undo", func(windowParam) error {
		s.undoChange()
		return nil
	})
	windowAct(s, "core.settings-tab.confirm", func(value windowParam) error {
		if value.Kind == nil || value.ID == nil {
			return errors.New("kind and id must be strings")
		}
		switch value.Answer {
		case "ask":
			w.confirm = settingsConfirm{kind: *value.Kind, id: *value.ID}
		case "no":
			w.confirm = settingsConfirm{}
		case "yes":
			if w.confirm.kind != *value.Kind || w.confirm.id != *value.ID {
				return fmt.Errorf("no confirmation of %s %s is open", *value.Kind, *value.ID)
			}
			w.confirm = settingsConfirm{}
			return s.confirmed(*value.Kind, *value.ID)
		default:
			return fmt.Errorf("unknown answer %s", value.Answer)
		}
		return nil
	})
}

// oneOf is the refusal of a member name of core.settings-tab.browse whose value is not one of choices, with the text of the page
// (docs/spec/settings.md#browse).
func oneOf(name string, choices []string) error {
	return Refuse(InvalidParams, "%s must be one of %s", name, strings.Join(choices, ", "))
}

// confirmed runs the removal that a confirmation of kind confirmed: a set is deleted in the scope of its sets, and a plugin is removed.
func (s *Shell) confirmed(kind, id string) error {
	switch kind {
	case "set":
		// The run sends only the members that the command declares, so the schema accepts it.
		s.binder.run("core.settings.sets.delete", map[string]any{"id": id, "scope": inScope(s.settingsState.scope)})
	case "plugin":
		s.binder.run("core.plugins.remove", pluginParam{Plugin: id})
	default:
		return fmt.Errorf("unknown confirmation kind %s", kind)
	}
	return nil
}

// shownSetting is the value of a setting key that the settings tab shows in its scope, and whether the shown project overrides the key.
type shownSetting struct {
	value      any
	overridden bool
}

// shownBefore returns the value of each setting key that the settings tab shows in its scope before a change, or nil when the change
// shows no toast: a change while the tab is not open in front, and the change of the undo button (docs/spec/settings.md#saving-and-undo).
func (s *Shell) shownBefore() map[string]shownSetting {
	w := &s.settingsState
	if !w.open || !w.front || w.reverting {
		return nil
	}
	scope := inScope(w.scope)
	shown := map[string]shownSetting{}
	for _, key := range s.settings.shownKeys() {
		shown[key] = shownSetting{value: s.settings.Scoped(key, scope), overridden: s.settings.Overridden(key)}
	}
	return shown
}

// recordChanges shows the toast of a change by any command from the values before that the tab showed: the toast of the theme when
// the theme changed, and otherwise the toast of the one key whose shown value changed. A change of several keys, or of quiet keys
// only, shows none and leaves the toast shown (docs/spec/settings.md#saving-and-undo).
func (s *Shell) recordChanges(before map[string]shownSetting) {
	if before == nil {
		return
	}
	scope := inScope(s.settingsState.scope)
	changed := []string{}
	for _, key := range slices.Sorted(maps.Keys(before)) {
		if !undoQuiet(key) && !sameSetting(before[key].value, s.settings.Scoped(key, scope)) {
			changed = append(changed, key)
		}
	}
	if slices.Contains(changed, "theme") {
		// default: a theme or a mode that is no text shows the empty name, which the store never holds.
		oldName, _ := before["theme"].value.(string)
		// default: a mode that is no text shows the empty name, which the store never holds.
		oldMode, _ := before["mode"].value.(string)
		// default: a theme that is no text shows the empty name, which the store never holds.
		newName, _ := s.settings.Scoped("theme", scope).(string)
		s.recordTheme(scope, oldName, oldMode, newName)
		return
	}
	if len(changed) != 1 {
		return
	}
	key := changed[0]
	s.recordChange(key, scope, before[key].value, s.settings.Scoped(key, scope), before[key].overridden)
}

// sameSetting tells whether two values of a setting are the same value, compared in their JSON text, so a number read back from the
// store equals the same number of a default.
func sameSetting(a, b any) bool {
	left, errLeft := json.Marshal(a)
	right, errRight := json.Marshal(b)
	return errLeft == nil && errRight == nil && string(left) == string(right)
}

// recordChange shows the toast of a change made while the tab is open in front: the old and new value of key in scope. A change made
// while the tab is closed or behind the work screen or the project home shows no toast. The toast lasts settingsUndoDelay and a new toast replaces the one shown.
func (s *Shell) recordChange(key, scope string, old, new any, wasOverridden bool) {
	w := &s.settingsState
	// The toast shows while the tab is open in front only (docs/spec/settings.md#saving-and-undo).
	if !w.open || !w.front || key == "" || undoQuiet(key) {
		return
	}
	label := key
	if model := w.model; model != nil {
		if name, ok := model.labels[key]; ok {
			label = name
		}
	}
	// A side switch is labelled by its side, as its toast reads (docs/spec/settings.md#saving-and-undo).
	if side, ok := sideNames[key]; ok {
		label = side + " 사이드바 보이기"
	}
	if order, ok := pluginOrderLabel(key); ok {
		label = order
	}
	toast := &settingsUndo{key: key, label: label, scope: scope, old: old, new: new, reset: scope == "project" && !wasOverridden}
	toast.text = s.undoText(key, label, old, new)
	s.showUndo(toast)
}

// recordTheme shows the toast of a theme change: Theme: <old> → <new>. Its undo restores the old theme and mode.
func (s *Shell) recordTheme(scope, oldName, oldMode, newName string) {
	w := &s.settingsState
	if !w.open || !w.front || oldName == newName {
		return
	}
	toast := &settingsUndo{key: "theme", label: "테마", scope: scope, old: oldName, new: newName, mode: oldMode}
	toast.text = fmt.Sprintf("테마: %s → %s", oldName, newName)
	s.showUndo(toast)
}

// undoQuiet tells whether a change shows no toast: the sets, the links and the diagnostics switches. A plugin order is a visible change
// that the person can undo, so it shows its toast (docs/spec/settings.md#saving-and-undo).
func undoQuiet(key string) bool {
	switch key {
	case "sets", "links", "diagnostics.log", "diagnostics.performance":
		return true
	}
	return false
}

// pluginOrderLabel is the label of the toast of a plugin order, the window-sidebar placement order or the card-sidebar placement order, and false for another key
// (docs/spec/settings.md#saving-and-undo).
func pluginOrderLabel(key string) (string, bool) {
	switch {
	case strings.HasSuffix(key, ".win.order"):
		return "창 사이드바 배치 순서", true
	case strings.HasSuffix(key, ".card.order"):
		return "카드 사이드바 배치 순서", true
	}
	return "", false
}

// undoText is the text of the toast of a change: a side switch names its side, a sidebar order and a plugin order list its sides, and any other change
// shows <label>: <old> → <new> with each value as a control shows it (docs/spec/settings.md#saving-and-undo).
func (s *Shell) undoText(key, label string, old, new any) string {
	if side, ok := sideNames[key]; ok {
		return fmt.Sprintf("%s 사이드바 보이기: %s → %s", side, s.undoValueText(key, old), s.undoValueText(key, new))
	}
	order, plugin := pluginOrderLabel(key)
	if key == "sidebarOrder" || plugin {
		names := []string{}
		if list, ok := new.([]any); ok {
			for _, item := range list {
				names = append(names, sideNames[fmt.Sprint(item)])
			}
		}
		if plugin {
			return order + ": " + strings.Join(names, " → ")
		}
		return "배치 순서: " + strings.Join(names, " → ")
	}
	return fmt.Sprintf("%s: %s → %s", label, s.undoValueText(key, old), s.undoValueText(key, new))
}

// undoValueText is a value of a toast: a switch shows On or Off, a choice shows the label of its option, and any other value is its text.
func (s *Shell) undoValueText(key string, value any) string {
	if on, ok := value.(bool); ok {
		if on {
			return "켬"
		}
		return "끔"
	}
	if model := s.settingsState.model; model != nil {
		for _, control := range model.controls {
			if control.Key != nil && *control.Key == key {
				if label, ok := control.labels[valueText(value)]; ok {
					return label
				}
			}
		}
	}
	return valueText(value)
}

// showUndo shows the toast, which replaces the one shown and lasts settingsUndoDelay.
func (s *Shell) showUndo(toast *settingsUndo) {
	w := &s.settingsState
	if w.undo != nil && w.undo.cancel != nil {
		w.undo.cancel()
	}
	if s.tabs != nil {
		// timer clock undo toast: the toast offers its undo for its span, so elapsed time ends it and the foot of the tab is drawn
		// again.
		toast.cancel = s.tabs.after(settingsUndoDelay.Milliseconds(), func() {
			if w.undo == toast {
				w.undo = nil
				s.options.Invalidate()
			}
		})
	}
	w.undo = toast
}

// undoChange runs the change of the toast with its old value and removes the toast. Without a toast it changes nothing.
func (s *Shell) undoChange() {
	w := &s.settingsState
	toast := w.undo
	if toast == nil {
		return
	}
	if toast.cancel != nil {
		toast.cancel()
	}
	w.undo = nil
	// The change goes through the store and the same path as its command, without a toast of its own.
	w.reverting = true
	defer func() { w.reverting = false }()
	if toast.key == "theme" {
		name, err := typedSetting[string]("theme", toast.old)
		if err != nil {
			s.fail(err)
			return
		}
		if err := s.changing("core.settings.theme", func() error { return s.settings.Theme(name, toast.mode, toast.scope) }); err != nil {
			s.fail(err)
		}
		return
	}
	if toast.reset {
		if err := s.changing("core.settings.reset", func() error { return s.settings.Reset([]string{toast.key}) }); err != nil {
			s.fail(err)
		}
		return
	}
	if err := s.changing("core.settings.change", func() error { return s.settings.Change(toast.key, toast.old, toast.scope) }); err != nil {
		s.fail(err)
	}
}

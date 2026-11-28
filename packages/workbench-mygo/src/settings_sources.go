package workbench

import (
	"bytes"
	"encoding/json"
	"fmt"
	"reflect"
	"slices"
	"strconv"

	sok "github.com/soksak-app/core/packages/sok/go/src"
)

// settingsSource is a status that a data item of the shown plugin page names: its last value and the end of its observation.
type settingsSource struct {
	value any
	stop  func()
}

// observeSources follows the statuses that the shown model names and ends the observation of every other one, so a status is followed
// while a page of its items is shown and the settings tab is open (docs/spec/settings.md#declarations). A sent value that differs from
// the last one rebuilds the model.
func (s *Shell) observeSources(names []string) {
	w := &s.settingsTab
	for name, source := range w.sources {
		if !slices.Contains(names, name) {
			source.stop()
			delete(w.sources, name)
		}
	}
	for _, name := range names {
		if w.sources[name] != nil {
			continue
		}
		if w.sources == nil {
			w.sources = map[string]*settingsSource{}
		}
		source := &settingsSource{}
		w.sources[name] = source
		source.stop = s.registry.Observe(name, nil, false, func(value any) {
			if reflect.DeepEqual(source.value, value) {
				return
			}
			source.value = value
			s.settingsInputsChanged()
		})
	}
}

// sourceValue decodes the last value of the status name that a data item of plugin reads in the form of its component, and returns it
// with its JSON text as JSON.stringify writes it, which is the text of a refusal in both hosts. A status that nothing sent gives ok false.
// A value outside the form shows its error through sourceRefused and gives ok false, and the next value of the form or no value withdraws
// that error (docs/spec/settings.md#declarations).
func sourceValue[T any](s *Shell, b *settingsBuilder, plugin, name, component, form string) (value T, sent string, ok bool, err error) {
	if !s.registry.isDeclared("status", name) {
		return value, "", false, fmt.Errorf("the %s reads %s, which is not a declared status", component, name)
	}
	b.model.sources = append(b.model.sources, name)
	source := s.settingsTab.sources[name]
	if source == nil || source.value == nil {
		s.errors.WithdrawFrom(sourceErrorOrigin(name))
		return value, "", false, nil
	}
	encoded, err := json.Marshal(source.value)
	if err != nil {
		return value, "", false, err
	}
	if sent, err = sok.JSONText(string(encoded)); err != nil {
		return value, "", false, fmt.Errorf("the %s reads %s, whose value %s has no JSON.stringify text: %w", component, name, encoded, err)
	}
	decoder := json.NewDecoder(bytes.NewReader(encoded))
	decoder.DisallowUnknownFields()
	if err := decoder.Decode(&value); err != nil {
		s.sourceRefused(plugin, name, component, form, sent)
		return value, sent, false, nil
	}
	s.errors.WithdrawFrom(sourceErrorOrigin(name))
	return value, sent, true, nil
}

// sourceErrorOrigin is the source of the shown error of a value of the status name, which a value of the form withdraws.
func sourceErrorOrigin(name string) string { return "settings source " + name }

// sourceRefused shows the error of a value outside the form of a component through the error display path: the plugin, the status, the
// component, the form and the value.
func (s *Shell) sourceRefused(plugin, name, component, form, sent string) {
	s.errors.ShowFrom(workbenchErrorPlace, sourceErrorOrigin(name), fmt.Sprintf("plugin %s status %s: the %s reads %s, it has %s", plugin, name, component, form, sent), "")
	s.options.Invalidate()
}

// sourceBadge is one entry of the value of the source of a Badge.
type sourceBadge struct {
	Label string `json:"label"`
	Tone  string `json:"tone"`
}

// badgeTones are the tones of a Badge; the error color belongs to the error display path (docs/spec/settings.md#controls).
var badgeTones = []string{"ok", "warn", "acc", "neutral"}

// badgeRow is the row of a Badge item: one badge of each {label, tone} of its source, and no badge while the source has no value.
func (s *Shell) badgeRow(b *settingsBuilder, item DeclaredItem, plugin string) (settingsRow, error) {
	row := settingsRow{name: item.Label, description: item.Description}
	const form = "[{label, tone}] with a tone of ok, warn, acc or neutral"
	entries, sent, ok, err := sourceValue[[]sourceBadge](s, b, plugin, item.Source, "Badge", form)
	if err != nil || !ok {
		return row, err
	}
	for _, entry := range entries {
		if entry.Label == "" || !slices.Contains(badgeTones, entry.Tone) {
			s.sourceRefused(plugin, item.Source, "Badge", form, sent)
			return row, nil
		}
	}
	for _, entry := range entries {
		row.controls = append(row.controls, pluginBadge(b, entry.Label, entry.Tone))
	}
	return row, nil
}

// sourceStatus is one row of the value of the source of a Status; a member that the row lacks is nil.
type sourceStatus struct {
	ID    *string `json:"id"`
	Label *string `json:"label"`
	Path  *string `json:"path"`
	State *string `json:"state"`
}

// statusBadges are the badges of the states of a Status row: the label and the tone (docs/spec/settings.md#declarations).
var statusBadges = map[string][2]string{"ok": {"설치됨", "ok"}, "diff": {"다름", "warn"}, "missing": {"없음", "warn"}, "error": {"오류", "warn"}}

// statusLine is the content of a row of a Status: the badge of its state, its label, its path, and the item command button core.settings-tab.button of a state that is
// not ok.
type statusLine struct {
	badge       *SettingsControl
	label, path string
	action      *SettingsControl
}

// statusRows is the row of a Status item: one line of each {id, label, path, state} of its source, keyed <source>:<id>, and no line while
// the source has no value. The button core.settings-tab.button of a line runs the first of the item commands with the id of the line.
func (s *Shell) statusRows(b *settingsBuilder, item DeclaredItem, plugin string) (settingsRow, error) {
	row := settingsRow{name: item.Label, description: item.Description, status: true}
	if len(item.Commands) == 0 {
		return row, fmt.Errorf("the Status names no command")
	}
	const form = "[{id, label, path, state}] of texts with a state of ok, diff, missing or error"
	entries, sent, ok, err := sourceValue[[]sourceStatus](s, b, plugin, item.Source, "Status", form)
	if err != nil || !ok {
		return row, err
	}
	for _, entry := range entries {
		if entry.ID == nil || entry.Label == nil || entry.Path == nil || entry.State == nil {
			s.sourceRefused(plugin, item.Source, "Status", form, sent)
			return row, nil
		}
		if _, known := statusBadges[*entry.State]; !known {
			s.sourceRefused(plugin, item.Source, "Status", form, sent)
			return row, nil
		}
	}
	for _, entry := range entries {
		key := item.Source + ":" + *entry.ID
		badge := statusBadges[*entry.State]
		line := &statusLine{label: *entry.Label, path: *entry.Path}
		control := b.add(SettingsControl{Name: "core.settings-tab.status-row", Key: text(key), Label: *entry.Label, kind: controlStatus, status: line})
		line.badge = b.add(SettingsControl{Name: "core.settings-tab.badge", Key: text(key), Label: badge[0], tone: badge[1], Icon: "badge-" + badge[1], kind: controlBadge})
		if *entry.State != "ok" {
			line.action = b.small(key, "core.settings-tab.button", "고치기", item.Commands[0], map[string]any{"id": *entry.ID})
		}
		row.controls = append(row.controls, control)
	}
	return row, nil
}

// chipSource is one entry of the value of the source of a Chip; a member that the entry lacks is nil.
type chipSource struct {
	Value any     `json:"value"`
	Label *string `json:"label"`
}

// chipEntry is a chip of a Chip with source: its key, the text of its value, its label, and its value as the source sent it.
type chipEntry struct {
	key, label string
	value      any
}

// sourceChips reads the chips of a Chip with source: each {value, label} with a text or number value and a text label. A value outside
// the form shows its error through sourceRefused and gives ok false.
func (s *Shell) sourceChips(b *settingsBuilder, item DeclaredItem, plugin string) ([]chipEntry, bool, error) {
	const form = "[{value, label}] with a text or number value and a text label"
	entries, sent, ok, err := sourceValue[[]chipSource](s, b, plugin, item.Source, "Chip", form)
	if err != nil || !ok {
		return nil, false, err
	}
	chips := make([]chipEntry, 0, len(entries))
	for _, entry := range entries {
		var key string
		switch value := entry.Value.(type) {
		case string:
			key = value
		case float64:
			// The key of a number is its shortest text, as the web host names it with String(value).
			key = strconv.FormatFloat(value, 'f', -1, 64)
		default:
			s.sourceRefused(plugin, item.Source, "Chip", form, sent)
			return nil, false, nil
		}
		if entry.Label == nil {
			s.sourceRefused(plugin, item.Source, "Chip", form, sent)
			return nil, false, nil
		}
		chips = append(chips, chipEntry{key: key, label: *entry.Label, value: entry.Value})
	}
	return chips, true, nil
}

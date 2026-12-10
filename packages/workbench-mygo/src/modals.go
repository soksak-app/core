package workbench

import (
	"encoding/json"
	"errors"
	"fmt"
	"reflect"
	"slices"
	"strconv"

	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// The modals of the window (docs/spec/plugins.md#presentations): core.layout.open with the presentation modal opens the surface of a
// plugin that declares the presentation as a dialog surface over the window. The host keys a dialog surface by the prefix dialog/, so it
// keeps the modal above the other surfaces, blurs them, waits for its keyboard and passes no wheel behind it, as for a dialog. A window
// shows one modal at a time, as its dialog, and the others wait in the order of their opens.

// modalName is the name of the start value dialog of a modal; a declared dialog name never starts with @.
const modalName = "@modal"

// modalEntry is one modal of the window, shown or waiting.
type modalEntry struct {
	id, plugin string
	// params are the checked params of the tab of the plugin, nil for null.
	params json.RawMessage
	place  modalPlace
	// opener is the surface of the caller of the open, or core.
	opener string
	// title is the title that the view reported, nil before one.
	title *string
}

// modalPlace is where the open-as-tab control puts a modal as a tab.
type modalPlace struct {
	Card      string  `json:"card"`
	Side      *string `json:"side"`
	Neighbour bool    `json:"neighbour"`
}

// modalStatusEntry is an entry of the status core.modals.
type modalStatusEntry struct {
	Tab    string          `json:"tab"`
	Plugin string          `json:"plugin"`
	Params json.RawMessage `json:"params"`
	Title  *string         `json:"title"`
	Place  modalPlace      `json:"place"`
	Opener string          `json:"opener"`
	Shown  bool            `json:"shown"`
}

// modalOf returns the modal entry id of the window, shown or waiting, or nil.
func (s *Shell) modalOf(id string) *modalEntry {
	for _, entry := range s.modals {
		if entry.id == id {
			return entry
		}
	}
	return nil
}

// shownModal returns the shown modal of the surface, or nil when the surface is no shown modal.
func (s *Shell) shownModal(surface string) *modalEntry {
	if s.dialog == nil || s.dialog.modal == nil || s.dialog.id() != surface {
		return nil
	}
	return s.dialog.modal
}

// openerOf returns the opener of a modal from the caller of its open: the surface of a surface caller, and core for any other caller.
func openerOf(caller json.RawMessage) string {
	var fields struct {
		Kind    string `json:"kind"`
		Surface string `json:"surface"`
	}
	if json.Unmarshal(caller, &fields) == nil && fields.Kind == "surface" && fields.Surface != "" {
		return fields.Surface
	}
	return "core"
}

// openModal serves core.layout.open with the presentation modal: the place of the modal is checked as the open of a tab checks it, a
// shown or waiting modal of the plugin with equal params answers again, and otherwise the modal waits after the others. The answer is
// {card: null, tab} with the surface id of the modal.
func (s *Shell) openModal(value layoutOpenParam, caller json.RawMessage) (any, error) {
	switch {
	case value.Path != nil:
		return nil, fmt.Errorf("core.layout.open takes path only for a tab")
	case value.Plugin == nil:
		return nil, fmt.Errorf("core.layout.open needs plugin or path")
	case value.Side != nil && !splitSide(*value.Side):
		return nil, fmt.Errorf("unknown side %s; use left, right, top or bottom", *value.Side)
	case value.Neighbour != nil && *value.Neighbour && value.Side == nil:
		return nil, fmt.Errorf("neighbour needs a side")
	}
	plugin := *value.Plugin
	known, err := s.knownPlugin(plugin)
	if err != nil {
		return nil, err
	}
	if unit := s.units[plugin]; unit == nil || !unit.Modal || len(unit.Composition) == 0 {
		return nil, fmt.Errorf("plugin %s does not declare the presentation modal", plugin)
	} else if unit.Declaration.Kind == "spec" {
		// A modal is a dialog surface, and a dialog stays a view until the top layer draws spec dialogs (docs/spec/plugin-ui.md#declaration).
		return nil, fmt.Errorf("plugin %s draws its surface from a spec, and a modal is a view", plugin)
	}
	checked, err := checkTabParams(known, value.Params)
	if err != nil {
		return nil, err
	}
	card, err := s.layoutCard(value.Card)
	if err != nil {
		return nil, err
	}
	want, err := jsonValue(checked)
	if err != nil {
		return nil, err
	}
	for _, entry := range s.modals {
		have, err := jsonValue(entry.params)
		if err != nil {
			return nil, err
		}
		if entry.plugin == plugin && reflect.DeepEqual(have, want) {
			return map[string]any{"card": nil, "tab": entry.id}, nil
		}
	}
	s.modalCount++
	// Two windows may show a modal of one plugin at once, and the host keys a surface across the windows, so the id names the window.
	id := "dialog/" + s.options.Name + "/" + plugin + "/" + modalName + "-" + strconv.Itoa(s.modalCount)
	place := modalPlace{Card: card, Side: value.Side, Neighbour: value.Neighbour != nil && *value.Neighbour}
	s.modals = append(s.modals, &modalEntry{id: id, plugin: plugin, params: checked, place: place, opener: openerOf(caller)})
	if s.modalsOpened == nil {
		s.modalsOpened = map[string]bool{}
	}
	s.modalsOpened[id] = true
	s.showModal()
	s.options.Invalidate()
	return map[string]any{"card": nil, "tab": id}, nil
}

// showModal shows the first waiting modal as the dialog of the window while the window shows no dialog and no modal of the workbench.
func (s *Shell) showModal() {
	if s.dialog != nil || s.modalName() != nil || len(s.modals) == 0 {
		return
	}
	entry := s.modals[0]
	unit := s.units[entry.plugin]
	if unit == nil {
		return
	}
	params := entry.params
	if len(params) == 0 {
		params = json.RawMessage("null")
	}
	s.dialog = &dialogSurface{plugin: entry.plugin, name: modalName, modal: entry, surface: &heldSurface{
		tab:         layout.Tab{ID: entry.id, Plugin: entry.plugin, Rest: map[string]json.RawMessage{"params": params}},
		composition: unit.Composition, dialog: &dialogStart{Name: modalName, Opener: entry.opener},
	}}
	s.errors.Hide(dialogErrorPlace(entry.plugin, modalName))
	s.options.Invalidate()
}

// endModal ends the modal entry, shown or waiting, and shows the next one. Its tab files end with its tab state, or move to the tab filesTo
// that core.modal.place made of it, which starts with that state (docs/spec/native-surfaces.md#data-files).
func (s *Shell) endModal(entry *modalEntry, filesTo string) {
	s.forgetModalState(entry)
	s.endModalFiles(entry, filesTo)
	if s.dialog != nil && s.dialog.modal == entry {
		s.endDialog(s.dialog)
		return
	}
	s.modals = slices.DeleteFunc(s.modals, func(item *modalEntry) bool { return item == entry })
	s.options.Invalidate()
}

// endModalFiles removes the tab files of the modal entry, or moves them to the tab filesTo; the removal and the move change nothing for a
// modal without a folder.
func (s *Shell) endModalFiles(entry *modalEntry, filesTo string) {
	if s.tabs == nil || s.tabs.files == nil {
		return
	}
	failed := func(err error) {
		if err != nil {
			s.fail(fmt.Errorf("tab files of %s: %w", entry.id, err))
		}
	}
	if filesTo == "" {
		s.tabs.files.Ended(entry.id, failed)
		return
	}
	s.tabs.files.Move(entry.id, filesTo, failed)
}

// forgetModalState removes the tab state of the modal entry from the tab state store, which ends with the modal.
func (s *Shell) forgetModalState(entry *modalEntry) {
	if s.tabs == nil || s.tabs.states == nil {
		return
	}
	if _, found := s.tabs.states.Entry(entry.id); found {
		s.tabs.states.Remove([]string{entry.id}, func() {})
	}
}

// modalsStatus returns the value of core.modals: the shown modal first, then the waiting ones in their order.
func (s *Shell) modalsStatus() any {
	list := make([]modalStatusEntry, 0, len(s.modals))
	for _, entry := range s.modals {
		params := entry.params
		if len(params) == 0 {
			params = json.RawMessage("null")
		}
		list = append(list, modalStatusEntry{Tab: entry.id, Plugin: entry.plugin, Params: params, Title: entry.title, Place: entry.place,
			Opener: entry.opener, Shown: s.dialog != nil && s.dialog.modal == entry})
	}
	// The shown modal is the first waiting one, so the order of the opens is the order of the list.
	return list
}

type modalPlaceParam struct {
	Tab  string  `json:"tab"`
	Card *string `json:"card"`
	Side *string `json:"side"`
}

// noModal is the refusal of a tab that is no modal of the window.
func (s *Shell) noModal(tab string) error {
	return fmt.Errorf("tab %s is no modal of window %s", tab, s.options.Name)
}

// placeModal serves core.modal.place: the modal becomes a tab of its plugin with its params at its place, or in card, or with a side in
// the neighbour of card toward the side, which a split of card makes when there is none. The new tab starts with the last tab state of
// the view of the modal, and the modal ends. A refusal of the layout leaves the modal.
func (s *Shell) placeModal(value modalPlaceParam) (map[string]string, error) {
	entry := s.modalOf(value.Tab)
	if entry == nil {
		return nil, s.noModal(value.Tab)
	}
	if value.Side != nil && !splitSide(*value.Side) {
		return nil, fmt.Errorf("unknown side %s; use left, right, top or bottom", *value.Side)
	}
	cardID, side := entry.place.Card, entry.place.Side
	if value.Card != nil {
		cardID, side = *value.Card, value.Side
	}
	card, err := s.layoutCard(cardID)
	if err != nil {
		return nil, err
	}
	if err := s.layoutChangeable(card); err != nil {
		return nil, err
	}
	known, err := s.knownPlugin(entry.plugin)
	if err != nil {
		return nil, err
	}
	// Without a side the tab joins the card, and with a side the neighbour toward it, which a split makes when there is none.
	target := card
	if side != nil {
		target = s.neighbour(card, *side)
	}
	var placed map[string]string
	if target != "" {
		tab, err := s.addTab(target, entry.plugin, entry.params)
		if err != nil {
			return nil, err
		}
		placed = map[string]string{"card": target, "tab": tab}
	} else if placed, err = s.splitTab(card, *side, known, entry.params); err != nil {
		return nil, err
	}
	// The new tab starts with the state that the view of the modal wrote last under the surface id of the modal.
	if s.tabs != nil && s.tabs.states != nil {
		if stored, found := s.tabs.states.Entry(entry.id); found && len(stored.State) > 0 {
			s.tabs.states.Write(placed["tab"], stored.State)
		}
	}
	s.endModal(entry, placed["tab"])
	return placed, nil
}

// closeModal serves core.modal.close: it ends the modal, shown or waiting, and a modal that already ended answers closed as well.
func (s *Shell) closeModal(value tabParam) (any, error) {
	if entry := s.modalOf(value.Tab); entry != nil {
		s.endModal(entry, "")
		return closed(true), nil
	}
	if s.modalsOpened[value.Tab] {
		return closed(true), nil
	}
	return nil, s.noModal(value.Tab)
}

// errModalTabState hands a call tab.state.* of a modal view to the path of a tab view.
var errModalTabState = errors.New("tab state of a modal")

// registerModals registers the commands and the status of the modals.
func (s *Shell) registerModals() {
	command(s, "core.modal.place", func(value modalPlaceParam) (any, error) {
		if err := s.requirePlane(); err != nil {
			return nil, err
		}
		return s.placeModal(value)
	})
	command(s, "core.modal.close", s.closeModal)
	s.registry.Status("core.modals", s.modalsStatus)
}

// runModalTabCall serves a call tab.* of the view of the shown modal entry as the call of a tab view: tab.title gives the title of its
// head, tab.state.read and tab.state.write are served as for a tab, under the surface id of the modal in the tab state store, tab.params
// is refused, because the params of a modal are those of its open, and the other reports change nothing.
func (s *Shell) runModalTabCall(call viewCallEvent, unit *installedUnit, entry *modalEntry, answer viewAnswer) error {
	switch call.Command {
	case "tab.params":
		return fmt.Errorf("view call %s is served to a tab only", call.Command)
	case "tab.title":
		var title string
		if err := json.Unmarshal(call.Params, &title); err != nil {
			return fmt.Errorf("view call %s requires a string", call.Command)
		}
		if entry.title == nil || *entry.title != title {
			entry.title = &title
			s.options.Invalidate()
		}
	case "tab.state.read", "tab.state.write":
		// The tab state of a modal is the state of a tab under the surface id of the modal (docs/spec/plugins.md#presentations).
		return errModalTabState
	}
	answer(nil, nil)
	return nil
}

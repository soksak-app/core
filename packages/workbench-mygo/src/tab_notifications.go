package workbench

import (
	"encoding/json"
	"fmt"
	"maps"
	"slices"
)

// The system notices of the tabs (docs/spec/plugins.md#tab-reports), as packages/workbench/tab-reports.js and
// packages/workbench/system-notifications.js hold them. A tab notice is a notice of the card of its tab, which the notice center
// holds; a notice with system true is also kept under its tab for a notification of the operating system while the tab is not
// visible, and showing the tab or a later notice of the tab removes it.

// systemNotices is the state of the notification center for a window.
type systemNotices struct {
	// kept holds the body of the system notice of each tab that is not visible; posted holds the body of each notice sent to the
	// center, and accepted the tabs whose notice it accepted.
	kept          map[string]string
	posted        map[string]string
	accepted      []string
	authorization string
	failure       *string
}

func newSystemNotices() *systemNotices {
	return &systemNotices{kept: map[string]string{}, posted: map[string]string{}, accepted: []string{}, authorization: "notDetermined"}
}

// notificationStatus is the status core.notifications.
type notificationStatus struct {
	Authorization string   `json:"authorization"`
	Error         *string  `json:"error"`
	Posted        []string `json:"posted"`
}

// tabNotify gives the card of the tab a notice with the fields of tab.notify and returns its id, as core.notices.add gives the
// card a notice with the tab as its source. A system notice is kept under the tab while the tab is not visible, and a later notice of
// the tab replaces it (docs/spec/plugins.md#tab-reports).
func (s *Shell) tabNotify(tab, plugin string, raw json.RawMessage) (any, error) {
	object, err := plainObject(raw, noticeFieldNames, "a notice")
	if err != nil {
		return nil, err
	}
	fields, err := checkNoticeFields(object)
	if err != nil {
		return nil, err
	}
	card := s.cardOfTab(tab)
	if card == "" {
		return nil, fmt.Errorf("no tab %s", tab)
	}
	id, err := s.addNotice(fields, NoticeSource{Kind: "card", Card: card, Tab: tab, Label: s.notificationTitle(tab), Plugin: plugin})
	if err != nil {
		return nil, err
	}
	switch {
	case fields.System != nil && *fields.System && !s.noticeVisible(tab):
		s.notices.kept[tab] = noticeBody(fields)
	default:
		delete(s.notices.kept, tab)
	}
	s.syncNotices()
	return id, nil
}

// deniedLine is the last line of the tooltip of a tab whose system notice the window keeps, and of the tab list button of its card,
// while the permission of the notification center is denied (docs/spec/plugins.md#tab-reports).
const deniedLine = "System notifications are turned off for this application."

// tabTip returns the tooltip of the tab with the name: the name, and the denied line after it while the permission is denied and the
// window keeps a system notice of the tab.
func (s *Shell) tabTip(tab, name string) string {
	return s.deniedTip(name, []string{tab})
}

// tabListTip returns the tooltip of the tab list button with the label of a card with the tabs: the label, and the denied line after it
// while the permission is denied and the window keeps a system notice of one of the tabs.
func (s *Shell) tabListTip(tabs []string, label string) string {
	return s.deniedTip(label, tabs)
}

// deniedTip returns text, with the denied line after it while the permission is denied and the window keeps a system notice of one of
// the tabs.
func (s *Shell) deniedTip(text string, tabs []string) string {
	if s.notices.authorization != "denied" {
		return text
	}
	for _, tab := range tabs {
		if _, kept := s.notices.kept[tab]; kept {
			return text + "\n" + deniedLine
		}
	}
	return text
}

// pageNotify gives the plugin of a view a notice with the fields of page.notify and returns its id, as core.notices.add {plugin} does
// (docs/spec/notifications.md#plugin-notices).
func (s *Shell) pageNotify(plugin string, raw json.RawMessage) (any, error) {
	object, err := plainObject(raw, noticeFieldNames, "a notice")
	if err != nil {
		return nil, err
	}
	if object["plugin"], err = json.Marshal(plugin); err != nil {
		return nil, err
	}
	params, err := json.Marshal(object)
	if err != nil {
		return nil, err
	}
	return s.noticeAdd(params)
}

// noticeBody is the body of the system notification of a notice: its text, or its title when it has no text. The host refuses a line
// break in a body, so the title and the text are not joined (docs/spec/plugins.md#tab-reports).
func noticeBody(fields noticeFields) string {
	if fields.Text != "" {
		return fields.Text
	}
	return fields.Title
}

// keepPluginNotice keeps the system notice of a plugin under its id while no surface of the plugin is visible, and removes the kept
// one for any other notice of the plugin (docs/spec/notifications.md#plugin-notices).
func (s *Shell) keepPluginNotice(plugin string, fields noticeFields) {
	if fields.System != nil && *fields.System && !s.noticeVisible(plugin) {
		s.notices.kept[plugin] = noticeBody(fields)
	} else {
		delete(s.notices.kept, plugin)
	}
	s.syncNotices()
}

// noticeVisible tells whether the key of a kept notice is visible: a tab that is the active tab of the focused card, or a plugin whose
// surface that tab is.
func (s *Shell) noticeVisible(key string) bool {
	if s.plane == nil || s.focused == "" {
		return false
	}
	data, err := s.cardData(s.focused)
	if err != nil || data == nil {
		return false
	}
	active := data.ActiveTab()
	return active != nil && (active.ID == key || active.Plugin == key)
}

// clearVisibleNotices removes the system notice of each tab, or plugin, that a frame showed.
func (s *Shell) clearVisibleNotices() {
	removed := false
	for _, tab := range slices.Sorted(maps.Keys(s.notices.kept)) {
		if s.noticeVisible(tab) {
			delete(s.notices.kept, tab)
			removed = true
		}
	}
	if removed {
		s.syncNotices()
		s.options.Invalidate()
	}
}

// notificationTitle returns the title of the notification of a kept notice: the name of its tab, or the name of its plugin for a
// notice kept under a plugin (docs/spec/notifications.md#plugin-notices).
func (s *Shell) notificationTitle(key string) string {
	if held := s.surfaces.held[key]; held != nil {
		return s.tabName(held.tab)
	}
	if plugin := s.loadedPlugin(key); plugin != nil {
		return plugin.Name
	}
	return key
}

// syncNotices posts each new or changed kept system notice and removes each one that left.
func (s *Shell) syncNotices() {
	notices := s.notices
	for _, tab := range slices.Sorted(maps.Keys(notices.kept)) {
		body := notices.kept[tab]
		if notices.posted[tab] == body {
			continue
		}
		notices.posted[tab] = body
		request := map[string]string{"surface": tab, "title": s.notificationTitle(tab), "body": body}
		s.calls.Call("notify", request, s.noticeFailed("post"))
	}
	for _, tab := range slices.Sorted(maps.Keys(notices.posted)) {
		if _, kept := notices.kept[tab]; kept {
			continue
		}
		delete(notices.posted, tab)
		notices.accepted = slices.DeleteFunc(notices.accepted, func(id string) bool { return id == tab })
		s.calls.Call("notificationRemove", map[string]string{"surface": tab}, s.noticeFailed("remove"))
	}
}

// noticeFailed returns the answer of a call of the notification center, which names a failure in core.notifications.
func (s *Shell) noticeFailed(operation string) func(any, error) {
	return func(_ any, err error) {
		if err != nil {
			reason := operation + ": " + err.Error()
			s.notices.failure = &reason
			s.options.Invalidate()
		}
	}
}

// noticeState reads the state of the notification center, in the first call and in the event notification-state.
func (s *Shell) noticeState(value any) {
	state, err := decode[struct {
		Authorization string  `json:"authorization"`
		Error         *string `json:"error"`
	}](value)
	if err != nil {
		s.noticeFailed("state")(nil, err)
		return
	}
	s.notices.authorization, s.notices.failure = state.Authorization, state.Error
	s.options.Invalidate()
}

// noticeEvent handles an event of the notification center and tells whether it was one.
func (s *Shell) noticeEvent(name string, data []any) bool {
	if name != "notification-state" && name != "notification-posted" && name != "notification-activated" {
		return false
	}
	if len(data) != 1 {
		s.noticeFailed(name)(nil, fmt.Errorf("the event carries %d values, want one", len(data)))
		return true
	}
	if name == "notification-state" {
		s.noticeState(data[0])
		return true
	}
	event, err := decode[surfaceEvent](data[0])
	if err != nil {
		s.noticeFailed(name)(nil, err)
		return true
	}
	if name == "notification-activated" {
		// No tab holds the notification of a plugin, so its activation selects none (docs/spec/notifications.md#plugin-notices).
		if s.cardOfTab(event.Surface) == "" {
			return true
		}
		params, err := json.Marshal(tabParam{event.Surface})
		if err != nil {
			s.noticeFailed("activate")(nil, err)
			return true
		}
		s.registry.RunLater("core.tab.select", params, s.noticeFailed("activate"))
		return true
	}
	if _, posted := s.notices.posted[event.Surface]; posted && !slices.Contains(s.notices.accepted, event.Surface) {
		s.notices.accepted = append(s.notices.accepted, event.Surface)
		s.options.Invalidate()
	}
	return true
}

// startNotices reads the state of the notification center and declares core.notifications.
func (s *Shell) startNotices(done func()) {
	s.calls.Call("notificationState", nil, func(value any, err error) {
		defer done()
		if err != nil {
			s.noticeFailed("state")(nil, err)
			return
		}
		s.noticeState(value)
	})
}

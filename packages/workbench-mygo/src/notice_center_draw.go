package workbench

import (
	"fmt"

	"github.com/egoist/mygo/ui"

	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// The texts of the notice center are those of packages/workbench/notice-view.js (docs/spec/notifications.md#notice-center).
var noticeGroupLabel = map[string]string{"progress": "진행 중", "today": "오늘", "yesterday": "어제"}

var noticeFilterLabel = map[string]string{"all": "전체", "problems": "오류·경고", "progress": "진행 중"}

const noticeFootText = "오류는 지울 때까지, 나머지는 7일 동안 남는다"

// centerEntries returns the entries in center order, newest first, after the expired ones are dropped.
func (e *ShownErrors) centerEntries() []*errorToast {
	e.ExpireNotices()
	list := make([]*errorToast, 0, len(e.toasts))
	for i := len(e.toasts) - 1; i >= 0; i-- {
		list = append(list, e.toasts[i])
	}
	return list
}

// noticeMatches reports whether an entry is shown under filter: all, problems (warning and error) or progress.
func noticeMatches(toast *errorToast, filter string) bool {
	switch filter {
	case "problems":
		return toast.kind == "warning" || toast.kind == "error"
	case "progress":
		return toast.kind == "progress"
	}
	return true
}

// drawNoticeCenter draws the notice center below the title bar when it is open: a popover under the bell, or a drawer on the right
// of the window, as the setting noticeCenterStyle chooses.
func (s *Shell) drawNoticeCenter(c *ui.Context, width, height float32) {
	if !s.errors.noticeOpen {
		return
	}
	top := s.chromeHeight()
	body := max(0, height-top)
	entries := s.errors.centerEntries()
	counts := map[string]int{}
	var shown []*errorToast
	for _, toast := range entries {
		for _, filter := range noticeFilters {
			if noticeMatches(toast, filter) {
				counts[filter]++
			}
		}
		if noticeMatches(toast, s.errors.noticeFilter) {
			shown = append(shown, toast)
		}
	}
	noticePanel(c, s, s.noticeCenterStyle() == "drawer", top, body, func() {
		noticeScroll(c, s, func() {
			s.drawNoticeHead(c)
			s.drawNoticeFilters(c, counts)
			s.drawNoticeGroups(c, shown)
			s.drawNoticeFoot(c)
		})
	})
	s.errors.revealShown = false
}

// noticeCenterStyle is the setting noticeCenterStyle: popover or drawer.
func (s *Shell) noticeCenterStyle() string {
	if value, ok := s.settings.Value("noticeCenterStyle").(string); ok && value != "" {
		return value
	}
	return "popover"
}

// drawNoticeHead draws the title Notifications, the core.notices.read-all button, the settings button core.notices.settings and the close control core.notices.close.
func (s *Shell) drawNoticeHead(c *ui.Context) {
	// The head is noticeHead of the spec; the space after the title moves the buttons to its end.
	s.noticeHead(c, func() {
		s.noticeHeading(c, "", "알림")
		noticeSpacer(c)
		// The read-all and close buttons are noticeHeadButton of the spec and the gear is noticeSettingsButton.
		// read-all is disabled while no notice is unread, as the design states (disabled:!unread).
		// silent: the read-all control enables on the unread count alone; the problem flag is read by the bell and the notice status.
		unread, _ := s.errors.UnreadNotices()
		s.noticeHeadButton(c, "core.notices.read-all", "core.notices.read-all", "모두 읽음으로", "notice-read", nil, unread == 0)
		s.noticeSettingsButton(c, "core.notices.settings", "core.settings-tab.nav", "알림 설정", "settings", map[string]any{"page": "behavior", "group": "notices"})
		s.noticeHeadButton(c, "core.notices.toggle", "core.notices.toggle", "알림 센터 닫기", "close", nil, false)
	}).FillWidth()
}

// drawNoticeFilters draws the filter segment with the count of each filter; the selected filter is marked.
func (s *Shell) drawNoticeFilters(c *ui.Context, counts map[string]int) {
	// The filters form a radio group, and the switch Quiet stands at the right end of the row (docs/spec/notifications.md#notice-center).
	// The row is noticeFilters of the spec; the filters are noticeFilterGroup, a radio group whose arrows, Home and End move and choose,
	// and each radio runs core.notices.filter with its filter.
	options := make([]RadioChoice, 0, len(noticeFilters))
	for _, filter := range noticeFilters {
		options = append(options, RadioChoice{Value: filter, Text: fmt.Sprintf("%s %d", noticeFilterLabel[filter], counts[filter])})
	}
	now := s.errors.noticeFilter
	s.noticeFilters(c, func() {
		s.noticeFilterGroup(c, "core.notices.filters", "core.notices.filter", "거르기", "", options, &now, "core.notices.filter", func(value string) map[string]any {
			return map[string]any{"filter": value}
		})
		noticeSpacer(c)
		// The switch core.notices.quiet runs core.settings.set with the patch of quietToasts.
		// silent: the settings store checks that quietToasts is a boolean, as a switch of the declaration.
		quiet, _ := s.settings.Value("quietToasts").(bool)
		// The switch is the shared Toggle of the component set after its label, which names it (.set-toggle).
		s.noticeQuietLabel(c, "", "조용히")
		quietButton := s.binder.Press(c, "core.notices.quiet", "core.settings.set", "", s.appliedPatch("quietToasts", !quiet)).Role(ui.RoleSwitch).
			Label("조용히")
		s.toggleLook(c, quietButton, quiet, s.readSettingsPane())
	}).FillWidth()
}

// drawNoticeGroups draws the groups in order: In progress first, then each day of the entries, each with its core.notices.clear button except In progress.
func (s *Shell) drawNoticeGroups(c *ui.Context, shown []*errorToast) {
	var order []string
	groups := map[string][]*errorToast{}
	for _, toast := range shown {
		group := s.errors.noticeGroup(toast)
		if _, seen := groups[group]; !seen && group != "progress" {
			order = append(order, group)
		}
		groups[group] = append(groups[group], toast)
	}
	if len(groups["progress"]) > 0 {
		order = append([]string{"progress"}, order...)
	}
	for _, group := range order {
		// The group is noticeGroup of the spec, a column of its label and its entries.
		s.noticeGroup(c, func() {
			// The label row is noticeGroupLabel of the spec, which holds the name and the clear button at its two ends.
			s.noticeGroupLabel(c, func() {
				s.noticeGroupName(c, "", groupLabel(group))
				if group != "progress" {
					// The button 지우기 is noticeClearButton of the spec, which runs core.notices.clear of its group.
					s.noticeClearButton(c, "core.notices.clear", "core.notices.clear", "지우기", group, map[string]any{"group": group})
				}
			}).FillWidth()
			for _, toast := range groups[group] {
				s.drawNoticeEntry(c, toast)
			}
		}).FillWidth()
	}
	if len(order) == 0 {
		// The empty state of the list: the bell and the text of the filter.
		text := "알림이 없다"
		if s.errors.noticeFilter != "all" {
			text = "해당하는 알림이 없다"
		}
		// The empty state is noticeEmpty of the spec: the mark noticeEmptyMark of the bell above the text of the filter.
		s.noticeEmpty(c, func() {
			s.noticeEmptyMark(c, "bell")
			s.noticeEmptyText(c, "", text)
		}).FillWidth()
	}
}

// groupLabel is the label of a group: In progress, Today or Yesterday, or the day itself.
func groupLabel(group string) string {
	if label, ok := noticeGroupLabel[group]; ok {
		return label
	}
	return group
}

// drawNoticeEntry draws one entry: its icon, title with count, text, progress, source chip, time, actions and the unread dot. A press
// reads the entry, and a press on a card entry also focuses its card.
func (s *Shell) drawNoticeEntry(c *ui.Context, toast *errorToast) {
	m := s.metrics
	steps := []PressStep{{Command: "core.notices.read", Params: map[string]any{"id": toast.id}}}
	if toast.source.Kind == "card" {
		steps = append(steps, PressStep{Command: "core.card.focus", Params: map[string]any{"card": toast.source.Card}})
	}
	shown := toast.id == s.errors.shownNotice
	// The ring is a sibling of the press target, not a child of it: an element that holds an image hides the image from the element tree
	// (a leaf role), so the ring of a progress notice is drawn over the entry as a pass-through element with its own name.
	noticeEntryBox(c, func() {
		entry := s.binder.PressAll(c, "core.notices.entry", toast.id, steps...)
		if shown && s.errors.revealShown {
			entry.ScrollIntoView()
		}
		noticeEntry(c, s, entry, shown, func() {
			// The room of the icon, which stands over the entry as its sibling (see the holder above).
			noticeIconRoom(c, s)
			// The body is noticeEntryBody of the spec, a column in the free width of the entry.
			s.noticeEntryBody(c, func() {
				s.noticeEntryTitle(c, "", displayTitle(toast))
				if toast.text != "" {
					s.noticeEntryText(c, "", toast.text)
				}
				if toast.kind == "progress" {
					s.drawNoticeProgress(c, toast)
				}
				// The source chip stands in the row noticeMeta and the actions in the row noticeEntryActions of the spec.
				s.noticeMeta(c, func() {
					s.noticeSource(c, "", sourceChip(toast.source))
				}).FillWidth()
				if len(toast.actions) > 0 {
					s.noticeEntryActions(c, func() {
						for _, action := range toast.actions {
							if !s.binder.Declares(action.Command) {
								continue
							}
							// The action is toastAction of the spec, the action of a toast.
							s.toastAction(c, "core.notices.action", action.Command, action.Label, toast.id, action.Params)
						}
					}).FillWidth()
				}
			})
			// The side column holds the time and, while the notice shows as a toast or on a status line, the close control of the
			// entry, because core.notices.close closes only a shown notice; a progress entry has none.
			s.noticeSide(c, func() {
				s.noticeTime(c, "", toast.at.Local().Format("15:04"))
				if toast.kind != "progress" && !toast.closed {
					// The close control is noticeRemove of the spec, which runs core.notices.close of the entry.
					s.noticeRemove(c, "core.notices.close", "core.notices.close", displayTitle(toast)+" 지우기", "close", toast.id, map[string]any{"id": toast.id})
				}
			})
		})
		// The ring of a progress entry carries its element name, which the check of the turning ring samples (core.notices.ring).
		iconContext := c
		if toast.kind == "progress" {
			iconContext = s.binder.Name(c, "core.notices.ring", toast.id)
		}
		// The mark is noticeEntryMark of the spec in the tone of the kind, turning while the entry is in progress.
		ring := s.noticeEntryMark(iconContext, s.toastMarkIcon(toast.kind), toast.kind, toast.kind == "progress")
		// An icon is an image of the element tree only with a label, so the ring of a progress entry is labeled with its group.
		if toast.kind == "progress" {
			ring = ring.Role(ui.RoleImage).Label(groupLabel(toast.kind))
		}
		ring.Absolute().Left(m.noticeItemPad[3]).Top(m.noticeItemPad[0]).PassThrough()
	})
	if !toast.read {
		// The spec has no field of a place yet, so the entry places its unread dot by hand.
		s.noticeUnreadDot(c, toast.kind).Absolute().Left(m.noticeDotLeft).Top(m.noticeDotTop)
	}
}

// sourceChip is the chip of an entry's source: the tab label of a card, the plugin, Settings or soksak (packages/workbench/notice-view.js).
func sourceChip(source NoticeSource) string {
	switch source.Kind {
	case "card":
		return source.Label
	case "plugin":
		return source.Plugin
	case "settings":
		return "설정"
	}
	return "soksak"
}

// drawNoticeProgress draws the bar of a progress entry; a progress that is not known yet draws an empty bar.
func (s *Shell) drawNoticeProgress(c *ui.Context, toast *errorToast) {
	s.noticeProgressBar(c, toast.progress)
}

// drawNoticeFoot draws the rule of the lifetime of the entries and the core.notices.clear-all button.
func (s *Shell) drawNoticeFoot(c *ui.Context) {
	// The foot is noticeFoot of the spec, which holds its text and the clear-all button at its two ends under a rule.
	s.noticeFoot(c, func() {
		s.noticeFootText(c, "", noticeFootText)
		// The button 모두 지우기 is noticeClearAllButton of the spec, which runs core.notices.clear-all.
		s.noticeClearAllButton(c, "core.notices.clear-all", "core.notices.clear-all", "모두 지우기", nil)
	}).FillWidth()
}

// cardNotice returns the newest unclosed notice of card, which the card status line shows, or nil when the card has none.
func (e *ShownErrors) cardNotice(card string) *errorToast {
	e.ExpireNotices()
	for i := len(e.toasts) - 1; i >= 0; i-- {
		if toast := e.toasts[i]; !toast.closed && toast.source.Kind == "card" && toast.source.Card == card {
			return toast
		}
	}
	return nil
}

// sidebarNotice returns the newest unclosed notice of a sidebar, which its status line shows, or nil when the sidebar has none
// (docs/spec/notifications.md#sidebar-notice).
func (e *ShownErrors) sidebarNotice(sidebar string) *errorToast {
	e.ExpireNotices()
	for i := len(e.toasts) - 1; i >= 0; i-- {
		if toast := e.toasts[i]; !toast.closed && toast.source.Kind == "sidebar" && toast.source.Sidebar == sidebar {
			return toast
		}
	}
	return nil
}

// noticeGlyphName is the key of the declared icon of a notice kind. The kinds are a closed set, so a kind without a declared icon is an error.
func noticeGlyphName[Icon any](kind string, icons map[string]Icon) (string, error) {
	name := "notice-" + kind
	if _, ok := icons[name]; !ok {
		return "", fmt.Errorf("no icon for notice kind %s", kind)
	}
	return name, nil
}

// noticeTurns reports whether the icon of a notice kind turns: only the progress ring turns, and only while the desktop allows motion.
func noticeTurns(kind string, reduceMotion bool) bool {
	return kind == "progress" && !reduceMotion
}

// effectiveReduceMotion returns the reduced motion of the application: the override when one is set, else the platform value.
func effectiveReduceMotion(override *bool, platform bool) bool {
	if override != nil {
		return *override
	}
	return platform
}

// reduceMotionOverride returns the override of the window, or nil when the application gives none.
func (s *Shell) reduceMotionOverride() *bool {
	if s.options.ReduceMotion == nil {
		return nil
	}
	return s.options.ReduceMotion()
}

// drawCardNotice draws the status line of card for its notice toast, which reads `● <title> · <text> · [<action>] · ×`: the mark of its
// kind, the tab name when the notice comes from another tab with the title, the text, the first action and the close control, with a middot
// between two parts (docs/spec/notifications.md#card-status-line). The parts are noticeCard* of the spec.
func (s *Shell) drawCardNotice(c *ui.Context, card string, data *layout.CardData, toast *errorToast) {
	title := toast.title
	if active := data.ActiveTab(); active != nil && toast.source.Tab != "" && toast.source.Tab != active.ID {
		for _, tab := range data.Tabs {
			if tab.ID == toast.source.Tab {
				title = s.tabName(tab) + " · " + title
			}
		}
	}
	s.drawNoticeLine(c, card, title, toast)
}

// sidebarNoticeLine draws the notice of a sidebar in its status line as the status line of a card notice, keyed by the sidebar
// (docs/spec/notifications.md#sidebar-notice).
func (s *Shell) sidebarNoticeLine(c *ui.Context, sidebar string, notice *errorToast) {
	s.drawNoticeLine(c, sidebar, notice.title, notice)
}

// drawNoticeLine draws the line of toast keyed by key with its title: noticeCardLine of the spec with its noticeCard parts.
func (s *Shell) drawNoticeLine(c *ui.Context, key, title string, toast *errorToast) {
	label := title
	if toast.text != "" {
		label += " · " + toast.text
	}
	// The line is noticeCardLine of the spec, keyed by the card: the light tone of a warning or an error, the role alert for an error.
	s.noticeCardLine(c, "core.card.notice", key, label, toast.kind, func() {
		s.noticeCardMark(c, s.toastMarkIcon(toast.kind), toast.kind, toast.kind == "progress")
		var parts []func()
		parts = append(parts, func() { s.noticeCardTitle(c, "", title) })
		if toast.text != "" {
			parts = append(parts, func() { s.noticeCardText(c, "", toast.text) })
		}
		if len(toast.actions) > 0 && s.binder.Declares(toast.actions[0].Command) {
			action := toast.actions[0]
			parts = append(parts, func() {
				s.noticeCardAction(c, "core.notices.action", action.Command, "["+action.Label+"]", toast.id, action.Params)
			})
		}
		parts = append(parts, func() {
			s.noticeCardClose(c, "core.notices.close", "core.notices.close", "닫기", "close", toast.id, map[string]any{"id": toast.id})
		})
		for at, part := range parts {
			if at > 0 {
				s.noticeCardSeparator(c, "", "·")
			}
			part()
		}
	})
}

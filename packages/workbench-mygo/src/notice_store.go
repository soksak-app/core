package workbench

import (
	"encoding/json"
	"fmt"
	"regexp"
	"slices"
	"time"
)

// The notice store of the workbench: one list of records for the toasts, the status lines and the entries of the notice center
// (docs/spec/notifications.md#notice-center). A record is shown while it is not closed; a closed record stays an entry until it is
// cleared, expires or its origin is withdrawn.

// noticeCenterAge is how long an entry other than an error or a progress notice stays (docs/spec/notifications.md#notice-center).
const noticeCenterAge = 7 * 24 * time.Hour

// noticeTimeoutMs is the time that a success or info toast stays shown (TOAST_MS of packages/workbench/notices.js).
const noticeTimeoutMs = 4000

// lineTimeoutMs is the time that a success or info notice stays on the status line of its card (LINE_MS of
// packages/workbench/notices.js, docs/spec/notifications.md#places).
const lineTimeoutMs = 6000

// onLine reports whether a notice of source shows on a status line: a notice of a card or of a sidebar.
func onLine(source NoticeSource) bool {
	return source.Kind == "card" || source.Kind == "sidebar"
}

// CardFocused marks the notices of card read, as focusing the card does (docs/spec/notifications.md#places).
func (e *ShownErrors) CardFocused(card string) {
	for _, toast := range e.toasts {
		if toast.source.Kind == "card" && toast.source.Card == card {
			toast.read = true
		}
	}
}

// shownToasts returns the records that are shown, oldest first.
func (e *ShownErrors) shownToasts() []*errorToast {
	return slices.DeleteFunc(slices.Clone(e.toasts), func(toast *errorToast) bool { return toast.closed || toast.quiet })
}

// recordOf returns the record with id, closed or not, or nil.
func (e *ShownErrors) recordOf(id string) *errorToast {
	at := slices.IndexFunc(e.toasts, func(toast *errorToast) bool { return toast.id == id })
	if at == -1 {
		return nil
	}
	return e.toasts[at]
}

// digitRuns matches each run of the digits 0 to 9 of a title, which the key of a notice takes as one run.
var digitRuns = regexp.MustCompile(`[0-9]+`)

// noticeKey is the key of a notice: its kind, its title with each run of digits as one run, and its card or sidebar. The occurrences of
// one key are one entry, so a number that changes between occurrences makes no other entry (docs/spec/notifications.md#notices).
func noticeKey(kind, title string, source NoticeSource) string {
	return kind + "\x00" + digitRuns.ReplaceAllString(title, "0") + "\x00" + noticeCardOf(source)
}

// entryOf returns the index of the entry of key, shown or not, or -1; a progress notice is the entry of no key.
func (e *ShownErrors) entryOf(key string) int {
	return slices.IndexFunc(e.toasts, func(toast *errorToast) bool {
		return toast.kind != "progress" && noticeKey(toast.kind, toast.title, toast.source) == key
	})
}

// toNewest moves the record at index at to the end of the records, the newest, and returns it.
func (e *ShownErrors) toNewest(at int) *errorToast {
	toast := e.toasts[at]
	e.toasts = append(slices.Delete(e.toasts, at, at+1), toast)
	return toast
}

// reopen shows again a record that no longer shows, under a new id, so a control drawn for its earlier showing does not act on it.
func (e *ShownErrors) reopen(toast *errorToast) {
	e.seq++
	toast.id = fmt.Sprintf("notice-%d", e.seq)
	toast.closed = false
	toast.quiet = e.quietFor(toast.kind, toast.source)
}

// NoticeFields are the fields of a notice of the store, checked as tab.notify checks them (docs/spec/notifications.md#commands-and-statuses).
type NoticeFields = noticeFields

// NotifyFrom shows a notice of fields from source for origin: a shown notice of the same origin and key takes the new content and adds
// no count; a redraw of the same content changes no notice and leaves a closed occurrence closed; a new content of a closed occurrence merges into its
// entry as Notify does (docs/spec/notifications.md#notices).
func (e *ShownErrors) NotifyFrom(origin string, fields NoticeFields, source NoticeSource) string {
	if origin != "" && fields.Kind != "progress" {
		key := noticeKey(fields.Kind, fields.Title, source)
		for at, toast := range e.toasts {
			if toast.origin != origin {
				continue
			}
			if noticeKey(toast.kind, toast.title, toast.source) == key {
				// A show of the kind, title and text that the origin showed last is a redraw of its occurrence: it changes no notice,
				// shown or closed, so it neither moves the entry to the newest nor makes it unread (docs/spec/notifications.md#notices).
				if toast.title == fields.Title && toast.text == fields.Text {
					return toast.id
				}
				if !toast.closed {
					toast = e.toNewest(at)
					toast.title, toast.text, toast.source, toast.actions, toast.at, toast.read = fields.Title, fields.Text, source, actionsOf(fields), e.now(), false
					e.scheduleNotice(toast)
					e.logNotice(toast)
					return toast.id
				}
				break
			}
			toast.origin = ""
		}
	}
	id := e.Notify(fields, source)
	if origin != "" {
		e.recordOf(id).origin = origin
	}
	return id
}

// Notify shows a notice of fields from source and returns its id. The entry of the same key, shown or not, takes the occurrence: its
// count grows, its fields take the new values, it becomes unread and the newest, and an entry that no longer shows shows again under a
// new id. Progress notices never merge (docs/spec/notifications.md#notices).
func (e *ShownErrors) Notify(fields noticeFields, source NoticeSource) string {
	if fields.Kind != "progress" {
		if at := e.entryOf(noticeKey(fields.Kind, fields.Title, source)); at != -1 {
			toast := e.toNewest(at)
			if toast.closed {
				e.reopen(toast)
			}
			toast.count++
			toast.title, toast.text, toast.source, toast.actions, toast.at, toast.read = fields.Title, fields.Text, source, actionsOf(fields), e.now(), false
			e.scheduleNotice(toast)
			e.logNotice(toast)
			return toast.id
		}
	}
	e.seq++
	toast := &errorToast{id: fmt.Sprintf("notice-%d", e.seq), kind: fields.Kind, title: fields.Title, text: fields.Text, count: 1,
		origins: map[errorOrigin]struct{}{}, source: source, actions: actionsOf(fields), at: e.now()}
	toast.quiet = e.quietFor(fields.Kind, source)
	e.toasts = append(e.toasts, toast)
	e.scheduleNotice(toast)
	e.logNotice(toast)
	return toast.id
}

// logNotice writes the application log line of a notice that appeared or merged (docs/spec/notifications.md#notices), as the
// workbench of the page does: an error as `<where>: <text>` at the level error, and another kind as `notice <kind>: <where>: <title>`
// at the level info, the title with its count once the notice merged.
func (e *ShownErrors) logNotice(toast *errorToast) {
	where := noticeWhere(toast.source)
	if toast.kind == "error" {
		e.report(where + ": " + toast.text)
		return
	}
	if e.inform == nil {
		return
	}
	title := toast.title
	if toast.count > 1 {
		title = fmt.Sprintf("%s ×%d", toast.title, toast.count)
	}
	e.inform("notice " + toast.kind + ": " + where + ": " + title)
}

// noticeWhere names the source of a notice in its log line.
func noticeWhere(source NoticeSource) string {
	switch source.Kind {
	case "card":
		return "card " + source.Card
	case "sidebar":
		return "sidebar " + source.Sidebar
	case "plugin":
		return "plugin " + source.Plugin
	case "settings":
		return "settings"
	}
	return "workbench"
}

// noticeCardOf returns the card that a notice belongs to, or "" for an app notice. A card notice merges only within its card, and a sidebar
// notice only within its sidebar (docs/spec/notifications.md#notices).
func noticeCardOf(source NoticeSource) string {
	switch source.Kind {
	case "card":
		return source.Card
	case "sidebar":
		return "sidebar:" + source.Sidebar
	}
	return ""
}

// actionsOf returns the actions of a notice as a list, which is empty for a notice without an action.
func actionsOf(fields noticeFields) []NoticeAction {
	if fields.Action == nil {
		return []NoticeAction{}
	}
	return []NoticeAction{*fields.Action}
}

// scheduleNotice gives a shown record the deadline of its kind: a progress notice has none, a success or info notice has the fixed
// time of its toast, or of its status line for a notice of a card or a sidebar, and a warning or an error that shows as a toast follows
// the setting of the problem toasts, while one that shows only on its status line waits for the person
// (docs/spec/notifications.md#places).
func (e *ShownErrors) scheduleNotice(toast *errorToast) {
	toast.stopTimer()
	switch {
	case toast.kind == "progress":
		toast.timed = false
	case toast.kind == "success" || toast.kind == "info":
		span := int64(noticeTimeoutMs)
		if onLine(toast.source) {
			span = lineTimeoutMs
		}
		toast.full = span
		e.scheduleSpan(toast, span)
	case toast.quiet:
		toast.timed = false
	default:
		e.scheduleToast(toast)
	}
}

// ProgressNotice sets the progress of the progress notice id; progress is nil while the amount is unknown.
func (e *ShownErrors) ProgressNotice(id string, progress *float64) error {
	toast, err := e.progressRecord(id)
	if err != nil {
		return err
	}
	toast.progress = progress
	return nil
}

// progressRecord returns the progress record of id; the texts of the refusals are those of the web command.
func (e *ShownErrors) progressRecord(id string) (*errorToast, error) {
	toast := e.recordOf(id)
	if toast == nil {
		return nil, fmt.Errorf("notice %s is not an entry", id)
	}
	if toast.kind != "progress" {
		return nil, fmt.Errorf("notice %s is not a progress notice", id)
	}
	return toast, nil
}

// DoneNotice ends the progress notice id as kind, with title.
func (e *ShownErrors) DoneNotice(id, kind, title string) error {
	toast, err := e.progressRecord(id)
	if err != nil {
		return err
	}
	toast.kind, toast.title, toast.progress, toast.at = kind, title, nil, e.now()
	if !toast.closed {
		e.scheduleNotice(toast)
	}
	return nil
}

// ReadNotice marks the entry id read; an id that no entry has is refused.
func (e *ShownErrors) ReadNotice(id string) error {
	toast := e.recordOf(id)
	if toast == nil {
		return fmt.Errorf("notice %s is not an entry", id)
	}
	toast.read = true
	return nil
}

// ReadAllNotices marks every entry read.
func (e *ShownErrors) ReadAllNotices() {
	for _, toast := range e.toasts {
		toast.read = true
	}
}

// noticeGroup is the group of an entry in the center: progress, today, yesterday or its day (YYYY-MM-DD, local time).
func (e *ShownErrors) noticeGroup(toast *errorToast) string {
	if toast.kind == "progress" {
		return "progress"
	}
	now := e.now()
	switch toast.at.Format("2006-01-02") {
	case now.Format("2006-01-02"):
		return "today"
	case now.AddDate(0, 0, -1).Format("2006-01-02"):
		return "yesterday"
	}
	return toast.at.Format("2006-01-02")
}

// ClearNoticeGroup removes the entries of group, which is today, yesterday or a day (YYYY-MM-DD); progress entries are not in a clearable group.
func (e *ShownErrors) ClearNoticeGroup(group string) error {
	if group != "today" && group != "yesterday" && !isDay(group) {
		return fmt.Errorf("group %s is not today, yesterday or a day", group)
	}
	e.removeWhere(func(toast *errorToast) bool { return toast.kind != "progress" && e.noticeGroup(toast) == group })
	return nil
}

// isDay reports whether s is a day in the form YYYY-MM-DD.
func isDay(s string) bool {
	_, err := time.Parse("2006-01-02", s)
	return err == nil && len(s) == len("2006-01-02")
}

// ClearAllNotices removes every entry except the progress entries, which end with their work.
func (e *ShownErrors) ClearAllNotices() {
	e.removeWhere(func(toast *errorToast) bool { return toast.kind != "progress" })
}

// removeWhere removes the records for which remove returns true; a removed record releases its origins.
func (e *ShownErrors) removeWhere(remove func(*errorToast) bool) {
	for _, toast := range e.toasts {
		if remove(toast) {
			toast.stopTimer()
			for origin := range toast.origins {
				delete(e.occurrences, origin)
			}
		}
	}
	e.toasts = slices.DeleteFunc(e.toasts, remove)
}

// ExpireNotices drops the entries that are older than the age of the center, except the error and the progress entries.
func (e *ShownErrors) ExpireNotices() {
	limit := e.now().Add(-noticeCenterAge)
	e.removeWhere(func(toast *errorToast) bool {
		return toast.kind != "error" && toast.kind != "progress" && toast.at.Before(limit)
	})
}

// UnreadNotices counts the unread entries and reports whether an unread entry is a warning or an error.
func (e *ShownErrors) UnreadNotices() (int, bool) {
	unread, problems := 0, false
	for _, toast := range e.toasts {
		if toast.read {
			continue
		}
		unread++
		if toast.kind == "warning" || toast.kind == "error" {
			problems = true
		}
	}
	return unread, problems
}

// EntryStatuses returns the entries of the center, the newest first, after the expired ones are dropped.
func (e *ShownErrors) EntryStatuses() []map[string]any {
	e.ExpireNotices()
	list := make([]map[string]any, 0, len(e.toasts))
	for i := len(e.toasts) - 1; i >= 0; i-- {
		toast := e.toasts[i]
		item := map[string]any{"id": toast.id, "kind": toast.kind, "title": displayTitle(toast), "text": toast.text,
			"source": toast.source, "actions": toast.actions, "at": toast.at.Format(time.RFC3339), "count": toast.count, "read": toast.read}
		if toast.kind == "progress" {
			item["progress"] = toast.progress
		}
		list = append(list, item)
	}
	return list
}

// storedNotice is an entry of notices.json (docs/spec/notifications.md#notice-center).
type storedNotice struct {
	ID      string         `json:"id"`
	Kind    string         `json:"kind"`
	Title   string         `json:"title"`
	Text    string         `json:"text"`
	Source  NoticeSource   `json:"source"`
	Actions []NoticeAction `json:"actions"`
	At      string         `json:"at"`
	Count   int            `json:"count"`
	Read    bool           `json:"read"`
}

// RestoreNotices replaces nothing: it adds the entries of notices.json, which the host read as document, as closed records. A document
// that does not hold the current form, or an entry with an invalid time, is refused and no entry is added.
func (e *ShownErrors) RestoreNotices(document any) error {
	if document == nil {
		return nil
	}
	encoded, err := json.Marshal(document)
	if err != nil {
		return fmt.Errorf("notices.json: %w", err)
	}
	var stored struct {
		Format  int            `json:"format"`
		Notices []storedNotice `json:"notices"`
	}
	if err := json.Unmarshal(encoded, &stored); err != nil || stored.Format != 2 {
		return fmt.Errorf("notices.json holds no notices of format 2: %s", encoded)
	}
	restored := make([]*errorToast, 0, len(stored.Notices))
	for _, notice := range stored.Notices {
		at, err := time.Parse(time.RFC3339, notice.At)
		if err != nil {
			return fmt.Errorf("notices.json: notice %s has no valid time", notice.ID)
		}
		if notice.Source.Kind == "card" && notice.Source.Label == "" {
			return fmt.Errorf("notices.json: notice %s is a card notice without its tab label", notice.ID)
		}
		restored = append(restored, &errorToast{kind: notice.Kind, title: notice.Title, text: notice.Text, count: notice.Count,
			origins: map[errorOrigin]struct{}{}, source: notice.Source, actions: notice.Actions, at: at, read: notice.Read, closed: true})
	}
	// An entry of a key that an earlier entry holds, stored or of this window, merges into it: the counts add up, the newest gives the
	// content, and the merged entry is read only when both were (docs/spec/notifications.md#notices). The stored entries that stay come
	// before the entries of this window, which arrived after them.
	live := e.toasts
	kept := []*errorToast{}
	for _, entry := range restored {
		var same *errorToast
		if entry.kind != "progress" {
			key := noticeKey(entry.kind, entry.title, entry.source)
			for _, list := range [][]*errorToast{kept, live} {
				if at := slices.IndexFunc(list, func(toast *errorToast) bool {
					return toast.kind != "progress" && noticeKey(toast.kind, toast.title, toast.source) == key
				}); at != -1 {
					same = list[at]
					break
				}
			}
		}
		if same == nil {
			e.seq++
			entry.id = fmt.Sprintf("notice-%d", e.seq)
			kept = append(kept, entry)
			continue
		}
		same.count += entry.count
		same.read = same.read && entry.read
		if !entry.at.Before(same.at) {
			same.title, same.text, same.source, same.actions, same.at = entry.title, entry.text, entry.source, entry.actions, entry.at
		}
	}
	e.toasts = append(kept, live...)
	e.ExpireNotices()
	return nil
}

// PersistableNotices returns the entries that notices.json holds: the entries without progress, after the expired ones are dropped.
func (e *ShownErrors) PersistableNotices() []map[string]any {
	e.ExpireNotices()
	list := []map[string]any{}
	for _, toast := range e.toasts {
		if toast.kind == "progress" {
			continue
		}
		list = append(list, map[string]any{"id": toast.id, "kind": toast.kind, "title": toast.title, "text": toast.text, "source": toast.source,
			"actions": toast.actions, "at": toast.at.Format(time.RFC3339), "count": toast.count, "read": toast.read})
	}
	return list
}

// noticeFilters are the filters of the center (docs/spec/notifications.md#notice-center).
var noticeFilters = []string{"all", "problems", "progress"}

// ToggleNotices opens or closes the center. Opening drops the expired entries, so the file written after it holds no expired entry.
// ShowNotice opens the notice center on the entry of id and marks that entry as the shown entry (core.notices.show). An id that no
// entry has is an error that names the id; closed entries are entries too (docs/spec/notifications.md#commands-and-statuses).
func (e *ShownErrors) ShowNotice(id string) error {
	if !slices.ContainsFunc(e.toasts, func(toast *errorToast) bool { return toast.id == id }) {
		return fmt.Errorf("no notice %s exists", id)
	}
	e.noticeOpen = true
	e.shownNotice = id
	e.revealShown = true
	e.ExpireNotices()
	return nil
}

// ShownEntry is the id of the shown entry for core.notices, or nil while no entry is marked or the marked entry was removed.
func (e *ShownErrors) ShownEntry() any {
	if e.shownNotice == "" || !slices.ContainsFunc(e.toasts, func(toast *errorToast) bool { return toast.id == e.shownNotice }) {
		return nil
	}
	return e.shownNotice
}

func (e *ShownErrors) ToggleNotices() {
	e.noticeOpen = !e.noticeOpen
	if e.noticeOpen {
		e.ExpireNotices()
	}
}

// SetNoticeFilter sets the filter of the center; a value that is not a filter is refused.
func (e *ShownErrors) SetNoticeFilter(filter string) error {
	if !slices.Contains(noticeFilters, filter) {
		return fmt.Errorf("filter %s is not one of all, problems, progress", filter)
	}
	e.noticeFilter = filter
	return nil
}

// bellTitle is the tooltip of the bell: the notice center, with the number of unread entries while there are some.
func (s *Shell) bellTitle() string {
	// silent: the tooltip counts the unread notices, and the badge of chrome.go reads the problem flag.
	unread, _ := s.errors.UnreadNotices()
	if unread == 0 {
		return "알림 센터"
	}
	return fmt.Sprintf("알림 센터, 읽지 않음 %d개", unread)
}

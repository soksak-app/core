package workbench

import (
	"fmt"
	"regexp"
	"slices"
	"strings"
	"time"
	"unicode/utf8"

	"github.com/egoist/mygo/ui"
)

// workbenchErrorPlace is the place of the error banner, as createErrorDisplay of packages/workbench/page-layout.js names it.
const workbenchErrorPlace = "workbench"

// homeErrorPlace is the place of the error line of the project home.
const homeErrorPlace = "home"

// toastCardLimit is the number of toasts that the card form shows before it counts the rest (TOAST_LIMIT of notice-view.js).
const toastCardLimit = 3

// ShownErrors records the error of an origin when it appears and holds the error notices that the window displays.
type ShownErrors struct {
	report func(line string)
	// inform writes a line at the level info: the line of a notice of another kind than error (SetInform).
	inform func(line string)
	// focusOf returns the card that has the focus; a card sidebar's notice shows no toast while that card has the focus.
	focusOf     func() string
	occurrences map[errorOrigin]string
	// recorded holds the text of the last inline record of each place (Record), withdrawn by ClearRecord.
	recorded map[string]string
	// toasts holds the shown notices, oldest first. An occurrence whose title matches a shown notice merges into it.
	toasts []*errorToast
	seq    int
	// schedule starts a timer of ms milliseconds that calls expire, and returns the function that cancels it.
	schedule func(ms int64, expire func()) (cancel func())
	expired  func()
	now      func() time.Time
	// timerNow is the time in milliseconds of the clock that runs schedule (UseTimerClock), and nil the time of now.
	timerNow func() int64
	// drawnHolds holds the places that the frame being drawn reported to HoldAt, from BeginHolds to EndHolds.
	drawnHolds map[holdPlace]struct{}
	// autoDismiss states whether a toast closes by its own deadline, and deadline the delay in milliseconds; the settings of
	// the workbench hold both and ConfigureToastDeadline applies their change.
	autoDismiss bool
	deadline    int64
	// quietToasts is the quiet setting, which shows only error notices as toasts; ConfigureQuietToasts applies its change.
	quietToasts bool
	// noticeOpen is whether the notice center is open, and noticeFilter its filter (notice_store.go).
	noticeOpen   bool
	noticeFilter string
	// shownNotice is the entry that core.notices.show marked as the shown entry, or "" when none was shown.
	shownNotice string
	// revealShown is whether the next frame of the center scrolls shownNotice into view; the center clears it once drawn, so a
	// later scroll of the person is kept.
	revealShown bool
	// toastListOpen is whether the line form shows the list of its other toasts (core.toasts.list).
	toastListOpen bool
	// deadlines are the transient toast deadlines that are not notice entries, such as the settings undo toast.
	deadlines map[string]*errorToast
}

type errorOrigin struct {
	where  string
	source string
}

// errorToast is a shown error notice. Its count is the number of occurrences that merged into it (docs/spec/notifications.md#notices).
// A toast with a deadline runs its timer for span milliseconds from startedAt; a held toast keeps span as its remaining time and runs no timer.
// A notice is held while one of its drawn places holds it: its toast or its status line, with the pointer over it or the keyboard focus in it.
type errorToast struct {
	id      string
	title   string
	text    string
	count   int
	origins map[errorOrigin]struct{}
	timed   bool
	// holders holds the drawn places that hold the notice (HoldAt).
	holders map[string]struct{}
	cancel  func()
	// startedAt and span are the start, in milliseconds of the timer clock, and the length of the running deadline.
	startedAt int64
	span      int64
	// full is the span that the deadline last started with, which a hold does not change: the bar of the toast shows the share of the
	// remaining time in it (toastBar of docs/spec/components/toast.json).
	full int64
	// kind, source, actions, at, read and progress are the fields of the notice (notice_store.go); an error toast has kind error.
	kind     string
	source   NoticeSource
	actions  []NoticeAction
	at       time.Time
	read     bool
	progress *float64
	// closed is set when the toast is closed: the record stays an entry of the center.
	closed bool
	// quiet is a notice that shows no toast, which is a card sidebar's notice while its card has the focus; its status line still shows it.
	quiet bool
	// origin is the origin that shows the notice through NotifyFrom, "" for a notice without one.
	origin string
	// end runs when a transient toast deadline expires; that toast is not a notice entry.
	end func()
}

// NewShownErrors returns the display that writes each line with report.
func NewShownErrors(report func(line string)) *ShownErrors {
	return &ShownErrors{
		report: report, occurrences: map[errorOrigin]string{}, recorded: map[string]string{}, now: time.Now, noticeFilter: "all",
	}
}

// SetInform sets the writer of the lines at the level info, which the notices of the kinds other than error write.
func (e *ShownErrors) SetInform(inform func(line string)) {
	e.inform = inform
}

// UseClock sets the clock of the times of the notices, which the deadlines of the toasts also read while no timer clock is set.
func (e *ShownErrors) UseClock(now func() time.Time) {
	e.now = now
}

// UseTimerClock sets the clock, in milliseconds, of the timers that StartToastExpiry runs, so the remaining time of a deadline is
// measured on the clock that ends it.
func (e *ShownErrors) UseTimerClock(now func() int64) {
	e.timerNow = now
}

// timerTime returns the time of the timer clock in milliseconds.
func (e *ShownErrors) timerTime() int64 {
	if e.timerNow != nil {
		return e.timerNow()
	}
	return e.now().UnixMilli()
}

// holdPlace is a drawn place of a notice: its toast or its status line.
type holdPlace struct {
	id, place string
}

// held reports whether a drawn place holds the notice.
func (toast *errorToast) held() bool {
	return len(toast.holders) > 0
}

// splitNotice returns the title and the text of an error, as titleAndText of packages/workbench/shown-errors.js does
// (docs/spec/notifications.md#notices): the control characters, the line breaks included, become " · "; the title is the text before the
// first ": " when it has 1 to noticeTitleLimit characters, else the words of the line that fit in noticeTitleLimit characters, or its first
// noticeTitleLimit characters when its first word is longer; the text is the rest after the title and its separator, cut to noticeTextLimit.
func splitNotice(message string) (title, text string) {
	line := []rune(controlRuns.ReplaceAllString(message, " · "))
	if len(line) == 0 {
		return "error", ""
	}
	cut := func(runes []rune) string {
		return string(runes[:min(len(runes), noticeTextLimit)])
	}
	if colon := strings.Index(string(line), ": "); colon > 0 {
		if at := utf8.RuneCountInString(string(line)[:colon]); at <= noticeTitleLimit {
			return string(line[:at]), cut(line[at+2:])
		}
	}
	if len(line) <= noticeTitleLimit {
		return string(line), ""
	}
	for space := noticeTitleLimit; space > 0; space-- {
		if line[space] == ' ' {
			return string(line[:space]), cut(line[space+1:])
		}
	}
	return string(line[:noticeTitleLimit]), cut(line[noticeTitleLimit:])
}

// controlRuns matches each run of control characters of an error, which the notice shows as " · ".
var controlRuns = regexp.MustCompile(`[\x00-\x1f\x7f-\x9f]+`)

// Show shows the error of where in the window's toast component; the control whose operation failed keeps its label
// (docs/spec/exposure.md), as showError of packages/workbench/shown-errors.js does.
func (e *ShownErrors) Show(where, text, detail string) {
	e.ShowToast(where, text, detail)
}

// Record writes the error of where to the application log without a toast: the inline form of an error that the page draws at its own
// element (docs/spec/exposure.md#error-presentation). The same text of a place is written once until ClearRecord withdraws it.
func (e *ShownErrors) Record(where, text string) {
	if previous, ok := e.recorded[where]; ok && previous == text {
		return
	}
	e.recorded[where] = text
	e.report(where + ": " + text)
}

// ClearRecord withdraws the inline record of where, so its next occurrence is written again.
func (e *ShownErrors) ClearRecord(where string) {
	delete(e.recorded, where)
}

// ShowToast shows the error of where in the window's toast component. A new error of the workbench can stack with its earlier errors.
func (e *ShownErrors) ShowToast(where, text, detail string) {
	e.showToast(errorOrigin{where: where}, text, detail)
}

func (e *ShownErrors) showToast(origin errorOrigin, text, detail string) {
	title, body := splitNotice(text)
	key := noticeKey("error", title, NoticeSource{Kind: "core"})
	if previous, ok := e.occurrences[origin]; ok {
		if previous == text {
			return
		}
		// A new text of the same key from the origin of a shown notice is the same occurrence with new content: it adds no count
		// (docs/spec/notifications.md#notices).
		if at := e.entryOf(key); at != -1 && !e.toasts[at].closed && slices.Contains(e.originsOf(e.toasts[at]), origin) {
			e.occurrences[origin] = text
			toast := e.toNewest(at)
			toast.title, toast.text, toast.at, toast.read = title, body, e.now(), false
			e.report(origin.where + ": " + text + detail)
			return
		}
		if origin.where != workbenchErrorPlace || origin.source != "" {
			e.removeToastOrigin(origin)
		}
	}
	e.occurrences[origin] = text
	// The entry of the same key, shown or not, takes the occurrence; an entry that no longer shows shows again under a new id.
	if at := e.entryOf(key); at != -1 {
		toast := e.toNewest(at)
		if toast.closed {
			e.reopen(toast)
			e.scheduleToast(toast)
		}
		toast.title, toast.text, toast.at, toast.read = title, body, e.now(), false
		toast.count++
		toast.origins[origin] = struct{}{}
	} else {
		e.seq++
		toast := &errorToast{id: fmt.Sprintf("notice-%d", e.seq), kind: "error", title: title, text: body, count: 1,
			origins: map[errorOrigin]struct{}{origin: {}}, source: NoticeSource{Kind: "core"}, actions: []NoticeAction{}, at: e.now()}
		toast.quiet = e.quietFor(toast.kind, toast.source)
		e.toasts = append(e.toasts, toast)
		e.scheduleToast(toast)
	}
	e.report(origin.where + ": " + text + detail)
}

// originsOf returns the origins that hold the notice.
func (e *ShownErrors) originsOf(toast *errorToast) []errorOrigin {
	origins := make([]errorOrigin, 0, len(toast.origins))
	for origin := range toast.origins {
		origins = append(origins, origin)
	}
	return origins
}

// CloseNotice closes the toast with the id and reports whether it was shown. Its occurrences stay active, so a redraw of the same
// text does not show it again; a new text of its origin shows its entry again under a new id (docs/spec/notifications.md#notices).
func (e *ShownErrors) CloseNotice(id string) bool {
	at := slices.IndexFunc(e.toasts, func(toast *errorToast) bool { return !toast.closed && toast.id == id })
	if at == -1 {
		return false
	}
	e.closeToast(at)
	return true
}

// SetFocusSource sets the function that returns the card that has the focus (docs/spec/notifications.md#sidebar-notice).
func (e *ShownErrors) SetFocusSource(focusOf func() string) {
	e.focusOf = focusOf
}

// quietFor reports whether a new notice of kind from source shows no toast, which keeps its entry and its status line: no notice while the
// center is open, only an error while the quiet setting is on, a notice of a card or of a card sidebar only when it is a warning or an error
// and its card does not have the focus, and never a window sidebar's notice (docs/spec/notifications.md#toasts,
// docs/spec/notifications.md#places, docs/spec/notifications.md#sidebar-notice).
func (e *ShownErrors) quietFor(kind string, source NoticeSource) bool {
	if e.noticeOpen || (e.quietToasts && kind != "error") {
		return true
	}
	if source.Kind != "card" && source.Kind != "sidebar" {
		return false
	}
	// A window sidebar has no card, and its notice shows on its status line only.
	if source.Card == "" || (kind != "warning" && kind != "error") {
		return true
	}
	if e.focusOf == nil {
		return false
	}
	return source.Card == e.focusOf()
}

// endShowing ends the time of the record at: a warning or an error of a card or a sidebar leaves its toast and stays on its status line
// until the person closes it, and any other notice leaves its place (docs/spec/notifications.md#places).
func (e *ShownErrors) endShowing(at int) {
	toast := e.toasts[at]
	if onLine(toast.source) && (toast.kind == "warning" || toast.kind == "error") {
		toast.stopTimer()
		toast.quiet, toast.timed = true, false
		return
	}
	e.closeToast(at)
}

func (e *ShownErrors) closeToast(at int) {
	toast := e.toasts[at]
	toast.closed = true
	toast.stopTimer()
}

func (toast *errorToast) stopTimer() {
	if toast.cancel != nil {
		toast.cancel()
		toast.cancel = nil
	}
}

// Hold is HoldAt for the toast of the notice.
func (e *ShownErrors) Hold(id string, held bool) {
	e.HoldAt(id, "toast", held)
}

// HoldAt reports whether the drawn place of the notice with the id, "toast" or "line", holds it: the pointer is over the place or the
// keyboard focus is in it (docs/spec/notifications.md#places). The deadline pauses while a place holds the notice and resumes with its
// remaining time when none does, so a person who reads the notice keeps it open. The frame calls it for each drawn place.
func (e *ShownErrors) HoldAt(id, place string, held bool) {
	if e.drawnHolds != nil {
		e.drawnHolds[holdPlace{id, place}] = struct{}{}
	}
	toast := e.recordOf(id)
	if toast == nil {
		toast = e.deadlines[id]
	}
	if toast == nil || toast.closed {
		return
	}
	if _, on := toast.holders[place]; on == held {
		return
	}
	remaining := e.remainingOf(toast)
	was := toast.held()
	if held {
		if toast.holders == nil {
			toast.holders = map[string]struct{}{}
		}
		toast.holders[place] = struct{}{}
	} else {
		delete(toast.holders, place)
	}
	e.applyHold(toast, was, remaining)
}

// applyHold pauses or resumes the deadline of the toast when its holders changed from was, with remaining the time it had left.
func (e *ShownErrors) applyHold(toast *errorToast, was bool, remaining int64) {
	if toast.held() == was || !toast.timed {
		return
	}
	if toast.held() {
		toast.span = remaining
		toast.stopTimer()
		return
	}
	e.scheduleSpan(toast, toast.span)
}

// BeginHolds starts the holds of a frame: each drawn place reports itself to HoldAt.
func (e *ShownErrors) BeginHolds() {
	e.drawnHolds = map[holdPlace]struct{}{}
}

// EndHolds ends the holds of a frame: a place that the frame did not draw no longer holds its notice, as the page releases the hold of an
// element that it removes.
func (e *ShownErrors) EndHolds() {
	drawn := e.drawnHolds
	e.drawnHolds = nil
	if drawn == nil {
		return
	}
	for _, toast := range e.toasts {
		for place := range toast.holders {
			if _, ok := drawn[holdPlace{toast.id, place}]; ok {
				continue
			}
			remaining := e.remainingOf(toast)
			was := toast.held()
			delete(toast.holders, place)
			e.applyHold(toast, was, remaining)
		}
	}
}

// StartToastExpiry also starts the clocks of any errors found before the window connected its ports.
func (e *ShownErrors) StartToastExpiry(schedule func(int64, func()) func(), expired func()) {
	e.schedule, e.expired = schedule, expired
	// A notice on a status line only has the timer of its line too.
	for _, toast := range e.toasts {
		if !toast.closed {
			e.scheduleNotice(toast)
		}
	}
	for _, deadline := range e.deadlines {
		e.scheduleSpan(deadline, deadline.span)
	}
}

// StartDeadline runs a transient toast for its span on the notice clock; Hold pauses it and end runs at expiry.
func (e *ShownErrors) StartDeadline(id string, ms int64, end func()) {
	e.StopDeadline(id)
	if e.deadlines == nil {
		e.deadlines = map[string]*errorToast{}
	}
	deadline := &errorToast{id: id, end: end, full: ms}
	e.deadlines[id] = deadline
	e.scheduleSpan(deadline, ms)
}

// StopDeadline removes a transient toast deadline without running its end.
func (e *ShownErrors) StopDeadline(id string) {
	if deadline := e.deadlines[id]; deadline != nil {
		deadline.stopTimer()
		delete(e.deadlines, id)
	}
}

// ConfigureQuietToasts applies the quiet setting to the notices that appear after it; a shown toast stays, as on the page.
func (e *ShownErrors) ConfigureQuietToasts(quiet bool) {
	e.quietToasts = quiet
}

// ConfigureToastDeadline applies the automatic-dismissal settings: without autoDismiss no toast closes by itself, and the
// open toasts take the new deadline or drop their timer.
func (e *ShownErrors) ConfigureToastDeadline(auto bool, milliseconds int64) {
	e.autoDismiss, e.deadline = auto, milliseconds
	for _, toast := range e.shownToasts() {
		toast.stopTimer()
		toast.timed = false
		e.scheduleNotice(toast)
	}
}

// scheduleToast gives a new toast the deadline of the settings.
func (e *ShownErrors) scheduleToast(toast *errorToast) {
	if !e.autoDismiss {
		toast.timed = false
		return
	}
	toast.full = e.deadline
	e.scheduleSpan(toast, e.deadline)
	toast.timed = true
}

// scheduleSpan runs the deadline of the toast for span milliseconds, unless the toast is held or no clock is connected.
func (e *ShownErrors) scheduleSpan(toast *errorToast, span int64) {
	toast.stopTimer()
	toast.span, toast.startedAt, toast.timed = span, e.timerTime(), true
	if e.schedule == nil || toast.held() {
		return
	}
	// timer clock error toast: a toast shows its error for its span, so elapsed time hides it and the screen is drawn again.
	toast.cancel = e.schedule(span, func() {
		if toast.end != nil {
			toast.cancel = nil
			if e.deadlines[toast.id] == toast {
				delete(e.deadlines, toast.id)
			}
			toast.end()
			e.expired()
			return
		}
		if at := slices.Index(e.toasts, toast); at >= 0 {
			e.endShowing(at)
			e.expired()
		}
	})
}

// remainingOf returns the milliseconds left before the toast closes: the span while it is held or waits for a clock, and the
// span less the time that the running timer has taken otherwise.
func (e *ShownErrors) remainingOf(toast *errorToast) int64 {
	if toast.held() || toast.cancel == nil {
		return toast.span
	}
	return max(0, toast.span-(e.timerTime()-toast.startedAt))
}

// barOf returns the share of the remaining time of the toast in the full span that its deadline last started with and the milliseconds
// left, which its bar draws; the share is nil while the toast runs no deadline (docs/spec/notifications.md#toasts).
func (e *ShownErrors) barOf(toast *errorToast) (*float64, float64) {
	if !toast.timed || toast.full <= 0 {
		return nil, 0
	}
	remaining := e.remainingOf(toast)
	share := float64(remaining) / float64(toast.full)
	return &share, float64(remaining)
}

func (e *ShownErrors) stopToastExpiry() {
	e.schedule = nil
	for _, toast := range e.toasts {
		toast.stopTimer()
	}
	for _, deadline := range e.deadlines {
		deadline.stopTimer()
	}
}

// ToastStatus is one entry of core.toasts (docs/spec/notifications.md#commands-and-statuses): a shown error notice whose remaining
// time is null when no deadline runs.
type ToastStatus struct {
	ID        string `json:"id"`
	Kind      string `json:"kind"`
	Title     string `json:"title"`
	Count     int    `json:"count"`
	Remaining *int64 `json:"remaining"`
}

// ToastState is the value of core.toasts (docs/spec/notifications.md#commands-and-statuses): the shown toasts, newest first, and whether
// the line form shows the list of its other toasts.
type ToastState struct {
	Toasts   []ToastStatus `json:"toasts"`
	ListOpen bool          `json:"listOpen"`
}

// ToastStatuses returns the shown notices, newest first.
func (e *ShownErrors) ToastStatuses() []ToastStatus {
	shown := e.shownToasts()
	statuses := make([]ToastStatus, 0, len(shown))
	for i := len(shown) - 1; i >= 0; i-- {
		toast := shown[i]
		status := ToastStatus{ID: toast.id, Kind: toast.kind, Title: displayTitle(toast), Count: toast.count}
		if toast.timed {
			remaining := e.remainingOf(toast)
			status.Remaining = &remaining
		}
		statuses = append(statuses, status)
	}
	return statuses
}

// displayTitle is the title of a notice with its count when occurrences merged into it, as titleOf of notices.js writes it.
func displayTitle(toast *errorToast) string {
	if toast.count > 1 {
		return fmt.Sprintf("%s ×%d", toast.title, toast.count)
	}
	return toast.title
}

// Toasts returns the titles of the open toasts in the order in which they appeared.
func (e *ShownErrors) Toasts() []string {
	shown := e.shownToasts()
	titles := make([]string, 0, len(shown))
	for _, toast := range shown {
		titles = append(titles, displayTitle(toast))
	}
	return titles
}

// Hide withdraws every error of where so its next occurrence is recorded.
func (e *ShownErrors) Hide(where string) {
	for origin := range e.occurrences {
		if origin.where == where {
			e.withdraw(origin)
		}
	}
}

// ShownLine is an error line that the display shows: the where of its origin and its text.
type ShownLine struct {
	Where string
	Text  string
}

// Lines returns the error lines that are shown whose where matches, sorted by where. Several origins with one text are one line each.
func (e *ShownErrors) Lines(match func(where string) bool) []ShownLine {
	lines := []ShownLine{}
	for origin, text := range e.occurrences {
		if match(origin.where) {
			lines = append(lines, ShownLine{Where: origin.where, Text: text})
		}
	}
	slices.SortFunc(lines, func(a, b ShownLine) int { return strings.Compare(a.Where, b.Where) })
	return lines
}

// ShowFrom shows an error whose source can withdraw it with HideFrom.
func (e *ShownErrors) ShowFrom(where, source, text, detail string) {
	e.showToast(errorOrigin{where: where, source: source}, text, detail)
}

// ShownFrom reports whether source has an active occurrence of where, including a dismissed toast.
func (e *ShownErrors) ShownFrom(where, source string) bool {
	_, ok := e.occurrences[errorOrigin{where: where, source: source}]
	return ok
}

// HideFrom withdraws the occurrence that source owns and reports whether it existed.
func (e *ShownErrors) HideFrom(where, source string) bool {
	return e.withdraw(errorOrigin{where: where, source: source})
}

func (e *ShownErrors) withdraw(origin errorOrigin) bool {
	if _, ok := e.occurrences[origin]; !ok {
		return false
	}
	delete(e.occurrences, origin)
	e.removeToastOrigin(origin)
	return true
}

func (e *ShownErrors) removeToastOrigin(origin errorOrigin) {
	for _, toast := range e.toasts {
		if _, owned := toast.origins[origin]; !owned {
			continue
		}
		delete(toast.origins, origin)
		if len(toast.origins) == 0 && !toast.closed {
			// The withdrawn error closes its toast and its status line; its entry stays, read, until it is cleared (docs/spec/notifications.md#notices).
			toast.closed, toast.read = true, true
			toast.stopTimer()
		}
	}
}

// HideError withdraws the error of where: its toast closes and its entry stays, read, as hideError of shown-errors.js does.
func (e *ShownErrors) HideError(where string) {
	origin := errorOrigin{where: where}
	e.removeToastOrigin(origin)
	delete(e.occurrences, origin)
}

// WithdrawTab withdraws the errors that name the closed tab: its operation error, the error of its restored session, the error of
// its stopped view, and the program and activity errors of the tab (docs/spec/exposure.md#error-presentation). The state that each error
// describes ended with the tab, and a display shows only the current state.
func (e *ShownErrors) WithdrawTab(tab string) {
	for origin := range e.occurrences {
		named := origin.where == "tab error "+tab || origin.where == "restored tab "+tab ||
			(strings.HasPrefix(origin.where, "surface status ") && strings.HasSuffix(origin.where, " "+tab)) ||
			(origin.where == workbenchErrorPlace && (origin.source == "program "+tab || origin.source == "activity "+tab ||
				origin.source == "background activity "+tab))
		if named {
			e.withdraw(origin)
		}
	}
}

// WithdrawFrom ends the workbench occurrences of source.
func (e *ShownErrors) WithdrawFrom(source string) {
	e.HideFrom(workbenchErrorPlace, source)
}

// Text returns the current error of where. The workbench returns its newest open toast.
func (e *ShownErrors) Text(where string) (string, bool) {
	if where == workbenchErrorPlace {
		shown := e.shownToasts()
		if len(shown) == 0 {
			return "", false
		}
		return shown[len(shown)-1].title, true
	}
	for origin, text := range e.occurrences {
		if origin.where == where {
			return text, true
		}
	}
	return "", false
}

// drawErrorToasts draws the notice toasts at the bottom of the window above the status bar, in the form of the setting toastStyle
// (#toasts of packages/workbench/app.css, docs/spec/notifications.md#toasts). The newest toast is the lowest, and the list of the line form
// lies above its line. The card form shows toastCardLimit toasts and counts the rest, the line form shows the
// newest toast and the count of the rest, and the deck form shows the stack, which spreads while the pointer or the focus is on it.
// Each toast closes with core.notices.close and holds its deadline while the pointer or the focus is on it.
func (s *Shell) drawErrorToasts(c *ui.Context, width float32) {
	if len(s.errors.shownToasts()) == 0 {
		return
	}
	m := s.metrics
	measure := newToastMeasure(c, m.lineHeight)
	style := s.toastStyle()
	statuses := s.errors.ToastStatuses()
	shownCount := len(statuses)
	switch style {
	case "card":
		shownCount = min(shownCount, toastCardLimit)
	case "line":
		shownCount = min(shownCount, 1)
	}
	rest := len(statuses) - shownCount
	maxWidth := min(m.toastWidth, width-2*m.toastRight)
	// The count of the other toasts is toastMore of the spec, a pill of its caption text and the side padding toast-more-pad-x: the item
	// of the stack above the toasts of the card form, and a part of the line before its close control in the line form, in the tone error
	// (docs/spec/notifications.md#toasts).
	text := counterText(style, rest)
	countWidth, countHeight := measure.lineAt(text, s.textCaption())
	countWidth += 2 * m.toastMorePadX
	drawCount := func() {
		tone := ""
		if style == "line" {
			tone = "error"
		}
		// The count runs core.toasts.list with the opposite of the list state, so a second press hides the list.
		s.toastMore(c, "core.toasts.more", "core.toasts.list", text, tone, map[string]any{"open": !s.errors.toastListOpen})
	}
	// The close control is toastClose of the spec, a square of notice-icon-box (docs/spec/components/toast.json).
	// mygo sizes border boxes (ui/layout.go), so the text has the width of the row less the padding and the line bw of each side of the box.
	closeWidth, closeHeight := m.noticeIconBox, m.noticeIconBox
	textWidth := max(1, maxWidth-m.toastPadX-m.toastPadRight-2*s.palette.BorderWidth-closeWidth-m.toastGap)
	// The title and the text are toastTitle and toastText of the spec, small text that wraps anywhere; the title stands after the mark of
	// the kind, notice-glyph wide and a gap apart (docs/spec/host-parity.md#components-from-one-spec).
	small := s.textSmall()
	// buildRows measures the rows of the statuses in the form rowStyle; the listed toasts of the line form are measured in the card form.
	buildRows := func(rowStyle string, list []ToastStatus) []toastRow {
		built := make([]toastRow, 0, len(list))
		for _, status := range list {
			toast := s.errors.toastByID(status.ID)
			bodyH := float32(0)
			if toast.text != "" && rowStyle != "line" {
				bodyH = measure.blockAt(toast.text, textWidth, small)
			}
			_, actionsHeight := measure.lineAt("가", small)
			actions := s.toastActions(toast)
			if rowStyle == "line" && len(actions) > 1 {
				actions = actions[:1]
			}
			// The line form draws its action in the row of the title, so the title leaves the width of the action button and its gap.
			titleWidth := textWidth
			if rowStyle == "line" {
				for _, action := range actions {
					if !s.binder.Declares(action.Command) {
						continue
					}
					// silent: the height of the label is not used; the line height toast-line-h sets the height of the line.
					labelWidth, _ := measure.lineAt(action.Label, small)
					titleWidth -= labelWidth + m.toastGap
				}
				if rest > 0 && status.ID == statuses[0].ID {
					titleWidth -= countWidth + m.toastGap
				}
			}
			titleWidth = max(1, titleWidth)
			titleH := measure.blockAt(status.Title, max(1, titleWidth-m.noticeGlyph-m.toastGap), small)
			// The box of toastBox draws a line of the width bw on each side inside its size.
			height := titleH + bodyH + m.toastPadTop + m.toastPadBottom + 2*s.palette.BorderWidth
			if rowStyle == "line" {
				height = m.toastLineH
			}
			if len(actions) > 0 && rowStyle != "line" {
				height += actionsHeight + m.toastGap
			}
			built = append(built, toastRow{status: status, kind: toast.kind, body: toast.text, actions: actions, width: maxWidth, titleWidth: titleWidth, form: rowStyle,
				height: max(height, closeHeight+m.toastPadTop+m.toastPadBottom+2*s.palette.BorderWidth)})

		}
		return built
	}
	// The statuses are newest first, and the stack grows upward from its lowest row: the card and the deck forms draw the oldest shown
	// toast first and the newest last, and the line form draws its list above the line.
	rows := buildRows(style, statuses[:shownCount])
	slices.Reverse(rows)
	// The open list of the line form is the other toasts in the card form above the line, the newest lowest.
	if style == "line" && s.errors.toastListOpen {
		listed := buildRows("card", statuses[shownCount:])
		slices.Reverse(listed)
		rows = append(listed, rows...)
	}
	stackHovered := false
	drawRows := func() {
		if style == "card" && rest > 0 {
			drawCount()
		}
		for i, row := range rows {
			toast := s.errors.toastByID(row.status.ID)
			// The bar of the remaining time is toastBar of the spec, which stands while the toast is held, in the color of the text of its box.
			left, wait := s.errors.barOf(toast)
			closeControl := func() {
				s.toastClose(c, "core.notices.close", "core.notices.close", "닫기", "settings-close", row.status.ID, map[string]any{"id": row.status.ID})
			}
			var box ui.Element
			if row.form == "line" {
				// The line form is toastLine of the spec, one line of inverted colors: the head with the title in bg, the first action, the close
				// control and the bar (docs/spec/notifications.md#toasts).
				box = s.toastLine(c, func() {
					s.toastHead(c, func() {
						s.toastMark(c, s.toastMarkIcon(row.kind), row.kind, row.kind == "progress")
						s.toastTitle(c, row.status.Title, s.palette.Bg)
					})
					s.drawToastActions(c, row)
					if rest > 0 && i == len(rows)-1 {
						drawCount()
					}
					// The close control of the line is toastLineClose of the spec, in the inverted foregrounds of the line.
					s.toastLineClose(c, "core.notices.close", "core.notices.close", "닫기", "settings-close", row.status.ID, map[string]any{"id": row.status.ID})
					s.toastBar(c, left, wait, toast.held(), s.palette.Bg)
				})
			} else {
				// The card and the deck forms draw toastBox of the spec: toastBody of the head, the text and toastActionRow, the close control
				// and the bar.
				box = s.toastBox(c, func() {
					s.toastBody(c, func() {
						// The head: the mark of the kind and the title in the color of the toast, toastHead, toastMark and toastTitle of the spec.
						s.toastHead(c, func() {
							s.toastMark(c, s.toastMarkIcon(row.kind), row.kind, row.kind == "progress")
							s.toastTitle(c, row.status.Title, s.palette.Fg)
						})
						if row.body != "" {
							s.toastText(c, row.body)
						}
						if len(row.actions) > 0 {
							s.toastActionRow(c, func() { s.drawToastActions(c, row) })
						}
					})
					closeControl()
					s.toastBar(c, left, wait, toast.held(), s.palette.Fg)
				})
			}
			if row.form == "line" {
				// The line is as wide as its parts, at most the width of the stack, which centers it, as the page lays the line out in a
				// column of align-items center (docs/spec/notifications.md#toasts).
				box.Height(row.height).MaxWidth(row.width).Shrink(0)
			} else {
				box.Size(row.width, row.height).Shrink(0)
			}
			// The deck form lifts and scales each toast behind the front one, the newest and lowest, until the pointer or the focus is on
			// the stack: toastStackBehind of the spec.
			if style == "deck" && i < len(rows)-1 {
				s.toastStackBehind(box, s.toastStackHovered)
			}
			held := box.Hovered() || box.FocusWithin()
			s.errors.Hold(row.status.ID, held)
			stackHovered = stackHovered || held
			// The toast is a status whose label is its title, as the page gives a toast the role status (docs/spec/notifications.md#toasts).
			box.Role(ui.RoleStatus).Label(row.status.Title)
		}
	}
	// extra is the bottom margin of the row at index i beyond the gap between rows: the deck form lifts each toast behind its front one,
	// and spreads them by the gap while the pointer is on the stack.
	extra := func(i int) float32 {
		if style != "deck" || i == len(rows)-1 {
			return 0
		}
		if s.toastStackHovered {
			return m.toastGap
		}
		return m.toastDeckLift
	}
	stackHeight := float32(0)
	for i, row := range rows {
		stackHeight += row.height
		if i < len(rows)-1 {
			stackHeight += m.toastGap + extra(i)
		}
	}
	if style == "card" && rest > 0 {
		stackHeight += countHeight + m.toastGap
	}
	// The stack is toastStack of the spec: it keeps toast-bottom, and the line toast-line-bottom, from the top of the status bar, and is at
	// most toast-stack-share of the window high, scrolled when taller (docs/spec/notifications.md#toasts).
	s.toastStack(c, style, stackHeight, &s.toastScroll, drawRows)
	s.toastStackHovered = stackHovered
}

// toastRow is one drawn notice: the status it draws and the measured sizes of its content.
type toastRow struct {
	status ToastStatus
	// kind is the kind of the notice, which the mark draws.
	kind    string
	body    string
	actions []NoticeAction
	width   float32
	height  float32
	// titleWidth is the width of the title column, which the line form narrows by its action.
	titleWidth float32
	// form is the form in which the row is drawn: line for the one toast of the line form, card for its listed toasts.
	form string
}

// toastStyle returns the toastStyle setting, which names the form of the toasts.
func (s *Shell) toastStyle() string {
	if style, ok := s.settings.Value("toastStyle").(string); ok && style != "" {
		return style
	}
	return "card"
}

// counterText is the count of the toasts that a form does not show, as notice-view.js writes it.
func counterText(style string, rest int) string {
	if style == "line" {
		return fmt.Sprint(rest)
	}
	return fmt.Sprintf("+%d개 더", rest)
}

// toastByID returns the shown toast with the id, which the status of the same redraw reported.
func (e *ShownErrors) toastByID(id string) *errorToast {
	at := slices.IndexFunc(e.toasts, func(toast *errorToast) bool { return !toast.closed && toast.id == id })
	return e.toasts[at]
}

// WithdrawNotice withdraws the shown notice id because its origin no longer holds it: the toast and the status line close, and the entry
// stays in the center, read (docs/spec/notifications.md#commands-and-statuses). It reports whether a shown notice has id.
func (e *ShownErrors) WithdrawNotice(id string) bool {
	at := slices.IndexFunc(e.toasts, func(toast *errorToast) bool { return !toast.closed && toast.id == id })
	if at == -1 {
		return false
	}
	e.toasts[at].read = true
	e.toasts[at].origin = ""
	e.closeToast(at)
	return true
}

// toastActions returns the actions that a shown toast offers: the actions of its notice, then the go-to-card action for a warning or an error of a
// card that does not have the focus, which runs core.card.focus (docs/spec/notifications.md#toasts).
func (s *Shell) toastActions(toast *errorToast) []NoticeAction {
	actions := append([]NoticeAction{}, toast.actions...)
	if toast.source.Kind == "card" && toast.source.Card != s.focused && (toast.kind == "warning" || toast.kind == "error") {
		actions = append(actions, NoticeAction{Label: "카드로 가기", Command: "core.card.focus", Params: map[string]any{"card": toast.source.Card}})
	}
	// A card sidebar's notice names its card, and a window sidebar has none (docs/spec/notifications.md#sidebar-notice).
	if toast.source.Kind == "sidebar" && toast.source.Card != "" && toast.source.Card != s.focused && (toast.kind == "warning" || toast.kind == "error") {
		actions = append(actions, NoticeAction{Label: "카드로 가기", Command: "core.card.focus", Params: map[string]any{"card": toast.source.Card}})
	}
	// An error toast offers the details action, which runs core.notices.show to open the center at the notice (docs/spec/notifications.md#toasts).
	if toast.kind == "error" {
		actions = append(actions, NoticeAction{Label: "자세히", Command: "core.notices.show", Params: map[string]any{"id": toast.id}})
	}
	return actions
}

// drawToastActions draws the actions of a toast row, toastAction of the spec; an action whose command is not declared is not drawn.
func (s *Shell) drawToastActions(c *ui.Context, row toastRow) {
	for _, action := range row.actions {
		if !s.binder.Declares(action.Command) {
			continue
		}
		s.toastAction(c, "core.notices.action", action.Command, action.Label, row.status.ID, action.Params)
	}
}

// toastMarkIcon is the declared icon of the kind of a toast. A kind without a declared icon is reported as an error and draws the info icon.
func (s *Shell) toastMarkIcon(kind string) string {
	name, err := noticeGlyphName(kind, s.options.Declared.Icons)
	if err != nil {
		s.fail(err)
		return "notice-info"
	}
	return name
}

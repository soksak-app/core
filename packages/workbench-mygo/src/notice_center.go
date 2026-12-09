package workbench

import (
	"encoding/json"
	"fmt"
	"slices"
	"strings"
	"unicode/utf8"
)

// The entries of the notice center and their persistence (docs/spec/notifications.md#notice-center). The entries merge into the shown
// toasts and status lines of the notices in the toast path; this store holds the entries, their read state and their expiry.

// noticeKinds are the kinds of a notice (docs/spec/notifications.md#notices).
var noticeKinds = []string{"success", "info", "warning", "error", "progress"}

// NoticeSource is the source of a notice: a card, a plugin, the settings or the core.
type NoticeSource struct {
	Kind string `json:"kind"`
	Card string `json:"card,omitempty"`
	Tab  string `json:"tab,omitempty"`
	// Label is the title of the tab when the entry was added; the source chip shows it for a card entry.
	Label  string `json:"label,omitempty"`
	Plugin string `json:"plugin,omitempty"`
	// Sidebar is the sidebar of a sidebar notice: `left`, `right` or `<card>:<side>` (docs/spec/notifications.md#sidebar-notice).
	Sidebar string `json:"sidebar,omitempty"`
}

// NoticeAction is an action of a notice: a label and a declared command with its params.
type NoticeAction struct {
	Label   string         `json:"label"`
	Command string         `json:"command"`
	Params  map[string]any `json:"params,omitempty"`
}

// noticeFields are the fields of a notice of a command, checked with the notice rule (packages/plugin-api/tab-notice.js).
type noticeFields struct {
	Kind   string
	Title  string
	Text   string
	Action *NoticeAction
	System *bool
}

// scalarLength is the length of s in Unicode scalar values, the unit of every length in characters (docs/spec/plugins.md#tab-reports):
// a character outside the basic plane counts once.
func scalarLength(s string) int {
	return utf8.RuneCountInString(s)
}

// The most characters of the title, of the text and of the label of an action of a notice (docs/spec/notifications.md#notices).
const (
	noticeTitleLimit = 120
	noticeTextLimit  = 1024
	noticeLabelLimit = 24
)

// tabReportLimits are the longest texts of the tab reports in characters (docs/spec/plugins.md#tab-reports). The error of a tab shows as
// the text of a notice, so its limit is the text limit of a notice.
var tabReportLimits = map[string]int{"tab.title": 256, "tab.footer": 1024, "tab.error": noticeTextLimit}

// checkTabReport refuses a text of the tab report command that is empty, longer than its limit or holds a control character, with
// the text of packages/workbench/tab-reports.js.
func checkTabReport(command, text string) error {
	limit := tabReportLimits[command]
	if text == "" || scalarLength(text) > limit || hasControl(text) {
		return fmt.Errorf("a %s must be 1 to %d characters without control characters", strings.Replace(command, ".", " ", 1), limit)
	}
	return nil
}

// hasControl reports whether s holds a control character: U+0000 to U+001F or U+007F to U+009F.
func hasControl(s string) bool {
	for _, r := range s {
		if (r >= 0x00 && r <= 0x1f) || (r >= 0x7f && r <= 0x9f) {
			return true
		}
	}
	return false
}

// plainObject returns the keys of raw when raw is an object whose keys are all allowed; any other value is refused with the text of
// packages/plugin-api/tab-notice.js.
func plainObject(raw json.RawMessage, allowed []string, name string) (map[string]json.RawMessage, error) {
	var object map[string]json.RawMessage
	if err := json.Unmarshal(raw, &object); err != nil || object == nil {
		return nil, fmt.Errorf("%s must be an object", name)
	}
	for key := range object {
		if !slices.Contains(allowed, key) {
			last := allowed[len(allowed)-1]
			return nil, fmt.Errorf("%s takes only %s and %s; found %s", name, strings.Join(allowed[:len(allowed)-1], ", "), last, key)
		}
	}
	return object, nil
}

// checkNoticeFields checks the fields of a notice of core.notices.add and returns them. kind and title are required; text, action
// and system are optional.
func checkNoticeFields(raw map[string]json.RawMessage) (noticeFields, error) {
	var fields noticeFields
	kind, ok := decodeString(raw["kind"])
	if !ok || !slices.Contains(noticeKinds, kind) {
		return fields, fmt.Errorf("a notice kind must be success, info, warning, error or progress")
	}
	title, ok := decodeString(raw["title"])
	if !ok || scalarLength(title) < 1 || scalarLength(title) > noticeTitleLimit || hasControl(title) {
		return fields, fmt.Errorf("a notice title must be 1 to %d characters without control characters", noticeTitleLimit)
	}
	text := ""
	if value, present := raw["text"]; present {
		var ok bool
		text, ok = decodeString(value)
		if !ok || scalarLength(text) > noticeTextLimit || hasControl(text) {
			return fields, fmt.Errorf("a notice text must be 0 to %d characters without control characters", noticeTextLimit)
		}
	}
	fields.Kind, fields.Title, fields.Text = kind, title, text
	if value, present := raw["action"]; present {
		action, err := checkNoticeAction(value)
		if err != nil {
			return fields, err
		}
		fields.Action = action
	}
	if value, present := raw["system"]; present {
		var system bool
		if err := json.Unmarshal(value, &system); err != nil {
			return fields, fmt.Errorf("a notice system must be true or false")
		}
		fields.System = &system
	}
	return fields, nil
}

// checkNoticeAction checks an action of a notice: a label of 1 to noticeLabelLimit characters, a declared command and optional params.
func checkNoticeAction(raw json.RawMessage) (*NoticeAction, error) {
	object, err := plainObject(raw, []string{"label", "command", "params"}, "a notice action")
	if err != nil {
		return nil, err
	}
	label, ok := decodeString(object["label"])
	if !ok || scalarLength(label) < 1 || scalarLength(label) > noticeLabelLimit {
		return nil, fmt.Errorf("a notice action label must be 1 to %d characters", noticeLabelLimit)
	}
	command, ok := decodeString(object["command"])
	if !ok || command == "" {
		return nil, fmt.Errorf("a notice action command must be a non-empty string")
	}
	action := &NoticeAction{Label: label, Command: command}
	if value, present := object["params"]; present {
		var params map[string]any
		if err := json.Unmarshal(value, &params); err != nil || params == nil {
			return nil, fmt.Errorf("a notice action params must be an object")
		}
		action.Params = params
	}
	return action, nil
}

// decodeString returns the string of a JSON value and whether the value is a string.
func decodeString(raw json.RawMessage) (string, bool) {
	var text string
	if err := json.Unmarshal(raw, &text); err != nil {
		return "", false
	}
	return text, true
}

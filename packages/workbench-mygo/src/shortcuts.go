package workbench

import (
	"fmt"
	"slices"
	"strings"

	"github.com/egoist/mygo/ui"
)

// The shortcut table of the workbench (shortcuts.json, docs/spec/exposure.md). A row of the owner workbench is a key that the
// workbench binds while the condition of the row holds; a native menu row belongs to the menu of the host, and a view handles its
// keys itself.

const (
	shortcutOwnerWorkbench = "workbench"
	shortcutOwnerView      = "view"
)

var shortcutModifiers = map[string]ui.Modifiers{"cmd": ui.Cmd, "shift": ui.Shift, "opt": ui.Alt, "ctrl": ui.Ctrl}

var shortcutKeys = map[string]ui.Key{",": ui.KeyComma, "Enter": ui.KeyEnter, "Escape": ui.KeyEscape, "Tab": ui.KeyTab, " ": ui.KeySpace, "Backspace": ui.KeyBackspace, "=": ui.KeyEqual, "-": ui.KeyMinus, "ArrowUp": ui.KeyUp, "ArrowDown": ui.KeyDown}

// ParseShortcut reads a key of the shortcut table, as "shift+cmd+n".
func ParseShortcut(text string) (ui.Modifiers, ui.Key, error) {
	parts := strings.Split(text, "+")
	var mods ui.Modifiers
	for _, part := range parts[:len(parts)-1] {
		modifier, ok := shortcutModifiers[part]
		if !ok {
			return 0, 0, fmt.Errorf("shortcut %s has the unknown modifier %s", text, part)
		}
		mods |= modifier
	}
	name := parts[len(parts)-1]
	if key, ok := shortcutKeys[name]; ok {
		return mods, key, nil
	}
	if len(name) == 1 && name[0] >= 'a' && name[0] <= 'z' {
		return mods, ui.KeyA + ui.Key(name[0]-'a'), nil
	}
	if len(name) == 1 && name[0] >= '0' && name[0] <= '9' {
		return mods, ui.Key0 + ui.Key(name[0]-'0'), nil
	}
	return 0, 0, fmt.Errorf("shortcut %s has the unknown key %s", text, name)
}

// keyTextTable is the key text of one platform (docs/spec/exposure.md#keyboard-shortcuts): the modifiers in their display order with their
// text, the text after each modifier, and the text of the named keys of shortcuts.json. A key outside the table has no key text.
type keyTextTable struct {
	modifiers [][2]string
	after     string
	keys      map[string]string
}

// macKeyText is the key text of macOS, and namedKeyText that of Linux and Windows, where cmd and ctrl are both the Control key.
var macKeyText = keyTextTable{
	modifiers: [][2]string{{"ctrl", "⌃"}, {"opt", "⌥"}, {"shift", "⇧"}, {"cmd", "⌘"}},
	keys:      map[string]string{"Backspace": "⌫", "Enter": "↩", "Escape": "⎋", "Tab": "⇥", "ArrowUp": "↑", "ArrowDown": "↓", "ArrowLeft": "←", "ArrowRight": "→"},
}

var namedKeyText = keyTextTable{
	modifiers: [][2]string{{"cmd", "Ctrl"}, {"ctrl", "Ctrl"}, {"opt", "Alt"}, {"shift", "Shift"}},
	after:     "+",
	keys:      map[string]string{"Backspace": "Backspace", "Enter": "Enter", "Escape": "Escape", "Tab": "Tab", "ArrowUp": "↑", "ArrowDown": "↓", "ArrowLeft": "←", "ArrowRight": "→"},
}

// macKeys tells whether the workbench shows the macOS key text: the shortcuts bind cmd as ui.Cmd, which is the Command key (ui.Super) on
// macOS and the Control key elsewhere, so the key text names the key that the binding reads.
var macKeys = ui.Cmd == ui.Super

// ShortcutText is the key text of the platform, such as ⌘F on macOS and Ctrl+F elsewhere, of the one key of the entries of table whose
// command is name, or "" while that key is empty; a name with no key or with more than one key is an error that names it
// (docs/spec/settings.md#controls).
func ShortcutText(table []Shortcut, name string) (string, error) {
	var keys []string
	for _, entry := range table {
		if entry.Command == name && !slices.Contains(keys, entry.Key) {
			keys = append(keys, entry.Key)
		}
	}
	if len(keys) == 0 {
		return "", fmt.Errorf("the shortcut %s has no key in shortcuts.json", name)
	}
	if len(keys) > 1 {
		return "", fmt.Errorf("the shortcut %s has %d keys in shortcuts.json: %s", name, len(keys), strings.Join(keys, ", "))
	}
	return KeyText(name, keys[0], macKeys)
}

// ShortcutTextOf is the key text of the platform of the one entry of table whose command is name and whose params hold param with value,
// such as ⌘B for core.sidebar.toggle with side left on macOS, or "" while its key is empty. No entry or more than one entry is an error
// that names them.
func ShortcutTextOf(table []Shortcut, name, param, value string) (string, error) {
	var keys []string
	for _, entry := range table {
		if entry.Command == name && entry.Params[param] == value {
			keys = append(keys, entry.Key)
		}
	}
	if len(keys) != 1 {
		return "", fmt.Errorf("the shortcut %s with %s %s has %d entries in shortcuts.json, not one", name, param, value, len(keys))
	}
	return KeyText(name, keys[0], macKeys)
}

// KeyText is the key text of shortcut, a key in the form of shortcuts.json that name names in errors, or "" when shortcut is empty. mac
// selects the macOS key text, and the Linux and Windows key text otherwise (docs/spec/exposure.md#keyboard-shortcuts).
func KeyText(name, shortcut string, mac bool) (string, error) {
	if shortcut == "" {
		return "", nil
	}
	table := namedKeyText
	if mac {
		table = macKeyText
	}
	parts := strings.Split(shortcut, "+")
	key, modifiers := parts[len(parts)-1], parts[:len(parts)-1]
	for _, part := range modifiers {
		if !slices.ContainsFunc(table.modifiers, func(pair [2]string) bool { return pair[0] == part }) {
			return "", fmt.Errorf("the shortcut %s has the modifier %s, which has no key text", name, part)
		}
	}
	if !mac && slices.Contains(modifiers, "cmd") && slices.Contains(modifiers, "ctrl") {
		return "", fmt.Errorf("the shortcut %s has cmd and ctrl, which are both the Control key on Linux and Windows", name)
	}
	var text strings.Builder
	for _, pair := range table.modifiers {
		if slices.Contains(modifiers, pair[0]) {
			text.WriteString(pair[1] + table.after)
		}
	}
	if len([]rune(key)) == 1 {
		return text.String() + strings.ToUpper(key), nil
	}
	named, ok := table.keys[key]
	if !ok {
		return "", fmt.Errorf("the shortcut %s has the key %s, which has no key text", name, key)
	}
	return text.String() + named, nil
}

// boundShortcut is a row of the workbench with its key and its condition.
type boundShortcut struct {
	mods    ui.Modifiers
	key     ui.Key
	command string
	params  map[string]any
	holds   func() bool
}

// Shortcuts are the keys of the workbench.
type Shortcuts struct {
	rows   []boundShortcut
	run    func(command string, params map[string]any) error
	failed func(command string, err error)
}

// NewShortcuts reads table. conditions holds the condition of each workbench row by the text of its when, run runs a command with the params of its row, and
// failed receives each command that fails. A key that cannot be read and a workbench row without a condition are errors.
func NewShortcuts(table []Shortcut, conditions map[string]func() bool, run func(command string, params map[string]any) error, failed func(command string, err error)) (*Shortcuts, error) {
	shortcuts := &Shortcuts{run: run, failed: failed}
	for _, row := range table {
		if row.Owner == shortcutOwnerView {
			continue
		}
		mods, key, err := ParseShortcut(row.Key)
		if err != nil {
			return nil, err
		}
		if row.Owner != shortcutOwnerWorkbench {
			continue
		}
		holds := conditions[row.When]
		if holds == nil {
			return nil, fmt.Errorf("shortcut %s has no condition %q", row.Key, row.When)
		}
		shortcuts.rows = append(shortcuts.rows, boundShortcut{mods, key, row.Command, row.Params, holds})
	}
	return shortcuts, nil
}

// rowsOf returns the workbench rows of command in the order of the table, for a place that takes their keys with its own handler.
func (s *Shortcuts) rowsOf(command string) []boundShortcut {
	rows := []boundShortcut{}
	for _, row := range s.rows {
		if row.command == command {
			rows = append(rows, row)
		}
	}
	return rows
}

// Declare binds the keys of the rows whose condition holds in this frame. The view of the workbench calls it in each frame, and
// the first row of a key that holds takes the key.
func (s *Shortcuts) Declare(c *ui.Context) {
	type chord struct {
		mods ui.Modifiers
		key  ui.Key
	}
	bound := map[chord]bool{}
	for _, row := range s.rows {
		if at := (chord{row.mods, row.key}); !bound[at] && row.holds() {
			bound[at] = true
			c.OnShortcut(row.mods, row.key, func() {
				if err := s.run(row.command, row.params); err != nil {
					s.failed(row.command, err)
				}
			})
		}
	}
}

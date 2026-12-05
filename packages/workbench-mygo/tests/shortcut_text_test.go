package workbench_test

import (
	"strings"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// The key text of a Search shortcut is the key of the one shortcuts.json entry whose command is the name, in the key text of the
// platform: on macOS the modifiers in the order ⌃⌥⇧⌘ and then the key (docs/spec/settings.md#controls).
func TestTheShortcutHintIsTheKeyTextOfTheEntryWithTheName(t *testing.T) {
	table := []workbench.Shortcut{
		{Key: "cmd+f", Command: "core.settings-tab.find.focus"},
		{Key: "shift+opt+cmd+k", Command: "modes.toggle"},
		{Key: "ctrl+opt+shift+cmd+x", Command: "all.modifiers"},
		{Key: "cmd+Backspace", Command: "named.backspace"},
		{Key: "ArrowUp", Command: "named.up"},
		{Key: ",", Command: "comma"},
		{Key: "cmd+f", Command: "duplicate.entry"},
		{Key: "cmd+h", Command: "duplicate.entry"},
	}
	cases := map[string]string{
		"core.settings-tab.find.focus": platformKey("⌘F", "Ctrl+F"),
		"modes.toggle":                 platformKey("⌥⇧⌘K", "Ctrl+Alt+Shift+K"),
		"named.backspace":              platformKey("⌘⌫", "Ctrl+Backspace"),
		"named.up":                     "↑",
		"comma":                        ",",
	}
	if platformKey("mac", "") == "mac" {
		cases["all.modifiers"] = "⌃⌥⇧⌘X"
	}
	for name, want := range cases {
		got, err := workbench.ShortcutText(table, name)
		if err != nil {
			t.Fatalf("ShortcutText(%s) failed: %v", name, err)
		}
		if got != want {
			t.Errorf("ShortcutText(%s) = %q, want %q", name, got, want)
		}
	}
}

// A name with no key, with several keys, with an unknown modifier or with a key that has no key text is an error that names the
// command. A name whose key is empty has no hint and no error (docs/spec/settings.md#controls).
func TestAShortcutHintThatHasNoSingleKeyIsAnErrorNamingTheCommand(t *testing.T) {
	table := []workbench.Shortcut{
		{Key: "cmd+a", Command: "two.keys"},
		{Key: "cmd+b", Command: "two.keys"},
		{Key: "fn+f", Command: "unknown.modifier"},
		{Key: "cmd+F13", Command: "unknown.key"},
		{Key: "", Command: "empty.key"},
	}
	cases := map[string]string{
		"missing.name":     "the shortcut missing.name has no key",
		"two.keys":         "the shortcut two.keys has 2 keys",
		"unknown.modifier": "the modifier fn",
		"unknown.key":      "the key F13",
	}
	for name, fragment := range cases {
		_, err := workbench.ShortcutText(table, name)
		if err == nil {
			t.Fatalf("ShortcutText(%s) returned no error", name)
		}
		if !strings.Contains(err.Error(), fragment) || !strings.Contains(err.Error(), name) {
			t.Errorf("ShortcutText(%s) error %q does not name the command and %q", name, err, fragment)
		}
	}
	if got, err := workbench.ShortcutText(table, "empty.key"); err != nil || got != "" {
		t.Fatalf("ShortcutText(empty.key) = %q, %v; want no hint and no error", got, err)
	}
}

// The key text names the keys of the platform (docs/spec/exposure.md#keyboard-shortcuts): on macOS the symbols ⌃⌥⇧⌘ and then the key,
// and on Linux and Windows Ctrl, Alt and Shift, each followed by +, and then the key, where cmd and ctrl are both the Control key.
func TestTheKeyTextIsTheMacOSTextOnMacOSAndTheNamedTextOnLinuxAndWindows(t *testing.T) {
	cases := [][3]string{
		{"cmd+f", "⌘F", "Ctrl+F"},
		{"cmd+,", "⌘,", "Ctrl+,"},
		{"cmd+Backspace", "⌘⌫", "Ctrl+Backspace"},
		{"opt+cmd+b", "⌥⌘B", "Ctrl+Alt+B"},
		{"shift+cmd+j", "⇧⌘J", "Ctrl+Shift+J"},
		{"shift+opt+cmd+k", "⌥⇧⌘K", "Ctrl+Alt+Shift+K"},
		{"ctrl+opt+shift+x", "⌃⌥⇧X", "Ctrl+Alt+Shift+X"},
		{"Enter", "↩", "Enter"},
		{"Escape", "⎋", "Escape"},
		{"ArrowUp", "↑", "↑"},
	}
	for _, entry := range cases {
		for _, mac := range []bool{true, false} {
			want := entry[2]
			if mac {
				want = entry[1]
			}
			got, err := workbench.KeyText("probe", entry[0], mac)
			if err != nil || got != want {
				t.Errorf("KeyText(%s, mac %v) = %q, %v; want %q", entry[0], mac, got, err, want)
			}
		}
	}
	if got, err := workbench.KeyText("probe", "ctrl+cmd+f", true); err != nil || got != "⌃⌘F" {
		t.Errorf("KeyText(ctrl+cmd+f, mac) = %q, %v; want ⌃⌘F", got, err)
	}
	for shortcut, fragment := range map[string]string{
		"ctrl+cmd+f": "the shortcut probe has cmd and ctrl, which are both the Control key on Linux and Windows",
		"fn+f":       "the shortcut probe has the modifier fn, which has no key text",
		"cmd+F13":    "the shortcut probe has the key F13, which has no key text",
	} {
		if _, err := workbench.KeyText("probe", shortcut, false); err == nil || !strings.Contains(err.Error(), fragment) {
			t.Errorf("KeyText(%s) error %v does not contain %q", shortcut, err, fragment)
		}
	}
}

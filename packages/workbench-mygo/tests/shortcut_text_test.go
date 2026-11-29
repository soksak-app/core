package workbench_test

import (
	"strings"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// The macOS key text of a Search shortcut is the key of the one shortcuts.json entry whose command is the name, with the modifiers
// in the order ⌃⌥⇧⌘ and then the key (docs/spec/settings.md#controls).
func TestTheShortcutHintIsTheMacOSKeyTextOfTheEntryWithTheName(t *testing.T) {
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
		"core.settings-tab.find.focus": "⌘F",
		"modes.toggle":                 "⌥⇧⌘K",
		"all.modifiers":                "⌃⌥⇧⌘X",
		"named.backspace":              "⌘⌫",
		"named.up":                     "↑",
		"comma":                        ",",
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

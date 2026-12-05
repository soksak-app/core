// The shared cases of the theme swatches (docs/spec/cases/settings-theme-swatches.json, docs/spec/settings.md#theme) run against the
// settings tab of the mygo workbench: the shell starts with the default settings and shows the look page in the common scope, and the
// cases run in order on it. Each case clicks the swatch of its theme and compares the command of the swatch, its parameters and the
// selected swatch after the write with the case.
package workbench_test

import (
	"bytes"
	"encoding/json"
	"os"
	"path/filepath"
	"reflect"
	"slices"
	"strings"
	"testing"
)

// swatchControl is a swatch among the controls of core.settings-tab: its element name, its key, its on state and its command.
type swatchControl struct {
	Name    string  `json:"name"`
	Key     *string `json:"key"`
	On      *bool   `json:"on"`
	Command *struct {
		Name   string         `json:"name"`
		Params map[string]any `json:"params"`
	} `json:"command"`
}

// themeSwatches returns the swatches of the settings tab in their order.
func themeSwatches(t *testing.T, f *shellFixture) []swatchControl {
	t.Helper()
	tab := status[struct {
		Controls []swatchControl `json:"controls"`
	}](t, f, "core.settings-tab")
	var swatches []swatchControl
	for _, control := range tab.Controls {
		if control.Name == "core.settings-tab.theme" {
			swatches = append(swatches, control)
		}
	}
	return swatches
}

// selectedSwatches returns the theme names of the selected swatches.
func selectedSwatches(swatches []swatchControl) []string {
	selected := []string{}
	for _, swatch := range swatches {
		if swatch.On != nil && *swatch.On && swatch.Key != nil {
			selected = append(selected, strings.TrimPrefix(*swatch.Key, "theme:"))
		}
	}
	return selected
}

// contract: settings.theme.swatches-choose-the-theme
func TestEachSharedThemeSwatchCaseRunsTheThemeCommandAndSelectsItsSwatch(t *testing.T) {
	text, err := os.ReadFile(filepath.Join("..", "..", "..", "docs", "spec", "cases", "settings-theme-swatches.json"))
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Description string   `json:"description"`
		Themes      []string `json:"themes"`
		Selected    string   `json:"selected"`
		Cases       []struct {
			Name     string         `json:"name"`
			Press    string         `json:"press"`
			Params   map[string]any `json:"params"`
			Selected string         `json:"selected"`
		} `json:"cases"`
	}
	decoder := json.NewDecoder(bytes.NewReader(text))
	decoder.DisallowUnknownFields()
	if err := decoder.Decode(&file); err != nil {
		t.Fatalf("settings-theme-swatches.json: %v", err)
	}
	stored := &storedHost{}
	f := newShell(t, stored)
	f.run("core.settings.open", nil)
	f.run("core.settings-tab.nav", map[string]any{"page": "look"})
	keys := []string{}
	for _, swatch := range themeSwatches(t, f) {
		if swatch.Key == nil {
			t.Fatalf("a swatch has no key: %+v", swatch)
		}
		keys = append(keys, *swatch.Key)
	}
	want := []string{}
	for _, name := range file.Themes {
		want = append(want, "theme:"+name)
	}
	if !slices.Equal(keys, want) {
		t.Fatalf("the swatches are %q, want %q", keys, want)
	}
	if selected := selectedSwatches(themeSwatches(t, f)); !slices.Equal(selected, []string{file.Selected}) {
		t.Fatalf("the selected swatches are %q, want %s", selected, file.Selected)
	}
	for _, c := range file.Cases {
		var swatch *swatchControl
		for _, each := range themeSwatches(t, f) {
			if each.Key != nil && *each.Key == "theme:"+c.Press {
				swatch = &each
			}
		}
		if swatch == nil || swatch.Command == nil {
			t.Fatalf("%s: the swatch of %s is %+v", c.Name, c.Press, swatch)
		}
		if swatch.Command.Name != "core.settings.theme" || !reflect.DeepEqual(swatch.Command.Params, c.Params) {
			t.Fatalf("%s: the swatch runs %s %v, want core.settings.theme %v", c.Name, swatch.Command.Name, swatch.Command.Params, c.Params)
		}
		revealElement(f, "core.settings-tab.theme", "theme:"+c.Press)
		f.click("core.settings-tab.theme", "theme:"+c.Press)
		if selected := selectedSwatches(themeSwatches(t, f)); !slices.Equal(selected, []string{c.Selected}) {
			t.Fatalf("%s: the selected swatches are %q, want %s", c.Name, selected, c.Selected)
		}
		if got := stored.common["theme"]; got != c.Selected {
			t.Fatalf("%s: the stored theme is %v, want %s", c.Name, got, c.Selected)
		}
	}
}

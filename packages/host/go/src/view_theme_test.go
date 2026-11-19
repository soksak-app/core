package host

import (
	"encoding/json"
	"reflect"
	"testing"
)

// A view that the host creates receives, before its page loads, the document-start script that sets window.sokTheme to the frozen theme
// current at creation, so the first page script reads the tokens. The page of a real view reports what its first script reads.
// contract: view.theme.first-script
func TestViewCreationAddsTheThemeScriptBeforeTheLoad(t *testing.T) {
	theme := Theme{Scheme: "dark", Tokens: map[string]string{"surface": "#101010"}}
	opened := realViewProbe(t, theme, nullOriginStart()).waitCall(t, "probe.opened")
	want := map[string]any{"scheme": "dark", "tokens": map[string]any{"surface": "#101010"}}
	if !reflect.DeepEqual(opened["theme"], want) {
		t.Fatalf("the first script of the page read the theme %v, want %v", opened["theme"], want)
	}
}

// The theme script is the frozen value of the theme, as JSON.
// contract: view.theme.first-script
func TestThemeScriptFreezesTheThemeValue(t *testing.T) {
	theme := ViewTheme{Scheme: "dark", Tokens: map[string]string{"surface": "#101010"}}
	want := `window.sokTheme = Object.freeze({"scheme":"dark","tokens":{"surface":"#101010"}});`
	got, err := themeScript(theme)
	if err != nil {
		t.Fatalf("theme script: %v", err)
	}
	if got != want {
		t.Fatalf("theme script %q, want %q", got, want)
	}
}

// The theme of setTheme carries the surfaces member, so a theme without it is refused with the text of the Rust host
// (docs/spec/native-surfaces.md#view-surfaces).
// contract: view.theme.surfaces
func TestSetThemeRefusesAThemeWithoutSurfaces(t *testing.T) {
	for _, c := range []struct{ raw, want string }{
		{`{"scheme":"dark","tokens":{}}`, "argument theme.surfaces is missing"},
		{`{"scheme":"dark","tokens":{},"surfaces":{"tab-1":"#101010"}}`, "argument theme.surfaces.tab-1 must be an object, not a string"},
	} {
		_, err := argument[Theme]("theme", json.RawMessage(c.raw))
		if err == nil || err.Error() != c.want {
			t.Fatalf("setTheme %s gave the error %v, want %q", c.raw, err, c.want)
		}
	}
}

// A view receives the theme of its surface: the tokens of the window with the tokens that its card replaces, and a surface that no card
// gives a token receives the tokens of the window.
// contract: view.theme.surfaces
func TestTheThemeOfASurfaceReplacesTheTokensOfItsCard(t *testing.T) {
	theme := Theme{Scheme: "dark", Tokens: map[string]string{"--bg": "#101117", "--card": "#191b24"},
		Surfaces: map[string]map[string]string{"tab-1": {"--card": "#242133"}}}
	for surface, want := range map[string]string{
		"tab-1": `window.sokTheme = Object.freeze({"scheme":"dark","tokens":{"--bg":"#101117","--card":"#242133"}});`,
		"tab-2": `window.sokTheme = Object.freeze({"scheme":"dark","tokens":{"--bg":"#101117","--card":"#191b24"}});`,
	} {
		got, err := themeScript(theme.ForSurface(surface))
		if err != nil || got != want {
			t.Fatalf("theme script of %s %q (%v), want %q", surface, got, err, want)
		}
	}
}

// A theme change posts the theme message only to the views whose theme changed.
// contract: view.theme.surfaces
func TestAThemeChangeNamesOnlyTheViewsWhoseThemeChanged(t *testing.T) {
	before := Theme{Scheme: "dark", Tokens: map[string]string{"--card": "#191b24"}, Surfaces: map[string]map[string]string{}}
	after := Theme{Scheme: "dark", Tokens: map[string]string{"--card": "#191b24"},
		Surfaces: map[string]map[string]string{"tab-1": {"--card": "#242133"}}}
	if got := changedViewThemes(before, after, []string{"tab-1", "tab-2"}); !reflect.DeepEqual(got, []string{"tab-1"}) {
		t.Fatalf("the change names the views %v, want [tab-1]", got)
	}
	if got := changedViewThemes(after, after, []string{"tab-1", "tab-2"}); len(got) != 0 {
		t.Fatalf("the same theme names the views %v, want none", got)
	}
}

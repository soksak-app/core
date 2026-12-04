package host

import (
	"encoding/json"
	"testing"
)

// themeWindow is a window of a test that records the themes that the host emits to it.
type themeWindow struct {
	frontendNumbered
	themes []Theme
}

func (w *themeWindow) Emit(name string, data ...any) {
	if name == "theme" {
		w.themes = append(w.themes, data[0].(Theme))
	}
}

// The theme that the page sets is the answer of the next theme query and is emitted to the pages once; a theme without tokens is
// held with an empty token map, so its query answers an object (docs/spec/native-surfaces.md#view-surfaces).
func TestASetThemeIsAnsweredAndEmittedWithItsTokens(t *testing.T) {
	previous := framework
	framework = pagelessFramework{}
	t.Cleanup(func() { framework = previous })
	window := &themeWindow{}
	s := &Surfaces{window: window, documents: NewDocuments()}
	if err := s.SetTheme(Theme{Scheme: "dark"}); err != nil {
		t.Fatal(err)
	}
	text, err := json.Marshal(s.Theme())
	if err != nil {
		t.Fatal(err)
	}
	if string(text) != `{"scheme":"dark","tokens":{}}` {
		t.Fatalf("the theme query answers %s, want the scheme dark with an empty token map", text)
	}
	if len(window.themes) != 1 || window.themes[0].Scheme != "dark" {
		t.Fatalf("the window received the themes %v, want one dark theme", window.themes)
	}
	light := Theme{Scheme: "light", Tokens: map[string]string{"surface": "#ffffff"}}
	if err := s.SetTheme(light); err != nil {
		t.Fatal(err)
	}
	if got := s.Theme(); got.Scheme != "light" || got.Tokens["surface"] != "#ffffff" {
		t.Fatalf("the theme query answers %+v after the second set, want %+v", got, light)
	}
}

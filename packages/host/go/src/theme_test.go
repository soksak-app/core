package host

import (
	"encoding/json"
	"os"
	"path/filepath"
	"reflect"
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

// The theme that the page sets is the answer of the next theme query and is emitted to the pages once
// (docs/spec/native-surfaces.md#view-surfaces).
// contract: view.theme.query-answers-the-held-theme
func TestASetThemeIsAnsweredAndEmittedWithItsTokens(t *testing.T) {
	previous := framework
	framework = pagelessFramework{}
	t.Cleanup(func() { framework = previous })
	window := &themeWindow{}
	s := &Surfaces{window: window, documents: NewDocuments()}
	if err := s.SetTheme(Theme{Scheme: "dark", Tokens: map[string]string{}}); err != nil {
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

// A theme without tokens is refused and leaves the held theme and the pages as they were, so no theme query answers a theme
// whose tokens the page did not send (docs/spec/native-surfaces.md#view-surfaces).
// contract: view.theme.set-argument
func TestASetThemeWithoutTokensIsRefused(t *testing.T) {
	previous := framework
	framework = pagelessFramework{}
	t.Cleanup(func() { framework = previous })
	window := &themeWindow{}
	held := Theme{Scheme: "light", Tokens: map[string]string{"surface": "#ffffff"}}
	s := &Surfaces{window: window, documents: NewDocuments(), theme: held}
	if err := s.SetTheme(Theme{Scheme: "dark"}); err == nil || err.Error() != "argument theme.tokens is missing" {
		t.Fatalf("a theme without tokens gives %v, want the error argument theme.tokens is missing", err)
	}
	if got := s.Theme(); got.Scheme != held.Scheme || len(got.Tokens) != 1 || got.Tokens["surface"] != "#ffffff" {
		t.Fatalf("the theme query answers %+v after the refusal, want %+v", got, held)
	}
	if len(window.themes) != 0 {
		t.Fatalf("the window received the themes %v after the refusal, want none", window.themes)
	}
}

// The theme argument of setTheme of each case of docs/spec/cases/theme-arguments.json is held as it was sent or refused with the
// text of the case, as the Rust host reads it.
// contract: view.theme.set-argument
func TestTheThemeArgumentOfEachCase(t *testing.T) {
	text, err := os.ReadFile(filepath.Join("..", "..", "..", "..", "docs", "spec", "cases", "theme-arguments.json"))
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Cases []struct {
			Name  string
			Theme json.RawMessage
			Error *string
		}
	}
	if err := json.Unmarshal(text, &file); err != nil {
		t.Fatal(err)
	}
	for _, c := range file.Cases {
		theme, err := argument[Theme]("theme", c.Theme)
		if c.Error != nil {
			if err == nil || err.Error() != *c.Error {
				t.Errorf("%s: read with %v, want the error %q", c.Name, err, *c.Error)
			}
			continue
		}
		if err != nil {
			t.Errorf("%s: refused with %v", c.Name, err)
			continue
		}
		var got, want any
		held, err := json.Marshal(theme)
		if err != nil {
			t.Fatal(err)
		}
		if err := json.Unmarshal(held, &got); err != nil {
			t.Fatal(err)
		}
		if err := json.Unmarshal(c.Theme, &want); err != nil {
			t.Fatal(err)
		}
		if !reflect.DeepEqual(got, want) {
			t.Errorf("%s: held %s, want %s", c.Name, held, c.Theme)
		}
	}
}

// Theme query, setting, and delivery to the page.

package host

import (
	"encoding/json"
	"fmt"
	"maps"
	"reflect"
)

// Theme is the theme of the main page. The host passes it to the pages that it provides. Surfaces maps a surface id to the tokens
// that the card of the surface replaces, such as the card background --card of a tinted party card
// (docs/spec/native-surfaces.md#view-surfaces).
type Theme struct {
	Scheme   string                       `json:"scheme"`
	Tokens   map[string]string            `json:"tokens"`
	Surfaces map[string]map[string]string `json:"surfaces"`
}

// ViewTheme is the theme of one view surface, {scheme, tokens}: the view reads it as window.sokTheme and in the theme message.
type ViewTheme struct {
	Scheme string            `json:"scheme"`
	Tokens map[string]string `json:"tokens"`
}

// ForSurface returns the theme of the view of surface: the tokens of the window with the tokens that the card of the surface replaces.
func (t Theme) ForSurface(surface string) ViewTheme {
	tokens := maps.Clone(t.Tokens)
	if tokens == nil {
		tokens = map[string]string{}
	}
	maps.Copy(tokens, t.Surfaces[surface])
	return ViewTheme{Scheme: t.Scheme, Tokens: tokens}
}

// changedViewThemes returns the surfaces, in their order, whose view theme differs between the themes before and after.
func changedViewThemes(before, after Theme, surfaces []string) []string {
	var changed []string
	for _, surface := range surfaces {
		if !reflect.DeepEqual(before.ForSurface(surface), after.ForSurface(surface)) {
			changed = append(changed, surface)
		}
	}
	return changed
}

// Theme returns the current theme. The page calls it once after it loads and receives later changes through the theme
// event.
func (s *Surfaces) Theme() Theme {
	s.mu.Lock()
	defer s.mu.Unlock()
	return s.theme
}

// SetTheme records the theme and publishes it to the open pages. The main page calls it when the theme is selected and not at every
// render.
func (s *Surfaces) SetTheme(theme Theme) error {
	// If a theme without tokens were left as it is, the next Theme call would return JSON null,
	// and a page that receives it would stop while iterating over the tokens.
	if theme.Tokens == nil {
		theme.Tokens = map[string]string{}
	}
	if theme.Surfaces == nil {
		theme.Surfaces = map[string]map[string]string{}
	}
	s.mu.Lock()
	before := s.theme
	s.theme = theme
	s.mu.Unlock()
	if framework.MainPage() {
		var err error
		mainThreadStep(func() { err = system.ConfigureMainWindow(s.window.NativeWindow(), theme.Scheme == "dark") })
		if err != nil {
			return err
		}
	}
	mainThreadStep(func() {
		for _, document := range s.documents.All() {
			system.SetDocumentAppearance(document, theme.Scheme == "dark")
		}
	})
	s.Emit("theme", theme)
	// A view receives the theme after its ready message, so only the views with a ready document are posted to, and only those
	// whose theme changed.
	s.postThemeToViews(before)
	return nil
}

// themeScript returns the document-start script that sets window.sokTheme to the frozen theme value {scheme, tokens} of the view, which
// the first page script of a view reads (docs/spec/native-surfaces.md#view-surfaces).
func themeScript(theme ViewTheme) (string, error) {
	text, err := json.Marshal(theme)
	if err != nil {
		return "", fmt.Errorf("theme cannot be serialized: %w", err)
	}
	return "window.sokTheme = Object.freeze(" + string(text) + ");", nil
}

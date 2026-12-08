// Theme query, setting, and delivery to the page.

package host

import (
	"encoding/json"
	"errors"
	"fmt"
)

// Theme is the theme of the main page. The host passes it to the pages that it provides.
type Theme struct {
	Scheme string            `json:"scheme"`
	Tokens map[string]string `json:"tokens"`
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
	// A theme requires its tokens (docs/spec/native-surfaces.md#view-surfaces). The argument decoder refuses a call without them,
	// and a Go caller that passes a nil map is refused with the same text, as the Rust Theme cannot be built without them.
	if theme.Tokens == nil {
		return errors.New("argument theme.tokens is missing")
	}
	s.mu.Lock()
	s.theme = theme
	s.mu.Unlock()
	if framework.MainPage() {
		var err error
		mainThreadStep(func() { err = system.ConfigureMainWindow(s.window.NativeWindow(), theme.Scheme == "dark") })
		if err != nil {
			return err
		}
	}
	// The window buttons that a framework draws take the scheme of the page, which the system appearance does not give.
	if buttons := framework.WindowButtons(); buttons != nil {
		mainThreadStep(func() { buttons.SetDark(s.window, theme.Scheme == "dark") })
	}
	mainThreadStep(func() {
		for _, document := range s.documents.All() {
			system.SetDocumentAppearance(document, theme.Scheme == "dark")
		}
	})
	s.Emit("theme", theme)
	// A view receives the theme after its ready message, so only the views with a ready document are posted to.
	s.postThemeToViews()
	return nil
}

// themeScript returns the document-start script that sets window.sokTheme to the frozen theme value {scheme, tokens}, which the
// first page script of a view reads (docs/spec/native-surfaces.md#view-surfaces).
func themeScript(theme Theme) (string, error) {
	text, err := json.Marshal(theme)
	if err != nil {
		return "", fmt.Errorf("theme cannot be serialized: %w", err)
	}
	return "window.sokTheme = Object.freeze(" + string(text) + ");", nil
}

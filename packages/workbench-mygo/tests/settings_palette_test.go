package workbench_test

import (
	"strings"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// The palette of the shell refuses a theme whose mode lacks a color token: the error names the token, the theme and the mode, and no
// palette is returned with a zero color in its place.
func TestThePaletteRefusesAColorTheThemeDoesNotDeclare(t *testing.T) {
	store, err := workbench.NewSettingsStore(nil, nil)
	if err != nil {
		t.Fatal(err)
	}
	name, _ := store.Value("theme").(string)
	theme, err := store.Catalog.Theme(name)
	if err != nil {
		t.Fatal(err)
	}
	delete(theme.Dark, "bg4")
	_, err = store.Palette()
	if err == nil {
		t.Fatal("the palette returned no error for a color that the theme does not declare")
	}
	for _, want := range []string{"bg4", name, "dark"} {
		if !strings.Contains(err.Error(), want) {
			t.Errorf("error %q does not name %q", err, want)
		}
	}
}

// The palette of mygo comes from one builder, which the default palette and the palette of the settings both use
// (docs/spec/settings.md#theme).
package workbench_test

import (
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// The default palette is the palette that PaletteOf builds for the first theme in dark mode with its shape values, and PaletteOf builds
// the light mode of the same theme from the light colors.
func TestThePaletteOfBuildsTheModesOfOneTheme(t *testing.T) {
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	catalog, err := workbench.ReadSettingsCatalog()
	if err != nil {
		t.Fatal(err)
	}
	theme := catalog.Themes[0]
	name := theme.Name
	def, err := declared.DefaultPalette()
	if err != nil {
		t.Fatal(err)
	}
	dark, err := declared.PaletteOf(theme, "dark", float64(def.Radius), float64(def.Gap))
	if err != nil {
		t.Fatal(err)
	}
	if dark != def {
		t.Fatalf("PaletteOf in dark mode is %+v, the default palette is %+v", dark, def)
	}
	light, err := declared.PaletteOf(theme, "light", float64(def.Radius), float64(def.Gap))
	if err != nil {
		t.Fatal(err)
	}
	if want := themeToken(t, name, "light", "fg"); light.Fg.R != want.R || light.Fg.G != want.G || light.Fg.B != want.B {
		t.Fatalf("PaletteOf in light mode has the text color %v, want the light fg of %s", light.Fg, name)
	}
}

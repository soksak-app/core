package adapter_test

import (
	"os"
	"testing"
	"testing/fstest"

	"github.com/egoist/mygo/ui"

	adapter "github.com/soksak-app/core/packages/host/mygo/src"
)

// monoAdvanceOfM is the advance of M in JetBrains Mono at 1000 pt, in points: 600 of the 1000 units of the em.
const monoAdvanceOfM = 600

// d2CodingAdvanceOfA is the advance of A in D2Coding at 1000 pt, in points: the half of the em.
const d2CodingAdvanceOfA = 500

// measureM is the width of M at 1000 pt in family, measured by the text measuring call of the mygo ui context.
func measureM(t *testing.T, family string) float32 {
	t.Helper()
	return measureText(t, "M", family)
}

// measureA is the width of A at 1000 pt in family, measured by the text measuring call of the mygo ui context.
func measureA(t *testing.T, family string) float32 {
	t.Helper()
	return measureText(t, "A", family)
}

// measureText is the width of text at 1000 pt in family, measured by the text measuring call of the mygo ui context.
func measureText(t *testing.T, text, family string) float32 {
	t.Helper()
	var width float32
	tester := ui.NewTester(func(c *ui.Context) {
		width, _ = c.MeasureText(0, ui.Span{Text: text, Size: 1000, Font: family})
	}, 100, 100)
	tester.Frame()
	return width
}

// The startup registers both bundled families with the framework, which draws a registered family from its own descriptors before a
// system family of the same name (internal/text/coretext_darwin.go: a registered family resolves first). The measurement follows the
// registration, because the framework caches the face of a family from its first measurement.
func TestTheStartupRegistersBothBundledFamiliesWithTheFramework(t *testing.T) {
	assets := fstest.MapFS{}
	for _, name := range []string{"JetBrainsMono-Regular.ttf", "D2Coding-Regular.ttf"} {
		data, err := os.ReadFile("../src/frontend/fonts/" + name)
		if err != nil {
			t.Fatal(err)
		}
		assets["frontend/fonts/"+name] = &fstest.MapFile{Data: data}
	}
	if err := adapter.RegisterBundledFonts(assets); err != nil {
		t.Fatal(err)
	}
	registered := map[string]bool{}
	for _, family := range ui.FontFamilies() {
		if family.Registered {
			registered[family.Name] = true
		}
	}
	for _, want := range []string{"JetBrains Mono", "D2Coding"} {
		if !registered[want] {
			t.Errorf("the family %s is not registered with the framework; the registered families are %v", want, registered)
		}
	}
	if got := measureM(t, "JetBrains Mono"); got != monoAdvanceOfM {
		t.Errorf("the advance of M in JetBrains Mono is %v, want %v", got, monoAdvanceOfM)
	}
	if got := measureA(t, "D2Coding"); got != d2CodingAdvanceOfA {
		t.Errorf("the advance of A in D2Coding is %v, want %v", got, d2CodingAdvanceOfA)
	}
}

// A frontend without frontend/fonts registers no font, so the host refuses it with an error instead of starting with the system fonts.
func TestRegisterBundledFontsRefusesAFrontendWithoutFonts(t *testing.T) {
	assets := fstest.MapFS{"frontend/index.html": &fstest.MapFile{Data: []byte("")}}
	if err := adapter.RegisterBundledFonts(assets); err == nil {
		t.Fatal("RegisterBundledFonts registered no font from a frontend without frontend/fonts, and reported no error")
	}
}

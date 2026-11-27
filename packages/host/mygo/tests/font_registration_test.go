package adapter_test

import (
	"os"
	"testing"

	"github.com/egoist/mygo/ui"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	// The import installs the native provider of the mygo host before the platform is used.
	_ "github.com/soksak-app/core/packages/host/mygo/src"
)

// jetBrainsMonoFile is the bundled JetBrains Mono Regular file that the frontend stages under fonts/.
const jetBrainsMonoFile = "../../../workbench/fonts/JetBrainsMono-Regular.ttf"

// jetBrainsMonoFamily is the first family of the font stack of the mono-jet font setting.
const jetBrainsMonoFamily = "JetBrains Mono"

// monoAdvanceOfM is the advance of M in units of em for JetBrains Mono at 1000 pt, in points.
const monoAdvanceOfM = 600

// measureM is the width of M at 1000 pt in family, measured by the text measuring call of the mygo ui context.
func measureM(t *testing.T, family string) float32 {
	t.Helper()
	var width float32
	tester := ui.NewTester(func(c *ui.Context) {
		width, _ = c.MeasureText(0, ui.Span{Text: "M", Size: 1000, Font: family})
	}, 100, 100)
	tester.Frame()
	return width
}

// The bundled font draws with its own advance once the platform registers its file. The measurement runs after the registration,
// because the mygo ui caches the face that a family resolved to at its first measurement; the host registers the bundled fonts
// before any window measures text (packages/host/mygo/src/host.go).
func TestTheBundledJetBrainsMonoMeasuresItsAdvanceAfterRegistration(t *testing.T) {
	current, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	data, err := os.ReadFile(jetBrainsMonoFile)
	if err != nil {
		t.Fatal(err)
	}
	if err := current.RegisterFont(data); err != nil {
		t.Fatal(err)
	}
	if after := measureM(t, jetBrainsMonoFamily); after != monoAdvanceOfM {
		t.Fatalf("the advance of M in %s after registration is %v, want %v", jetBrainsMonoFamily, after, monoAdvanceOfM)
	}
}

package adapter_test

// Checks the title bar of the windows of the mygo framework adapter on a system where mygo draws their window buttons over the first
// row of the page (src/window_buttons.go, docs/spec/hosts.md#window-buttons).

import (
	"testing"

	host "github.com/soksak-app/core/packages/host/go/src"
	adapterplatform "github.com/soksak-app/core/packages/host/mygo/src/platform"
	"github.com/soksak-app/core/packages/host/mygo/tests/support"
)

// The window buttons that mygo draws fill the title bar at the height of the first row that the host sets, the window controls are
// the region that they take at the right end of that row, and the buttons take the scheme of the theme of the page. The framework
// gives the title bar exactly on a system whose layer registered the window buttons of mygo, which the Windows layer does
// (tests/platform/windows/window_buttons_test.go); on another system the title bar belongs to the layer of the host.
// contract: mygo.framework.window-buttons-fill-the-title-bar
func TestTheWindowButtonsFillTheTitleBarAtTheHeightOfTheRow(t *testing.T) {
	framework, _, window := support.Open(t, "buttons")
	buttons := framework.WindowButtons()
	if drawn := adapterplatform.DrawsWindowButtons(); (buttons != nil) != drawn {
		t.Fatalf("the mygo framework gives the title bar %v while the layer of this system registered the window buttons %v", buttons != nil, drawn)
	}
	if buttons == nil {
		t.Skip("mygo draws no window buttons on this system, so the title bar belongs to the layer of the host")
	}
	for _, height := range []float64{52, 38} {
		var row float64
		var controls host.Rect
		framework.Step(func() {
			buttons.SetTitlebarHeight(window, height)
			row = buttons.TitlebarHeight(window)
			controls = buttons.WindowControls(window)
		})
		width, _ := window.ContentSize()
		if row != height {
			t.Errorf("the title bar is %v after the set of %v", row, height)
		}
		if want := (host.Rect{X: width - 138, W: 138, H: height}); controls != want {
			t.Errorf("the window controls are %+v at the height %v, want three buttons 46 wide at the right end of the row, %+v", controls, height, want)
		}
		if got := window.Window().TitleBar().Height; float64(got) != height {
			t.Errorf("the mygo window has a title bar of %d after the set of %v", got, height)
		}
	}
	// The scheme of the buttons follows the page; the fork checks the glyphs that it draws in each scheme (TestWindowButtonsTheme).
	framework.Step(func() { buttons.SetDark(window, true) })
	framework.Step(func() { buttons.SetDark(window, false) })
}

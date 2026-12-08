//go:build windows

// Package system_test holds the tests of the mygo framework adapter that hold only on Windows, where mygo draws the window buttons
// of its windows over the first row of the page (docs/spec/hosts.md#window-buttons).
package system_test

import (
	"testing"

	host "github.com/soksak-app/core/packages/host/go/src"
	"github.com/soksak-app/core/packages/host/mygo/tests/support"
)

func TestMain(m *testing.M) { support.Main(m, nil, func() {}) }

// The window buttons that mygo draws fill the title bar at the height of the first row that the host sets, the window controls are
// the region that they take at the right end of that row, and the buttons take the scheme of the theme of the page.
// contract: mygo.framework.window-buttons-fill-the-title-bar
func TestTheWindowButtonsFillTheTitleBarAtTheHeightOfTheRow(t *testing.T) {
	framework, _, window := support.Open(t, "buttons")
	buttons := framework.WindowButtons()
	if buttons == nil {
		t.Fatal("the mygo framework leaves the title bar of its windows to the operating system layer on Windows")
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

package adapter

import (
	"math"

	"github.com/egoist/mygo"

	host "github.com/soksak-app/core/packages/host/go/src"
)

// windowButtons is the title bar of the mygo windows on a system where mygo draws their window buttons over the first row of the
// page (docs/spec/hosts.md#window-buttons): the buttons fill the title bar, whose height the host sets to the first row, and take
// the scheme of the theme of the page. The host calls each method on the main thread with a window of this framework.
type windowButtons struct{}

// TitlebarHeight is the height of the title bar that the buttons take, 0 in full screen, where mygo hides them.
func (windowButtons) TitlebarHeight(window host.Frontend) float64 {
	return float64(window.(*Frontend).window.TitleBar().Height)
}

// SetTitlebarHeight sets the title bar to height, which the host checked; a title bar height of mygo is whole logical pixels, and the
// first row is too.
func (windowButtons) SetTitlebarHeight(window host.Frontend, height float64) {
	window.(*Frontend).window.SetTitleBarHeight(int(math.Round(height)))
}

// WindowControls is the region of the buttons at the right end of the title bar, which mygo reports as the width that they take
// from the right edge of the window, and the empty region in full screen, where mygo hides them.
func (windowButtons) WindowControls(window host.Frontend) host.Rect {
	frontend := window.(*Frontend)
	bar := frontend.window.TitleBar()
	if bar.Right == 0 {
		return host.Rect{}
	}
	// silent: the height of the content is not part of the area of the window buttons, which lie at the right end of the title bar.
	width, _ := frontend.ContentSize()
	return host.Rect{X: width - float64(bar.Right), W: float64(bar.Right), H: float64(bar.Height)}
}

// SetDark draws the buttons for a page in the dark or the light scheme, whatever the appearance of the system.
func (windowButtons) SetDark(window host.Frontend, dark bool) {
	scheme := mygo.ThemeLight
	if dark {
		scheme = mygo.ThemeDark
	}
	window.(*Frontend).window.SetWindowButtonsTheme(scheme)
}

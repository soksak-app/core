//go:build windows

package windows

import (
	"testing"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// contract: platform.windows.layout.observer-without-transactions
func TestTheLayoutObserverIsRegisteredWithoutTransactions(t *testing.T) {
	holdDesktop(t)
	called := false
	note := func(platform.Window) { called = true }
	if err := (implementation{}).ObserveLayout(note, note); err != nil {
		t.Fatal(err)
	}
	if err := (implementation{}).BeginLayout(topLevelWindow(t), 1, func(bool) {}); err == nil {
		t.Fatal("a layout transaction began on Windows")
	}
	if called {
		t.Fatal("the observer ran without a layout transaction")
	}
}

// contract: platform.windows.presentation.waits-need-a-main-web-view
func TestThePresentationWaitsNeedAMainWebView(t *testing.T) {
	holdDesktop(t)
	window := topLevelWindow(t)
	if err := (implementation{}).AfterPresentation(window, func() { t.Error("a wait without a main web view ended") }); err == nil {
		t.Fatal("a presentation wait started without a main web view")
	}
	if err := (implementation{}).AfterDrawn(window, 1, func(error) { t.Error("a wait without a main web view ended") }); err == nil {
		t.Fatal("a drawing wait started without a main web view")
	}
	if _, err := (implementation{}).MainPresentation(window); err == nil {
		t.Fatal("a presentation was made without a main web view")
	}
}

// contract: platform.windows.presentation.settled-wait-takes-the-presentation
func TestTheSettledWaitTakesTheMainPresentation(t *testing.T) {
	holdDesktop(t)
	window := uintptr(0x7005)
	var controller byte
	registerTestWebview(t, window, unsafe.Pointer(&controller))
	if err := (implementation{}).SetMainWebview(platform.Window(window)); err != nil {
		t.Fatal(err)
	}
	present, err := (implementation{}).MainPresentation(platform.Window(window))
	if err != nil {
		t.Fatal(err)
	}
	presentations.Lock()
	_, held := presentations.of[present]
	presentations.Unlock()
	if !held {
		t.Fatal("the presentation is not held for its owner")
	}
	if err := (implementation{}).AfterSettled(platform.Window(window), present, func(float64, error) {}); err == nil {
		t.Fatal("the settled wait ran on Windows")
	}
	presentations.Lock()
	_, held = presentations.of[present]
	presentations.Unlock()
	if held {
		t.Fatal("the settled wait did not release the presentation")
	}
}

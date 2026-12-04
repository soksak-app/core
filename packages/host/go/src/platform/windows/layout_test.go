//go:build windows

package windows

import (
	"testing"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// contract: platform.windows.layout.observer-without-transactions
func TestTheLayoutObserverIsRegisteredWithoutTransactions(t *testing.T) {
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

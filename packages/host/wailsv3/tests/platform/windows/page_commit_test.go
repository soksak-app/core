//go:build windows

package windows

import (
	"testing"

	"github.com/wailsapp/wails/v3/pkg/events"

	adapterplatform "github.com/soksak-app/core/packages/host/wailsv3/src/platform"
	// The Windows layer registers itself in the init of its package.
	_ "github.com/soksak-app/core/packages/host/wailsv3/src/platform/windows"
)

// Wails sends no event at the commit of a navigation on Windows, so the Windows layer names the completion of the navigation of the
// WebView2, which follows its commit.
// contract: wailsv3.windows.page-commit-is-the-navigation-completion
func TestTheWindowsLayerNamesTheCompletionOfTheNavigationOfTheWebView(t *testing.T) {
	layer, err := adapterplatform.Current()
	if err != nil {
		t.Fatal(err)
	}
	if got, want := layer.PageCommitEvent(), events.Windows.WebViewNavigationCompleted; got != want {
		t.Fatalf("the commit of the page is the Wails event %d, want %d", got, want)
	}
}

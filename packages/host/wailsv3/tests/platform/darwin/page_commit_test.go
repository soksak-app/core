//go:build darwin

package darwin

import (
	"testing"

	"github.com/wailsapp/wails/v3/pkg/events"

	adapterplatform "github.com/soksak-app/core/packages/host/wailsv3/src/platform"
	// The macOS layer registers itself in the init of its package.
	_ "github.com/soksak-app/core/packages/host/wailsv3/src/platform/darwin"
)

// Wails reports the commit of a navigation of the WKWebView of a window only with the macOS event, so the macOS layer names that
// event for the commit of the page.
// contract: wailsv3.darwin.page-commit-is-the-navigation-commit
func TestTheMacOSLayerNamesTheCommitOfTheNavigationOfTheWebView(t *testing.T) {
	layer, err := adapterplatform.Current()
	if err != nil {
		t.Fatal(err)
	}
	if got, want := layer.PageCommitEvent(), events.Mac.WebViewDidCommitNavigation; got != want {
		t.Fatalf("the commit of the page is the Wails event %d, want %d", got, want)
	}
}

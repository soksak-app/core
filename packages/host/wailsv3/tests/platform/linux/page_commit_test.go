//go:build linux

package linux

import (
	"testing"

	"github.com/wailsapp/wails/v3/pkg/events"

	adapterplatform "github.com/soksak-app/core/packages/host/wailsv3/src/platform"
	// The Linux layer registers itself in the init of its package.
	_ "github.com/soksak-app/core/packages/host/wailsv3/src/platform/linux"
)

// Wails reports the commit of a load of the WebKitGTK web view of a window only with the Linux event, so the Linux layer names
// that event for the commit of the page.
// contract: wailsv3.linux.page-commit-is-the-load-commit
func TestTheLinuxLayerNamesTheCommitOfTheLoadOfTheWebView(t *testing.T) {
	layer, err := adapterplatform.Current()
	if err != nil {
		t.Fatal(err)
	}
	if got, want := layer.PageCommitEvent(), events.Linux.WindowLoadCommitted; got != want {
		t.Fatalf("the commit of the page is the Wails event %d, want %d", got, want)
	}
}

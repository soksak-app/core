//go:build windows

package windows

// The core root and the view import map of the views (docs/spec/plugin-processes.md, rule 4). The application sets both at its
// start. The core root answers only the requests of a view, with the plugin of its view configuration, and the import map goes
// into the page of a view; Windows creates no view yet (CreateDocument returns "not implemented on windows"), so the platform
// stores both for the resource request handler of the WebView2 of a view.

import (
	"errors"
	"sync"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// coreRoot is the resolver of the core root and the view import map. The application sets them at its start, and they stay for
// the process.
var coreRoot struct {
	sync.Mutex
	resolve   platform.CoreRootResolver
	importMap *string
}

// SetCoreRoot registers the resolver of the core root; a second registration is refused.
func (implementation) SetCoreRoot(resolve platform.CoreRootResolver) error {
	coreRoot.Lock()
	defer coreRoot.Unlock()
	if coreRoot.resolve != nil {
		return errors.New("the core root resolver is already set")
	}
	coreRoot.resolve = resolve
	return nil
}

// SetViewImportMap sets the view import map that the page of each view receives.
func (implementation) SetViewImportMap(text string) error {
	coreRoot.Lock()
	defer coreRoot.Unlock()
	coreRoot.importMap = &text
	return nil
}

//go:build windows

package windows

// The core root and the view import map of the views (docs/spec/plugin-processes.md, rule 4), and the addresses of the web views of
// the regions and the views (docs/spec/native-host.md#application-addresses). The application sets the core root and the map at its
// start. The core root answers only the requests of a view, with the plugin of its view configuration, and the import map goes
// into the page of a view; Windows creates no view yet (CreateDocument returns "not implemented on windows"), so the platform
// stores both for the resource request handler of the WebView2 of a view.
//
// WebView2 refuses a cross-origin request of a scheme other than http and https, so a web view takes each address
// soksak://<owner>/<path> that the host names at http://soksak.<owner>.localhost/<path>, which keeps one origin for each owner on a
// loopback name.

import (
	"encoding/json"
	"errors"
	"strings"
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

// SetViewImportMap sets the view import map that the page of each view receives, with each specifier at the address that a web view
// takes for it.
func (implementation) SetViewImportMap(text string) error {
	var read struct {
		Imports map[string]string `json:"imports"`
	}
	if err := json.Unmarshal([]byte(text), &read); err != nil || read.Imports == nil {
		return errors.New("the view import map is not a JSON object of string imports")
	}
	for specifier, address := range read.Imports {
		read.Imports[specifier] = webAddress(address)
	}
	given, err := json.Marshal(read)
	if err != nil {
		return err
	}
	coreRoot.Lock()
	defer coreRoot.Unlock()
	kept := string(given)
	coreRoot.importMap = &kept
	return nil
}

// The scheme of the addresses that the host names, and the parts of the address at which a web view takes them.
const (
	soksakScheme    = "soksak://"
	localHostScheme = "http://"
	localHostStart  = "soksak."
	localHostEnd    = ".localhost"
)

// webAddress returns the address that a web view takes for address: http://soksak.<owner>.localhost/<path> for
// soksak://<owner>/<path>, with its path, its query and its fragment unchanged, and every other address unchanged.
func webAddress(address string) string {
	rest, found := strings.CutPrefix(address, soksakScheme)
	if !found {
		return address
	}
	end := strings.IndexAny(rest, "/?#")
	if end < 0 {
		end = len(rest)
	}
	owner, tail := rest[:end], rest[end:]
	if !strings.HasPrefix(tail, "/") {
		tail = "/" + tail
	}
	return localHostScheme + localHostStart + owner + localHostEnd + tail
}

// ownerOfRequest returns the owner and the path of a request of a web view at http://soksak.<owner>.localhost/<path>, without its
// query and its fragment. A request of another scheme or another host names no owner and returns two empty texts.
func ownerOfRequest(address string) (owner, path string) {
	rest, found := strings.CutPrefix(address, localHostScheme)
	if !found {
		return "", ""
	}
	end := strings.IndexAny(rest, "/?#")
	if end < 0 {
		end = len(rest)
	}
	host, tail := rest[:end], rest[end:]
	name, found := strings.CutPrefix(host, localHostStart)
	if !found {
		return "", ""
	}
	if name, found = strings.CutSuffix(name, localHostEnd); !found || name == "" {
		return "", ""
	}
	if cut := strings.IndexAny(tail, "?#"); cut >= 0 {
		tail = tail[:cut]
	}
	if tail == "" {
		tail = "/"
	}
	return name, tail
}

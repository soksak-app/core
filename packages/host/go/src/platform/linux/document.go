//go:build linux

package linux

// The core root and the view import map of the native view handler (host_api_document.h). The documents of the surfaces are not
// implemented on Linux (unsupported.go).

import (
	"errors"
	"fmt"
	"os"
	"sync"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

var (
	coreRootSet            func(context uintptr)
	coreRootBufferCreate   func(length uintptr) unsafe.Pointer
	mainSpViewImportMapSet func(text string)
)

func init() {
	bind("coreRootSet", &coreRootSet)
	bind("coreRootBufferCreate", &coreRootBufferCreate)
	bind("main_sp_view_import_map_set", &mainSpViewImportMapSet)
}

// coreRoot is the resolver of the core root. The application sets one at its start, and it stays for the process.
var coreRoot struct {
	sync.Mutex
	resolve platform.CoreRootResolver
}

// SetCoreRoot registers the resolver of the core root; a second registration is refused.
func (implementation) SetCoreRoot(resolve platform.CoreRootResolver) error {
	coreRoot.Lock()
	defer coreRoot.Unlock()
	if coreRoot.resolve != nil {
		return errors.New("the core root resolver is already set")
	}
	coreRoot.resolve = resolve
	// The callback reads the one resolver of the process, so the context names nothing.
	coreRootSet(0)
	return nil
}

// SetViewImportMap sets the view import map of the native view handler, which copies the text.
func (implementation) SetViewImportMap(text string) error {
	if err := withoutNul("the view import map", text); err != nil {
		return err
	}
	mainSpViewImportMapSet(text)
	return nil
}

// coreRootServe is the callback core_root_serve: it answers one request of the core root of a view with the resolver of
// SetCoreRoot. It copies the file into a core root buffer (coreRootBufferCreate), which the native scheme releases while it sends
// the file, and gives a copy of the content type that native code frees. It returns false for a path that the resolver does not
// serve.
func coreRootServe(_ uintptr, plugin, urlPath *byte, bytes *unsafe.Pointer, length *uintptr, contentType **byte) bool {
	coreRoot.Lock()
	resolve := coreRoot.resolve
	coreRoot.Unlock()
	if resolve == nil {
		fmt.Fprintln(os.Stderr, "error: core root: a view requested the core root before the resolver was set")
		return false
	}
	path := goString(urlPath)
	data, kind, found := resolve(goString(plugin), path)
	if !found {
		return false
	}
	if err := withoutNul("the content type of "+path, kind); err != nil {
		fmt.Fprintf(os.Stderr, "error: core root: %v\n", err)
		return false
	}
	kindCopy := strdup(kind)
	if kindCopy == nil {
		fmt.Fprintf(os.Stderr, "error: core root: %s: the content type cannot be copied\n", path)
		return false
	}
	// The library writes a buffer that it cannot allocate to the application log.
	buffer := coreRootBufferCreate(uintptr(len(data)))
	if buffer == nil {
		free(unsafe.Pointer(kindCopy))
		return false
	}
	copy(unsafe.Slice((*byte)(buffer), len(data)), data)
	*bytes = buffer
	*length = uintptr(len(data))
	*contentType = kindCopy
	return true
}

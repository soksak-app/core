//go:build windows

package windows

// The soksak scheme of the document regions on Windows (docs/spec/native-surfaces.md#document-regions-on-windows):
// soksak://<plugin>/<path> serves <path> from the installed folder of the plugin whose surface owns the region, as on Linux. The
// environment of every region registers the scheme as secure, with an authority and no other origin that may request it, through an
// ICoreWebView2EnvironmentOptions object of this file (the Go host has no WebView2 SDK, so it implements the options and the
// registration as COM objects), and each region answers the requests of the scheme in WebResourceRequested with a stream of the file,
// so the host holds no whole copy of it. An address of another plugin, a path with an empty, . or .. segment, a segment with a
// backslash or a colon, a bad escape and a missing file answer 404 with an error record that names the address. The binary path of the
// region (document_binary.go) is answered before a file is looked up.

import (
	"net/url"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"sync"
	"syscall"
	"unicode/utf8"
	"unsafe"

	sys "golang.org/x/sys/windows"
)

// documentScheme is the scheme of the plugin documents.
const documentScheme = "soksak"

// schemeAllowedOrigin is the origin that may request the scheme: the documents of the scheme, so a view of soksak://<plugin> requests
// the core root.
const schemeAllowedOrigin = "soksak://*"

// coreOwner is the owner of the core root in the addresses of the scheme.
const coreOwner = "core"

// schemeTargetVersion is the TargetCompatibleBrowserVersion of the options: the WebView2 SDK 1.0.1587.40, the first that made the custom
// scheme registration (ICoreWebView2EnvironmentOptions4) stable, which this file implements.
const schemeTargetVersion = "110.0.1587.40"

// The vtable slots of the scheme (WebView2.h, verified with webview2-com-sys 0.39.1).
const (
	// ICoreWebView2EnvironmentOptions.
	optionsGetAdditionalBrowserArguments = 3

	// ICoreWebView2EnvironmentOptions4.
	options4GetCustomSchemeRegistrations = 3

	// ICoreWebView2CustomSchemeRegistration.
	registrationGetSchemeName            = 3
	registrationGetTreatAsSecure         = 4
	registrationGetAllowedOrigins        = 6
	registrationGetHasAuthorityComponent = 8

	// ICoreWebView2.
	webviewAddWebResourceRequested       = 55
	webviewAddWebResourceRequestedFilter = 57

	// ICoreWebView2Environment.
	environmentCreateWebResourceResponse = 4

	// ICoreWebView2WebResourceRequestedEventArgs and ICoreWebView2WebResourceRequest.
	resourceArgsGetRequest  = 3
	resourceArgsPutResponse = 5
	resourceRequestGetUri   = 3
)

// webResourceContextAll is COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL.
const webResourceContextAll = 0

// resultNotImplemented is E_NOTIMPL, the answer of a setter of the fixed options.
const resultNotImplemented = 0x80004001

var (
	iidEnvironmentOptions       = sys.GUID{Data1: 0x2fde08a8, Data2: 0x1e9a, Data3: 0x4766, Data4: [8]byte{0x8c, 0x05, 0x95, 0xa9, 0xce, 0xb9, 0xd1, 0xc5}}
	iidEnvironmentOptions4      = sys.GUID{Data1: 0xac52d13f, Data2: 0x0d38, Data3: 0x475a, Data4: [8]byte{0x9d, 0xca, 0x87, 0x65, 0x80, 0xd6, 0x79, 0x3e}}
	iidCustomSchemeRegistration = sys.GUID{Data1: 0xd60ac92c, Data2: 0x37a6, Data3: 0x4b26, Data4: [8]byte{0xa3, 0x9e, 0x95, 0xcf, 0xe5, 0x90, 0x47, 0xbb}}

	procCoTaskMemAlloc         = ole32.NewProc("CoTaskMemAlloc")
	procSHCreateStreamOnFileEx = sys.NewLazySystemDLL("shlwapi.dll").NewProc("SHCreateStreamOnFileEx")
)

// The values of SHCreateStreamOnFileEx: STGM_READ | STGM_SHARE_DENY_WRITE and FILE_ATTRIBUTE_NORMAL.
const (
	stgmReadShareDenyWrite = 0x00000020
	fileAttributeNormal    = 0x80
)

// documentBrowserArguments are the AdditionalBrowserArguments of the region environments: none, except in a diagnostic build
// (document_draw_covered.go), which turns off the native window occlusion of Chromium.
var documentBrowserArguments = ""

// schemeObject is one interface of the COM objects of the scheme: the address of its vtable. The objects are variables of the package
// that live for the process, so their references count nothing and their last release frees nothing.
type schemeObject struct{ vtable uintptr }

var schemeObjects struct {
	options, options4, registration schemeObject
	optionsVtable                   [11]uintptr
	options4Vtable                  [5]uintptr
	registrationVtable              [10]uintptr
}

// coTaskText returns a copy of text in memory of CoTaskMemAlloc, which the caller of a COM getter frees.
func coTaskText(text string) uintptr {
	wide, err := sys.UTF16FromString(text)
	if err != nil {
		return 0
	}
	size := uintptr(len(wide)) * 2
	// default: CoTaskMemAlloc answers 0 for no memory and sets no error.
	memory, _, _ := procCoTaskMemAlloc.Call(size)
	if memory != 0 {
		// default: RtlMoveMemory returns nothing and sets no error.
		procRtlMoveMemory.Call(memory, uintptr(unsafe.Pointer(&wide[0])), size)
	}
	return memory
}

// writeUint32 writes value at address, memory of COM, through a copy of the system.
func writeUint32(address uintptr, value uint32) {
	// default: RtlMoveMemory returns nothing and sets no error.
	procRtlMoveMemory.Call(address, uintptr(unsafe.Pointer(&value)), unsafe.Sizeof(value))
}

// answerText writes a copy of text at out, the getter of a string.
func answerText(out uintptr, text string) uintptr {
	memory := coTaskText(text)
	writeAddress(out, memory)
	if memory == 0 {
		return 0x8007000E // E_OUTOFMEMORY
	}
	return 0
}

// schemeOptions returns the ICoreWebView2EnvironmentOptions of the regions, made once: every getter answers the default of the SDK,
// except the target version and the one registration of the scheme soksak.
var schemeOptions = sync.OnceValue(func() uintptr {
	objects := &schemeObjects
	optionsAddress := uintptr(unsafe.Pointer(&objects.options))
	options4Address := uintptr(unsafe.Pointer(&objects.options4))
	registrationAddress := uintptr(unsafe.Pointer(&objects.registration))
	count := syscall.NewCallback(func(this uintptr) uintptr { return 1 })
	asked := func(interfaceID uintptr) sys.GUID {
		var id sys.GUID
		// default: RtlMoveMemory returns nothing and sets no error.
		procRtlMoveMemory.Call(uintptr(unsafe.Pointer(&id)), interfaceID, unsafe.Sizeof(id))
		return id
	}
	// The options and their ICoreWebView2EnvironmentOptions4 are one object, so both answer the same IUnknown.
	optionsQuery := syscall.NewCallback(func(this, interfaceID, out uintptr) uintptr {
		switch asked(interfaceID) {
		case iidUnknown, iidEnvironmentOptions:
			writeAddress(out, optionsAddress)
		case iidEnvironmentOptions4:
			writeAddress(out, options4Address)
		default:
			writeAddress(out, 0)
			return resultNoInterface
		}
		return 0
	})
	refused := syscall.NewCallback(func(this, value uintptr) uintptr { return resultNotImplemented })
	empty := syscall.NewCallback(func(this, out uintptr) uintptr { return answerText(out, "") })
	no := syscall.NewCallback(func(this, out uintptr) uintptr { writeUint32(out, 0); return 0 })
	yes := syscall.NewCallback(func(this, out uintptr) uintptr { writeUint32(out, 1); return 0 })
	objects.optionsVtable = [11]uintptr{optionsQuery, count, count,
		syscall.NewCallback(func(this, out uintptr) uintptr { return answerText(out, documentBrowserArguments) }), refused,
		empty, refused, // Language
		syscall.NewCallback(func(this, out uintptr) uintptr { return answerText(out, schemeTargetVersion) }), refused,
		no, refused, // AllowSingleSignOnUsingOSPrimaryAccount
	}
	objects.options4Vtable = [5]uintptr{optionsQuery, count, count,
		syscall.NewCallback(func(this, countOut, listOut uintptr) uintptr {
			// default: CoTaskMemAlloc answers 0 for no memory and sets no error.
			list, _, _ := procCoTaskMemAlloc.Call(unsafe.Sizeof(uintptr(0)))
			if list == 0 {
				return 0x8007000E // E_OUTOFMEMORY
			}
			writeAddress(list, registrationAddress)
			writeAddress(listOut, list)
			writeUint32(countOut, 1)
			return 0
		}),
		syscall.NewCallback(func(this, countIn, list uintptr) uintptr { return resultNotImplemented }),
	}
	objects.registrationVtable = [10]uintptr{
		syscall.NewCallback(func(this, interfaceID, out uintptr) uintptr {
			switch asked(interfaceID) {
			case iidUnknown, iidCustomSchemeRegistration:
				writeAddress(out, registrationAddress)
				return 0
			}
			writeAddress(out, 0)
			return resultNoInterface
		}),
		count, count,
		syscall.NewCallback(func(this, out uintptr) uintptr { return answerText(out, documentScheme) }),
		yes, refused, // TreatAsSecure
		syscall.NewCallback(func(this, countOut, listOut uintptr) uintptr {
			writeUint32(countOut, 0)
			writeAddress(listOut, 0)
			// default: CoTaskMemAlloc answers 0 for no memory and sets no error.
			list, _, _ := procCoTaskMemAlloc.Call(unsafe.Sizeof(uintptr(0)))
			if list == 0 {
				return 0x8007000E // E_OUTOFMEMORY
			}
			origin := coTaskText(schemeAllowedOrigin)
			if origin == 0 {
				// default: CoTaskMemFree returns nothing and sets no error.
				procCoTaskMemFree.Call(list)
				return 0x8007000E // E_OUTOFMEMORY
			}
			writeAddress(list, origin)
			writeAddress(listOut, list)
			writeUint32(countOut, 1)
			return 0
		}),
		syscall.NewCallback(func(this, countIn, list uintptr) uintptr { return resultNotImplemented }),
		yes, refused, // HasAuthorityComponent
	}
	objects.options.vtable = uintptr(unsafe.Pointer(&objects.optionsVtable))
	objects.options4.vtable = uintptr(unsafe.Pointer(&objects.options4Vtable))
	objects.registration.vtable = uintptr(unsafe.Pointer(&objects.registrationVtable))
	return optionsAddress
})

// pluginFile returns the file of soksak://<plugin>/<path> below folder; false for an address of another plugin or scheme, a region
// without a folder or a plugin, and a path with an empty, . or .. segment, a segment with a backslash or a colon, a NUL or a bad
// escape. The query and the fragment are not part of the file.
func pluginFile(folder, plugin, address string) (string, bool) {
	if folder == "" || plugin == "" {
		return "", false
	}
	scheme, rest, found := strings.Cut(address, "://")
	if !found || !strings.EqualFold(scheme, documentScheme) {
		return "", false
	}
	if end := strings.IndexAny(rest, "?#"); end >= 0 {
		rest = rest[:end]
	}
	host, path, found := strings.Cut(rest, "/")
	if !found || host != plugin {
		return "", false
	}
	decoded, err := url.PathUnescape(path)
	if err != nil || strings.ContainsRune(decoded, 0) || !utf8.ValidString(decoded) {
		return "", false
	}
	parts := []string{folder}
	for _, segment := range strings.Split(decoded, "/") {
		if segment == "" || segment == "." || segment == ".." || strings.ContainsAny(segment, `\:`) {
			return "", false
		}
		parts = append(parts, segment)
	}
	return filepath.Join(parts...), true
}

// corePath returns /<path> of soksak://core/<path> without its query and fragment, which a view of the plugin view asks of the core
// root; false for a region that is not a view (view empty) and for another address.
func corePath(view, address string) (string, bool) {
	if view == "" {
		return "", false
	}
	scheme, rest, found := strings.Cut(address, "://")
	if !found || !strings.EqualFold(scheme, documentScheme) {
		return "", false
	}
	if end := strings.IndexAny(rest, "?#"); end >= 0 {
		rest = rest[:end]
	}
	host, path, found := strings.Cut(rest, "/")
	if !found || host != coreOwner || path == "" {
		return "", false
	}
	return "/" + path, true
}

// coreHeaders returns the headers of a core root file served to a view of plugin: its type and length, and the origin of the plugin.
func coreHeaders(kind string, length int64, plugin string) string {
	return documentHeaders(kind, length) + "\r\nAccess-Control-Allow-Origin: " + documentScheme + "://" + plugin
}

// answerCore returns the response of a view of plugin to the core root path: the file of the resolver in a memory stream, 0 when the
// resolver is not set or does not serve the path, or on a failure that it writes to the application log.
func answerCore(environment uintptr, plugin, path string) uintptr {
	coreRoot.Lock()
	resolve := coreRoot.resolve
	coreRoot.Unlock()
	if resolve == nil {
		logError("core root", "a view requested the core root before the resolver was set")
		return 0
	}
	data, kind, found := resolve(plugin, path)
	if !found {
		return 0
	}
	// default: SHCreateMemStream answers 0 for no memory and sets no error; the pointer stays in the call, which copies the bytes.
	stream, _, _ := procSHCreateMemStream.Call(uintptr(unsafe.Pointer(unsafe.SliceData(data))), uintptr(len(data)))
	if stream == 0 {
		logError("core root", "the response stream of "+path+" could not be made")
		return 0
	}
	defer comCall(stream, slotRelease)
	return schemeResponse(environment, stream, 200, "OK", coreHeaders(kind, int64(len(data)), plugin))
}

// documentTypes is the content type of a plugin file by its extension, the table of Linux.
var documentTypes = map[string]string{
	"html": "text/html", "js": "text/javascript", "mjs": "text/javascript", "css": "text/css", "json": "application/json",
	"wasm": "application/wasm", "svg": "image/svg+xml", "png": "image/png", "jpg": "image/jpeg", "jpeg": "image/jpeg",
	"webp": "image/webp", "ico": "image/x-icon", "woff2": "font/woff2", "woff": "font/woff", "ttf": "font/ttf", "otf": "font/otf",
	"txt": "text/plain",
}

// documentContentType returns the content type of path by its extension; any other extension is application/octet-stream.
func documentContentType(path string) string {
	name := path[strings.LastIndexAny(path, `/\`)+1:]
	if dot := strings.LastIndexByte(name, '.'); dot >= 0 {
		if kind, found := documentTypes[strings.ToLower(name[dot+1:])]; found {
			return kind
		}
	}
	return "application/octet-stream"
}

// documentHeaders returns the headers of a served file.
func documentHeaders(kind string, length int64) string {
	return "Content-Type: " + kind + "\r\nContent-Length: " + strconv.FormatInt(length, 10)
}

// schemeResponse returns a response of environment with content (0 for none), status, reason and headers, or 0 on a failure that it
// writes to the application log.
func schemeResponse(environment, content uintptr, status int, reason, headers string) uintptr {
	reasonText, err := sys.UTF16PtrFromString(reason)
	if err != nil {
		return 0
	}
	headersText, err := sys.UTF16PtrFromString(headers)
	if err != nil {
		return 0
	}
	var response uintptr
	if result := comCall(environment, environmentCreateWebResourceResponse, content, uintptr(status), uintptr(unsafe.Pointer(reasonText)),
		uintptr(unsafe.Pointer(headersText)), uintptr(unsafe.Pointer(&response))); failedResult(result) {
		logError("document region", resultError("document scheme response", result).Error())
		return 0
	}
	return response
}

// answerScheme answers one request of the scheme of the region of document: the file of its plugin as a stream of the file, or 404
// with an error record.
func answerScheme(document, sender, args uintptr) {
	region, err := regionOf(document, "document scheme")
	if err != nil {
		return
	}
	var request uintptr
	if result := comCall(args, resourceArgsGetRequest, uintptr(unsafe.Pointer(&request))); failedResult(result) || request == 0 {
		logError("document region", resultError("document scheme request", result).Error())
		return
	}
	address, read := comText(request, resourceRequestGetUri)
	if !read {
		comCall(request, slotRelease)
		logError("document region", "the address of a request of the scheme could not be read")
		return
	}
	core, err := queryInterface(sender, &iidWebview2, "ICoreWebView2_2")
	if err != nil {
		comCall(request, slotRelease)
		logError("document region", err.Error())
		return
	}
	var environment uintptr
	result := comCall(core, webview2GetEnvironment, uintptr(unsafe.Pointer(&environment)))
	comCall(core, slotRelease)
	if failedResult(result) || environment == 0 {
		comCall(request, slotRelease)
		logError("document region", resultError("document scheme environment", result).Error())
		return
	}
	defer comCall(environment, slotRelease)
	documentRegions.Lock()
	folder, plugin, view := region.folder, region.plugin, region.view
	documentRegions.Unlock()
	// The binary path is answered before a file is looked up.
	response, binary := answerBinary(region, environment, sender, args, request, address)
	comCall(request, slotRelease)
	if binary {
		if response == 0 {
			return
		}
		defer comCall(response, slotRelease)
		if result := comCall(args, resourceArgsPutResponse, response); failedResult(result) {
			logError("document region", resultError("document scheme answer", result).Error())
		}
		return
	}
	if path, ok := corePath(viewPlugin(view, plugin), address); ok {
		response = answerCore(environment, plugin, path)
	}
	if file, ok := pluginFile(folder, plugin, address); response == 0 && ok {
		if facts, err := os.Stat(file); err == nil && facts.Mode().IsRegular() {
			if path, err := sys.UTF16PtrFromString(file); err == nil {
				var stream uintptr
				// default: SHCreateStreamOnFileEx reports its failure in the HRESULT that it returns.
				opened, _, _ := procSHCreateStreamOnFileEx.Call(uintptr(unsafe.Pointer(path)), stgmReadShareDenyWrite, fileAttributeNormal, 0, 0,
					uintptr(unsafe.Pointer(&stream)))
				if !failedResult(opened) && stream != 0 {
					response = schemeResponse(environment, stream, 200, "OK", documentHeaders(documentContentType(file), facts.Size()))
					comCall(stream, slotRelease)
					if response == 0 {
						return
					}
				}
			}
		}
	}
	if response == 0 {
		logError("document region", "plugin file not found: "+address)
		if response = schemeResponse(environment, 0, 404, "Not Found", ""); response == 0 {
			return
		}
	}
	defer comCall(response, slotRelease)
	if result := comCall(args, resourceArgsPutResponse, response); failedResult(result) {
		logError("document region", resultError("document scheme answer", result).Error())
	}
}

// viewPlugin returns plugin for a view and the empty text for a region that is not a view.
func viewPlugin(view bool, plugin string) string {
	if view {
		return plugin
	}
	return ""
}

// serveScheme makes core of document answer the requests of the scheme. The close of the controller ends the subscription.
func serveScheme(document, core uintptr) error {
	filter, err := sys.UTF16PtrFromString(documentScheme + "://*")
	if err != nil {
		return err
	}
	if result := comCall(core, webviewAddWebResourceRequestedFilter, uintptr(unsafe.Pointer(filter)), webResourceContextAll); failedResult(result) {
		return resultError("document scheme filter", result)
	}
	handler := newHandler(handlerVtables().valued, func(sender, args uintptr) { answerScheme(document, sender, args) })
	defer comCall(handler, slotRelease)
	var token int64
	if result := comCall(core, webviewAddWebResourceRequested, handler, uintptr(unsafe.Pointer(&token))); failedResult(result) {
		return resultError("document scheme", result)
	}
	return nil
}

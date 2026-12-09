//go:build windows

package windows

// The binary store of a document region on Windows (docs/spec/native-surfaces.md#document-regions-on-windows): the bytes that a
// document of the plugin of the region uploads and the host puts, under ids that the host mints, with the bounds, the statuses and the
// texts of Linux (document_binary.c). The scheme handler answers the binary path before it looks up a file: an upload to /.binary
// stores the bytes of its body and answers {id, length}, and a download of soksak://<plugin>/.binary/<id> and a native take release
// the id. The sender origin is the Origin header of the request, or else the origin of the main document; a request of the resource
// context Document is a navigation, which no document sends. Each refusal of a request answers its status with {error} in
// application/json and writes the reason to the application log.

import (
	"crypto/rand"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"strings"
	"unsafe"

	sys "golang.org/x/sys/windows"
)

// The bytes of one put or upload, and of the store of a region.
const (
	binaryPutLimit   = 16 * 1024 * 1024
	binaryStoreLimit = 64 * 1024 * 1024
)

// The upload path and the prefix of a download path.
const (
	binaryUploadPath     = "/.binary"
	binaryDownloadPrefix = "/.binary/"
)

// The vtable slots of the binary path (WebView2.h and ObjIdl.h, verified with webview2-com-sys 0.39.1 and windows 0.62.2).
const (
	// ICoreWebView2WebResourceRequest.
	resourceRequestGetMethod  = 5
	resourceRequestGetContent = 7
	resourceRequestGetHeaders = 9

	// ICoreWebView2HttpRequestHeaders.
	requestHeadersGetHeader = 3
	requestHeadersContains  = 5

	// ICoreWebView2WebResourceRequestedEventArgs.
	resourceArgsGetResourceContext = 7

	// ISequentialStream of IStream.
	streamRead = 3
)

// webResourceContextDocument is COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT.
const webResourceContextDocument = 1

var procSHCreateMemStream = sys.NewLazySystemDLL("shlwapi.dll").NewProc("SHCreateMemStream")

// binaryEntry is the bytes of one id with their content type.
type binaryEntry struct {
	bytes []byte
	kind  string
}

// binaryStore is the binary store of a region: the entry of each id, and the bytes that it holds. The fields of a region are read
// under the lock of the regions.
type binaryStore struct {
	entries map[string]binaryEntry
	total   int
}

// add stores bytes with their content type under a new id, 32 lowercase hexadecimal characters of the random source of the system.
func (store *binaryStore) add(bytes []byte, kind string) string {
	var random [16]byte
	if _, err := rand.Read(random[:]); err != nil {
		panic("the random source of the system gives no bytes: " + err.Error())
	}
	id := hex.EncodeToString(random[:])
	if store.entries == nil {
		store.entries = map[string]binaryEntry{}
	}
	store.entries[id] = binaryEntry{bytes: bytes, kind: kind}
	store.total += len(bytes)
	return id
}

// take returns the bytes and the content type of id, which it releases; false for an id that is not stored.
func (store *binaryStore) take(id string) ([]byte, string, bool) {
	entry, found := store.entries[id]
	if !found {
		return nil, "", false
	}
	delete(store.entries, id)
	store.total -= len(entry.bytes)
	return entry.bytes, entry.kind, true
}

// binaryRefusal returns the HTTP status and the refusal of length bytes, named by the operation that brings them (an upload or a put),
// for a store that holds total bytes; status 0 when the store takes them.
func binaryRefusal(total, length int, operation string) (int, string) {
	if length == 0 {
		return 400, "the " + operation + " holds no bytes"
	}
	if length > binaryPutLimit {
		return 413, fmt.Sprintf("the %s is over the limit of %d bytes", operation, binaryPutLimit)
	}
	if held := total + length; held > binaryStoreLimit {
		return 413, fmt.Sprintf("the binary store of the page would hold %d bytes, over the limit of %d bytes", held, binaryStoreLimit)
	}
	return 0, ""
}

// binaryErrorBody returns the body of a refusal: {"error": reason}.
func binaryErrorBody(reason string) string {
	body, err := json.Marshal(struct {
		Error string `json:"error"`
	}{reason})
	if err != nil {
		// default: a struct of one string always encodes.
		return `{"error":""}`
	}
	return string(body)
}

// originOf returns the origin of address: its scheme and its authority without user information, or null for an address without an
// authority.
func originOf(address string) string {
	scheme, rest, found := strings.Cut(address, "://")
	if !found {
		return "null"
	}
	if end := strings.IndexAny(rest, "/?#"); end >= 0 {
		rest = rest[:end]
	}
	host := rest[strings.LastIndexByte(rest, '@')+1:]
	if host == "" {
		return "null"
	}
	return strings.ToLower(scheme) + "://" + host
}

// binarySender returns the sender origin of a request: its Origin header, or else the origin of source, the address of the main
// document; false for a navigation, which no document sends.
func binarySender(origin string, hasOrigin bool, source string, navigation bool) (string, bool) {
	if navigation {
		return "", false
	}
	if hasOrigin {
		return origin, true
	}
	return originOf(source), true
}

// binaryKind is the kind of a request of the scheme for the binary path.
type binaryKind int

const (
	binaryNone binaryKind = iota
	binaryUpload
	binaryDownload
	binaryRefused
)

// binaryRequest returns the binary request of address for a region of plugin, sent with method by sender (sent false for a
// navigation): binaryNone for a path that is not the binary path, else the upload, the download of its id, or the refusal with its
// status and reason. The host and the sender are checked before the method.
func binaryRequest(plugin, address, method, sender string, sent bool) (binaryKind, string, int, string) {
	_, rest, found := strings.Cut(address, "://")
	if !found {
		return binaryNone, "", 0, ""
	}
	if end := strings.IndexAny(rest, "?#"); end >= 0 {
		rest = rest[:end]
	}
	slash := strings.IndexByte(rest, '/')
	if slash < 0 {
		return binaryNone, "", 0, ""
	}
	host, path := rest[:slash], rest[slash:]
	upload := path == binaryUploadPath
	if !upload && !strings.HasPrefix(path, binaryDownloadPrefix) {
		return binaryNone, "", 0, ""
	}
	if plugin == "" || host != plugin {
		return binaryRefused, "", 403, address + " is not a binary path of plugin " + plugin
	}
	if !sent {
		return binaryRefused, "", 403, address + " is a navigation, not a request of a document of plugin " + plugin
	}
	if sender != documentScheme+"://"+plugin {
		return binaryRefused, "", 403, address + " is sent by " + sender + ", not by a document of plugin " + plugin
	}
	if (upload && method != "POST") || (!upload && method != "GET") {
		return binaryRefused, "", 405, address + " does not take " + method
	}
	if upload {
		return binaryUpload, "", 0, ""
	}
	return binaryDownload, path[len(binaryDownloadPrefix):], 0, ""
}

// binaryPhrase returns the reason phrase of a status of the binary path.
func binaryPhrase(status int) string {
	switch status {
	case 200:
		return "OK"
	case 400:
		return "Bad Request"
	case 403:
		return "Forbidden"
	case 404:
		return "Not Found"
	case 405:
		return "Method Not Allowed"
	}
	return "Payload Too Large"
}

// binaryRespond returns a response of environment that holds bytes in a memory stream, or 0 on a failure that it writes to the
// application log.
func binaryRespond(environment uintptr, status int, kind string, bytes []byte) uintptr {
	var data uintptr
	if len(bytes) > 0 {
		data = uintptr(unsafe.Pointer(&bytes[0]))
	}
	// default: SHCreateMemStream answers 0 for no memory and sets no error.
	stream, _, _ := procSHCreateMemStream.Call(data, uintptr(len(bytes)))
	if stream == 0 {
		logError("document view", "the response stream of the binary path could not be made")
		return 0
	}
	defer comCall(stream, slotRelease)
	return schemeResponse(environment, stream, status, binaryPhrase(status), documentHeaders(kind, int64(len(bytes))))
}

// binaryRefuse returns the refusal of a request: its status with {error}, whose reason goes to the application log.
func binaryRefuse(environment uintptr, status int, reason string) uintptr {
	logError("document view", reason)
	return binaryRespond(environment, status, "application/json", []byte(binaryErrorBody(reason)))
}

// requestHeader returns the value of the header name of request, false when the request has none.
func requestHeader(request uintptr, name string) (string, bool) {
	var headers uintptr
	if result := comCall(request, resourceRequestGetHeaders, uintptr(unsafe.Pointer(&headers))); failedResult(result) || headers == 0 {
		return "", false
	}
	defer comCall(headers, slotRelease)
	text, err := sys.UTF16PtrFromString(name)
	if err != nil {
		return "", false
	}
	var contained int32
	if result := comCall(headers, requestHeadersContains, uintptr(unsafe.Pointer(text)), uintptr(unsafe.Pointer(&contained))); failedResult(result) ||
		contained == 0 {
		return "", false
	}
	var value uintptr
	if result := comCall(headers, requestHeadersGetHeader, uintptr(unsafe.Pointer(text)), uintptr(unsafe.Pointer(&value))); failedResult(result) {
		return "", false
	}
	read := wideAt(value)
	// default: CoTaskMemFree returns nothing and sets no error.
	procCoTaskMemFree.Call(value)
	return sys.UTF16ToString(read), true
}

// uploadBody returns the body of an upload, read up to one byte past the bound of an upload, so an oversized body is refused without
// a read of all of it; empty for a request without a body stream.
func uploadBody(request uintptr) ([]byte, error) {
	var stream uintptr
	if result := comCall(request, resourceRequestGetContent, uintptr(unsafe.Pointer(&stream))); failedResult(result) || stream == 0 {
		return nil, nil
	}
	defer comCall(stream, slotRelease)
	var body []byte
	chunk := make([]byte, 64*1024)
	for {
		var read uint32
		if result := comCall(stream, streamRead, uintptr(unsafe.Pointer(&chunk[0])), uintptr(len(chunk)), uintptr(unsafe.Pointer(&read))); failedResult(result) {
			return nil, fmt.Errorf("the request body could not be read: %w", resultError("upload body", result))
		}
		body = append(body, chunk[:read]...)
		if read == 0 || len(body) > binaryPutLimit {
			return body, nil
		}
	}
}

// answerBinary returns the answer of the region of document to a request of the binary path, and false for a request of another
// path, which the files answer. A response of 0 is a failure that is already in the application log.
func answerBinary(region *documentRegion, environment, core, args, request uintptr, address string) (uintptr, bool) {
	method, _ := comText(request, resourceRequestGetMethod)
	var context int32
	comCall(args, resourceArgsGetResourceContext, uintptr(unsafe.Pointer(&context)))
	source, _ := comText(core, webviewGetSource)
	origin, hasOrigin := requestHeader(request, "Origin")
	sender, sent := binarySender(origin, hasOrigin, source, context == webResourceContextDocument)
	documentRegions.Lock()
	plugin := region.plugin
	documentRegions.Unlock()
	kind, id, status, reason := binaryRequest(plugin, address, method, sender, sent)
	switch kind {
	case binaryNone:
		return 0, false
	case binaryRefused:
		return binaryRefuse(environment, status, reason), true
	case binaryUpload:
		body, err := uploadBody(request)
		if err != nil {
			return binaryRefuse(environment, 400, err.Error()), true
		}
		contentType, typed := requestHeader(request, "Content-Type")
		if !typed {
			contentType = "application/octet-stream"
		}
		documentRegions.Lock()
		status, reason := binaryRefusal(region.binaries.total, len(body), "upload")
		if status == 0 {
			id = region.binaries.add(body, contentType)
		}
		documentRegions.Unlock()
		if status != 0 {
			return binaryRefuse(environment, status, reason), true
		}
		answer, err := json.Marshal(struct {
			ID     string `json:"id"`
			Length int    `json:"length"`
		}{id, len(body)})
		if err != nil {
			// default: a struct of a string and an int always encodes.
			return binaryRefuse(environment, 400, err.Error()), true
		}
		return binaryRespond(environment, 200, "application/json", answer), true
	}
	documentRegions.Lock()
	bytes, contentType, found := region.binaries.take(id)
	documentRegions.Unlock()
	if !found {
		return binaryRefuse(environment, 404, "binary id "+id+" is not stored"), true
	}
	// The response holds the bytes, so the id is released when the response is given.
	return binaryRespond(environment, 200, contentType, bytes), true
}

// errRegionClosed is the refusal of Linux for a take or a put of a closed region.
var errRegionClosed = errors.New("the document region is closed")

// TakeDocumentBinary takes the bytes that the store of document keeps under id and releases the id.
func (implementation) TakeDocumentBinary(document unsafe.Pointer, id string) ([]byte, error) {
	documentRegions.Lock()
	defer documentRegions.Unlock()
	region := documentRegions.of[pointerWindow(document)]
	if region == nil {
		return nil, errRegionClosed
	}
	bytes, _, found := region.binaries.take(id)
	if !found {
		return nil, errors.New("the binary id is not stored")
	}
	return bytes, nil
}

// PutDocumentBinary stores bytes with their content type in the store of document under an id that it mints, with the bounds of an
// upload.
func (implementation) PutDocumentBinary(document unsafe.Pointer, bytes []byte, contentType string) (string, error) {
	documentRegions.Lock()
	defer documentRegions.Unlock()
	region := documentRegions.of[pointerWindow(document)]
	if region == nil {
		return "", errRegionClosed
	}
	if status, reason := binaryRefusal(region.binaries.total, len(bytes), "put"); status != 0 {
		return "", errors.New(reason)
	}
	return region.binaries.add(append([]byte(nil), bytes...), contentType), nil
}

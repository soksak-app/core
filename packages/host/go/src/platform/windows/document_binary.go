//go:build windows

package windows

// The binary store of a document region on Windows (docs/spec/native-surfaces.md#document-regions-on-windows): the bytes that the host
// puts and that a document of the plugin of the region uploads, under ids that the region mints. The binary path at the local host of
// the plugin answers only a request that a document of the plugin sends. An upload to /.binary stores the bytes of its body and answers
// {id, length}. A download of /.binary/<id> and a take release the id. Each refusal of a request answers its status with {error} in
// application/json and writes the reason to the application log.

import (
	"crypto/rand"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"net/url"
	"strings"
	"unicode/utf8"
	"unsafe"

	sys "golang.org/x/sys/windows"
)

// The upload and download paths. The region answers them before it looks up a file, so a plugin release refuses a .binary path
// segment.
const (
	binaryUploadPath     = "/.binary"
	binaryDownloadPrefix = "/.binary/"
)

// The bytes of one put or upload, of the store of a region, and of one read of the body of an upload.
const (
	binaryPutLimit   = 16 * 1024 * 1024
	binaryStoreLimit = 64 * 1024 * 1024
	binaryReadChunk  = 64 * 1024
)

// The vtable slots of the request and its headers (WebView2.h).
const (
	resourceRequestGetMethod  = 5
	resourceRequestGetContent = 7
	resourceRequestGetHeaders = 9
	requestHeadersGetHeader   = 3
	requestHeadersContains    = 5
)

// binaryEntry is the bytes of an id with their content type.
type binaryEntry struct {
	bytes []byte
	kind  string
}

// storeRefusal returns the refusal of length bytes that the store of the region cannot take, named by the operation that brings them
// (an upload or a put), with the HTTP status of the refusal of an upload, or an empty text when the store takes them.
func (r *documentRegion) storeRefusal(length int, operation string) (string, int) {
	switch {
	case length == 0:
		return fmt.Sprintf("the %s holds no bytes", operation), 400
	case length > binaryPutLimit:
		return fmt.Sprintf("the %s is over the limit of 16777216 bytes", operation), 413
	case r.binaryTotal+length > binaryStoreLimit:
		return fmt.Sprintf("the binary store of the page would hold %d bytes, over the limit of 67108864 bytes", r.binaryTotal+length), 413
	}
	return "", 0
}

// storeAdd stores bytes with their content type under an id that it mints from 16 random bytes, 32 lowercase hexadecimal characters.
func (r *documentRegion) storeAdd(bytes []byte, kind string) (string, error) {
	var random [16]byte
	if _, err := rand.Read(random[:]); err != nil {
		return "", fmt.Errorf("the binary id cannot be minted: %w", err)
	}
	id := hex.EncodeToString(random[:])
	if r.binaries == nil {
		r.binaries = map[string]binaryEntry{}
	}
	r.binaries[id] = binaryEntry{bytes: bytes, kind: kind}
	r.binaryTotal += len(bytes)
	return id, nil
}

// storeTake removes the entry of id from the store and returns it, and false when the id is not stored.
func (r *documentRegion) storeTake(id string) (binaryEntry, bool) {
	entry, stored := r.binaries[id]
	if stored {
		delete(r.binaries, id)
		r.binaryTotal -= len(entry.bytes)
	}
	return entry, stored
}

// TakeDocumentBinary takes the bytes that the binary store of the document keeps under id, and releases the id.
func (implementation) TakeDocumentBinary(document unsafe.Pointer, id string) ([]byte, error) {
	region := documentRegionOf(document)
	if region == nil {
		return nil, errors.New("the document region is closed")
	}
	entry, stored := region.storeTake(id)
	if !stored {
		return nil, errors.New("the binary id is not stored")
	}
	return entry.bytes, nil
}

// PutDocumentBinary stores a copy of bytes with their content type in the binary store of the document under an id that it mints,
// with the bounds of an upload, and returns the id. The content type becomes a header of the download, so a content type that holds a
// line break or NUL is refused.
func (implementation) PutDocumentBinary(document unsafe.Pointer, bytes []byte, contentType string) (string, error) {
	region := documentRegionOf(document)
	switch {
	case region == nil:
		return "", errors.New("the document region is closed")
	case !utf8.ValidString(contentType):
		return "", errors.New("the content type of the put is not UTF-8")
	case strings.ContainsAny(contentType, "\r\n\x00"):
		return "", errors.New("the content type of the put is not a header value")
	}
	// silent: the status of a refusal belongs to an upload, and a put answers its text.
	if refusal, _ := region.storeRefusal(len(bytes), "put"); refusal != "" {
		return "", errors.New(refusal)
	}
	return region.storeAdd(append([]byte(nil), bytes...), contentType)
}

// binaryRefusal answers a refused request of the binary path with its status and {error}, and records the reason.
func binaryRefusal(status int, reason string) resourceAnswer {
	logError("document view", reason)
	answer := bytesAnswer([]byte(refusalReply(reason)), "application/json", nil)
	if answer.status == 200 {
		answer.status, answer.reason = status, statusReasons[status]
	}
	return answer
}

// statusReasons are the reason phrases of the statuses of the binary path.
var statusReasons = map[int]string{400: "Bad Request", 403: "Forbidden", 404: "Not Found", 405: "Method Not Allowed", 413: "Content Too Large",
	500: "Internal Server Error"}

// answerBinary answers a request of the binary path at the local host of owner: a request of another plugin and a request that no
// document of the plugin sends are refused before their method and body, then an upload stores its body and a download takes its id.
func (r *documentRegion) answerBinary(request uintptr, address, owner, path string) resourceAnswer {
	plugin := r.options.Plugin
	if plugin == "" || owner != plugin {
		named := plugin
		if named == "" {
			named = "none"
		}
		return binaryRefusal(403, fmt.Sprintf("%s is not a binary path of plugin %s", address, named))
	}
	sender, err := r.senderOrigin(request, address)
	if err != nil {
		return binaryRefusal(400, fmt.Sprintf("%s: %v", address, err))
	}
	if sender == "" {
		return binaryRefusal(403, fmt.Sprintf("%s is a load of the main document, not a request of a document of plugin %s", address, plugin))
	}
	if sender != localHostScheme+localHostStart+plugin+localHostEnd {
		return binaryRefusal(403, fmt.Sprintf("%s is sent by %s, not by a document of plugin %s", address, sender, plugin))
	}
	method, err := readComText(request, resourceRequestGetMethod, "get_Method")
	if err != nil {
		return binaryRefusal(400, fmt.Sprintf("%s: %v", address, err))
	}
	upload := path == binaryUploadPath
	want := "GET"
	if upload {
		want = "POST"
	}
	if method != want {
		if method == "" {
			method = "(no method)"
		}
		return binaryRefusal(405, fmt.Sprintf("%s does not take %s", address, method))
	}
	if upload {
		return r.answerUpload(request)
	}
	id := strings.TrimPrefix(path, binaryDownloadPrefix)
	entry, stored := r.storeTake(id)
	if !stored {
		return binaryRefusal(404, fmt.Sprintf("binary id %s is not stored", id))
	}
	return bytesAnswer(entry.bytes, entry.kind, nil)
}

// answerUpload stores the body of an upload and answers {id, length}. The body keeps the Content-Type of the request, and a body
// without one keeps application/octet-stream.
func (r *documentRegion) answerUpload(request uintptr) resourceAnswer {
	body, err := uploadBody(request)
	if err != nil {
		return binaryRefusal(400, fmt.Sprintf("the request body could not be read: %v", err))
	}
	if refusal, status := r.storeRefusal(len(body), "upload"); refusal != "" {
		return binaryRefusal(status, refusal)
	}
	kind, present, err := requestHeader(request, "Content-Type")
	if err != nil {
		return binaryRefusal(400, fmt.Sprintf("the Content-Type of the upload could not be read: %v", err))
	}
	if !present {
		kind = "application/octet-stream"
	}
	id, err := r.storeAdd(body, kind)
	if err != nil {
		return binaryRefusal(500, err.Error())
	}
	text, err := json.Marshal(struct {
		ID     string `json:"id"`
		Length int    `json:"length"`
	}{id, len(body)})
	if err != nil {
		return binaryRefusal(500, err.Error())
	}
	return bytesAnswer(text, "application/json", nil)
}

// senderOrigin returns the origin that sent the request of address: its Origin header, which Chromium gives a request of another
// origin and an upload, or else the origin of the address of the web view, because WebResourceRequested names no frame of a request.
// It returns an empty text for a request without Origin of the address of the main frame navigation that started and has not
// completed, a load of the main document that no document sends: the address of the web view is still that of the document that the
// navigation replaces.
func (r *documentRegion) senderOrigin(request uintptr, address string) (string, error) {
	origin, present, err := requestHeader(request, "Origin")
	if err != nil || present {
		return origin, err
	}
	if address == r.navigating {
		return "", nil
	}
	page, err := r.readText("get_Source", webviewGetSource)
	if err != nil {
		return "", err
	}
	parsed, err := url.Parse(page)
	switch {
	case page == "" || err != nil:
		return "(no document)", nil
	case parsed.Host == "":
		return "null", nil
	}
	return parsed.Scheme + "://" + parsed.Host, nil
}

// readComText reads a text property of the COM object at slot, which WebView2 allocates and this function frees.
func readComText(object uintptr, slot int, name string) (string, error) {
	var text uintptr
	if result := comCall(object, slot, uintptr(unsafe.Pointer(&text))); failedResult(result) {
		return "", resultError(name, result)
	}
	value := sys.UTF16ToString(wideAt(text))
	// default: CoTaskMemFree returns nothing and sets no error.
	procCoTaskMemFree.Call(text)
	return value, nil
}

// requestHeader returns the value of the header name of the request and whether the request holds it.
func requestHeader(request uintptr, name string) (string, bool, error) {
	var headers uintptr
	if result := comCall(request, resourceRequestGetHeaders, uintptr(unsafe.Pointer(&headers))); failedResult(result) {
		return "", false, resultError("get_Headers", result)
	}
	defer comCall(headers, slotRelease)
	text, err := sys.UTF16PtrFromString(name)
	if err != nil {
		return "", false, err
	}
	var contains int32
	if result := comCall(headers, requestHeadersContains, uintptr(unsafe.Pointer(text)), uintptr(unsafe.Pointer(&contains))); failedResult(result) {
		return "", false, resultError("Contains "+name, result)
	}
	if contains == 0 {
		return "", false, nil
	}
	var value uintptr
	if result := comCall(headers, requestHeadersGetHeader, uintptr(unsafe.Pointer(text)), uintptr(unsafe.Pointer(&value))); failedResult(result) {
		return "", false, resultError("GetHeader "+name, result)
	}
	header := sys.UTF16ToString(wideAt(value))
	// default: CoTaskMemFree returns nothing and sets no error.
	procCoTaskMemFree.Call(value)
	return header, true, nil
}

// uploadBody reads the body stream of the request in chunks until its end or one chunk past the bound of an upload, so an oversized
// body is refused without a read of all of it. A request without a body stream holds no bytes.
func uploadBody(request uintptr) ([]byte, error) {
	var stream uintptr
	if result := comCall(request, resourceRequestGetContent, uintptr(unsafe.Pointer(&stream))); failedResult(result) {
		return nil, resultError("get_Content", result)
	}
	if stream == 0 {
		return nil, nil
	}
	defer comCall(stream, slotRelease)
	var body []byte
	chunk := make([]byte, binaryReadChunk)
	for len(body) <= binaryPutLimit {
		var read uint32
		result := comCall(stream, streamRead, uintptr(unsafe.Pointer(&chunk[0])), uintptr(len(chunk)), uintptr(unsafe.Pointer(&read)))
		if failedResult(result) {
			return nil, resultError("IStream::Read", result)
		}
		body = append(body, chunk[:read]...)
		if read == 0 {
			break
		}
	}
	return body, nil
}

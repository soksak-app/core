//go:build windows

package windows

import (
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"unsafe"

	sys "golang.org/x/sys/windows"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// The environment of every region registers the scheme soksak as secure, with an authority (the plugin) and the one allowed origin
// soksak://*, so a document of one authority may request the core root of another.
// contract: platform.windows.document.serves-the-soksak-scheme
func TestTheSoksakSchemeIsRegisteredSecureWithItsAuthority(t *testing.T) {
	options := schemeOptions()
	var options4 uintptr
	if result := comCall(options, slotQueryInterface, uintptr(unsafe.Pointer(&iidEnvironmentOptions4)),
		uintptr(unsafe.Pointer(&options4))); failedResult(result) || options4 == 0 {
		t.Fatalf("the options have no ICoreWebView2EnvironmentOptions4: %#x", result)
	}
	defer comCall(options4, slotRelease)
	var count uint32
	var list uintptr
	if result := comCall(options4, options4GetCustomSchemeRegistrations, uintptr(unsafe.Pointer(&count)),
		uintptr(unsafe.Pointer(&list))); failedResult(result) || count != 1 || list == 0 {
		t.Fatalf("the registrations: %#x, %d", result, count)
	}
	registration := readAddress(list)
	// default: CoTaskMemFree returns nothing and sets no error.
	procCoTaskMemFree.Call(list)
	defer comCall(registration, slotRelease)
	if name, read := comText(registration, registrationGetSchemeName); !read || name != documentScheme || documentScheme != "soksak" {
		t.Fatalf("the scheme name %q %v", name, read)
	}
	if secure, read := comFlag(registration, registrationGetTreatAsSecure); !read || !secure {
		t.Fatal("the scheme is not secure")
	}
	if authority, read := comFlag(registration, registrationGetHasAuthorityComponent); !read || !authority {
		t.Fatal("the scheme has no authority")
	}
	origins := uint32(0)
	var allowed uintptr
	if result := comCall(registration, registrationGetAllowedOrigins, uintptr(unsafe.Pointer(&origins)),
		uintptr(unsafe.Pointer(&allowed))); failedResult(result) || origins != 1 || allowed == 0 {
		t.Fatalf("the allowed origins: %#x, %d", result, origins)
	}
	text := readAddress(allowed)
	origin := sys.UTF16ToString(wideAt(text))
	// default: CoTaskMemFree returns nothing and sets no error.
	procCoTaskMemFree.Call(text)
	procCoTaskMemFree.Call(allowed)
	if origin != "soksak://*" {
		t.Fatalf("the allowed origin %q", origin)
	}
	var unknown uintptr
	if result := comCall(options, slotQueryInterface, uintptr(unsafe.Pointer(&iidUnknown)), uintptr(unsafe.Pointer(&unknown))); failedResult(result) {
		t.Fatalf("the options answer no IUnknown: %#x", result)
	}
	comCall(unknown, slotRelease)
	var other uintptr
	if result := comCall(options4, slotQueryInterface, uintptr(unsafe.Pointer(&iidUnknown)), uintptr(unsafe.Pointer(&other))); failedResult(result) ||
		other != unknown {
		t.Fatal("the IUnknown of ICoreWebView2EnvironmentOptions4 is another object")
	}
	comCall(other, slotRelease)
}

// A region serves only the files of its own plugin below its folder: another plugin, an empty, . or .. segment, a segment that names a
// drive or a backslash, and a bad escape are refused; the query and the fragment are not part of the file.
// contract: platform.windows.document.serves-the-soksak-scheme
func TestARegionServesTheFilesOfItsPluginOnly(t *testing.T) {
	folder := `C:\plugins\notes`
	for address, want := range map[string]string{
		"soksak://notes/index.html":         filepath.Join(folder, "index.html"),
		"soksak://notes/a%20b/c.js?x=1#top": filepath.Join(folder, "a b", "c.js"),
		"SOKSAK://notes/index.html":         filepath.Join(folder, "index.html"),
	} {
		if file, ok := pluginFile(folder, "notes", address); !ok || file != want {
			t.Fatalf("%s: %q %v", address, file, ok)
		}
	}
	for _, refused := range []string{"soksak://other/index.html", "soksak://notes", "soksak://notes/", "soksak://notes/a//b",
		"soksak://notes/./a", "soksak://notes/../a", "soksak://notes/%2e%2e/a", "soksak://notes/a%2F..%2F..%2Fb", "soksak://notes/..%5Cb",
		"soksak://notes/C:/b", "soksak://notes/a%00", "soksak://notes/a%zz", "https://notes/index.html"} {
		if file, ok := pluginFile(folder, "notes", refused); ok {
			t.Fatalf("%s was served as %q", refused, file)
		}
	}
	if _, ok := pluginFile("", "notes", "soksak://notes/index.html"); ok {
		t.Fatal("a region without a folder served a file")
	}
	if _, ok := pluginFile(folder, "", "soksak:///index.html"); ok {
		t.Fatal("a region without a plugin served a file")
	}
}

// The content type follows the table of Linux and the headers name it with the length of the file.
// contract: platform.windows.document.serves-the-soksak-scheme
func TestAServedFileCarriesItsContentTypeAndLength(t *testing.T) {
	for path, want := range map[string]string{"a/index.HTML": "text/html", "a.mjs": "text/javascript", "a.wasm": "application/wasm",
		"a.d/file": "application/octet-stream", "file": "application/octet-stream"} {
		if kind := documentContentType(path); kind != want {
			t.Fatalf("%s: %s", path, kind)
		}
	}
	if headers := documentHeaders("text/html", 12); headers != "Content-Type: text/html\r\nContent-Length: 12" {
		t.Fatalf("the headers %q", headers)
	}
}

// A view, and only a view, is served the core root: /<path> of soksak://core/<path> without its query and fragment goes to the resolver
// for the plugin of the view, and the answer allows the origin of that plugin.
// contract: platform.windows.document.serves-the-core-root-to-a-view
func TestAViewIsServedTheCoreRootWithTheOriginOfItsPlugin(t *testing.T) {
	for address, want := range map[string]string{
		"soksak://core/modules/plugin-api/view.js": "/modules/plugin-api/view.js",
		"SOKSAK://core/modules/a.js?x=1#top":       "/modules/a.js",
	} {
		if path, ok := corePath("notes", address); !ok || path != want {
			t.Fatalf("%s: %q %v", address, path, ok)
		}
	}
	for _, refused := range []string{"soksak://notes/modules/a.js", "soksak://core", "soksak://core/", "soksak://corex/modules/a.js",
		"https://core/modules/a.js"} {
		if path, ok := corePath("notes", refused); ok {
			t.Fatalf("%s was served as %q", refused, path)
		}
	}
	if path, ok := corePath("", "soksak://core/modules/a.js"); ok {
		t.Fatalf("a region that is not a view was served %q", path)
	}
	if headers := coreHeaders("text/javascript", 7, "notes"); headers !=
		"Content-Type: text/javascript\r\nContent-Length: 7\r\nAccess-Control-Allow-Origin: soksak://notes" {
		t.Fatalf("the headers %q", headers)
	}
}

// A region loads the page of its plugin from its folder through the scheme.
// contract: platform.windows.document.serves-the-soksak-scheme
func TestARegionLoadsThePageOfItsPlugin(t *testing.T) {
	holdDesktop(t)
	window := topLevelWindow(t)
	host := testSurface(t, window)
	root := filepath.Join(os.TempDir(), fmt.Sprintf("soksak-document-scheme-%d", os.Getpid()))
	folder := filepath.Join(root, "plugin")
	if err := os.MkdirAll(folder, 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(folder, "index.html"), []byte("<!doctype html><title>served</title>"), 0o644); err != nil {
		t.Fatal(err)
	}
	var states []string
	document, err := implementation{}.CreateDocument(windowPointer(host), platform.DocumentOptions{Directory: filepath.Join(root, "store"),
		Folder: folder, Plugin: "test", Label: "test"}, func(state string) { states = append(states, state) })
	if err != nil {
		t.Fatalf("the document region was not created: %v", err)
	}
	if loaded, err := loadDocument(document, "soksak://test/index.html"); !loaded || err != nil {
		t.Fatalf("the page was not loaded: %v, %v", loaded, err)
	}
	served := func() bool {
		for _, text := range states {
			var state map[string]any
			if json.Unmarshal([]byte(text), &state) == nil && state["title"] == "served" && state["url"] == "soksak://test/index.html" {
				return true
			}
		}
		return false
	}
	// The first environment of a test process starts the browser process of WebView2, which can take longer than one wait.
	if !runMessagesUntil(served) && !runMessagesUntil(served) {
		t.Fatalf("the page was not served: %v", states)
	}
	if err := closeDocument(document); err != nil {
		t.Fatal(err)
	}
}

// The store mints a 32-character lowercase hexadecimal id for each bytes, keeps their type, and releases an id at its take.
// contract: platform.windows.document.keeps-the-binary-store
func TestTheStoreMintsAnIDAndReleasesItAtItsTake(t *testing.T) {
	var store binaryStore
	first := store.add([]byte{1, 2, 3}, "image/png")
	second := store.add([]byte{4}, "application/octet-stream")
	for _, id := range []string{first, second} {
		if len(id) != 32 || strings.Trim(id, "0123456789abcdef") != "" {
			t.Fatalf("the id %q", id)
		}
	}
	if first == second || store.total != 4 {
		t.Fatalf("the ids %q %q, total %d", first, second, store.total)
	}
	if bytes, kind, found := store.take(first); !found || string(bytes) != "\x01\x02\x03" || kind != "image/png" {
		t.Fatalf("the take %v %q %v", bytes, kind, found)
	}
	if _, _, found := store.take(first); found || store.total != 1 {
		t.Fatalf("the id stayed: %v, total %d", found, store.total)
	}
}

// The bounds of Linux: no bytes, over 16 MiB, and a store that would hold over 64 MiB are refused with the texts and statuses of
// Linux, named by the operation.
// contract: platform.windows.document.keeps-the-binary-store
func TestTheStoreRefusesEmptyOversizedAndOverfullBytes(t *testing.T) {
	if binaryPutLimit != 16777216 || binaryStoreLimit != 67108864 {
		t.Fatalf("the limits %d %d", binaryPutLimit, binaryStoreLimit)
	}
	for _, check := range []struct {
		total, length int
		operation     string
		status        int
		reason        string
	}{
		{0, 0, "upload", 400, "the upload holds no bytes"},
		{0, binaryPutLimit + 1, "put", 413, "the put is over the limit of 16777216 bytes"},
		{binaryStoreLimit - 1, 2, "upload", 413, "the binary store of the page would hold 67108865 bytes, over the limit of 67108864 bytes"},
		{binaryStoreLimit - binaryPutLimit, binaryPutLimit, "put", 0, ""},
	} {
		if status, reason := binaryRefusal(check.total, check.length, check.operation); status != check.status || reason != check.reason {
			t.Fatalf("%v: %d %q", check, status, reason)
		}
	}
	if body := binaryErrorBody(`a "b"`); body != `{"error":"a \"b\""}` {
		t.Fatalf("the body %s", body)
	}
}

// The sender is the Origin header, else the origin of the main document; a navigation has no sender.
// contract: platform.windows.document.keeps-the-binary-store
func TestTheSenderIsTheOriginHeaderOrElseTheMainDocument(t *testing.T) {
	for _, check := range []struct {
		origin     string
		hasOrigin  bool
		source     string
		navigation bool
		sender     string
		sent       bool
	}{
		{"https://example.com", true, "soksak://notes/index.html", false, "https://example.com", true},
		{"", false, "soksak://notes/index.html?a#b", false, "soksak://notes", true},
		{"", false, "http://localhost:8080/a", false, "http://localhost:8080", true},
		{"", false, "about:blank", false, "null", true},
		{"soksak://notes", true, "soksak://notes/index.html", true, "", false},
	} {
		if sender, sent := binarySender(check.origin, check.hasOrigin, check.source, check.navigation); sender != check.sender || sent != check.sent {
			t.Fatalf("%v: %q %v", check, sender, sent)
		}
	}
}

// The binary path answers only a document of the plugin of the region: another host, a navigation and another sender are refused
// with 403 before the method, a wrong method with 405; other paths are no binary path.
// contract: platform.windows.document.keeps-the-binary-store
func TestABinaryRequestIsAnsweredOnlyForADocumentOfItsPlugin(t *testing.T) {
	for _, check := range []struct {
		address, method, sender string
		sent                    bool
		kind                    binaryKind
		id                      string
		status                  int
		reason                  string
	}{
		{"soksak://notes/.binary", "POST", "soksak://notes", true, binaryUpload, "", 0, ""},
		{"soksak://notes/.binary/abc?x", "GET", "soksak://notes", true, binaryDownload, "abc", 0, ""},
		{"soksak://notes/index.html", "GET", "soksak://notes", true, binaryNone, "", 0, ""},
		{"soksak://notes/.binaryx", "GET", "soksak://notes", true, binaryNone, "", 0, ""},
		{"soksak://other/.binary", "POST", "soksak://notes", true, binaryRefused, "", 403,
			"soksak://other/.binary is not a binary path of plugin notes"},
		{"soksak://notes/.binary/abc", "GET", "", false, binaryRefused, "", 403,
			"soksak://notes/.binary/abc is a navigation, not a request of a document of plugin notes"},
		{"soksak://notes/.binary", "PUT", "https://example.com", true, binaryRefused, "", 403,
			"soksak://notes/.binary is sent by https://example.com, not by a document of plugin notes"},
		{"soksak://notes/.binary", "GET", "soksak://notes", true, binaryRefused, "", 405, "soksak://notes/.binary does not take GET"},
		{"soksak://notes/.binary/abc", "POST", "soksak://notes", true, binaryRefused, "", 405, "soksak://notes/.binary/abc does not take POST"},
	} {
		kind, id, status, reason := binaryRequest("notes", check.address, check.method, check.sender, check.sent)
		if kind != check.kind || id != check.id || status != check.status || reason != check.reason {
			t.Fatalf("%v: %v %q %d %q", check, kind, id, status, reason)
		}
	}
}

// The native put and take of a region keep the bytes under a minted id once; a closed region refuses both with the texts of Linux.
// contract: platform.windows.document.keeps-the-binary-store
func TestARegionPutsAndTakesItsBinaries(t *testing.T) {
	holdDesktop(t)
	window := topLevelWindow(t)
	host := testSurface(t, window)
	document, _ := testRegion(t, host, "binary")
	if _, err := (implementation{}).PutDocumentBinary(document, nil, "text/plain"); err == nil || err.Error() != "the put holds no bytes" {
		t.Fatalf("an empty put: %v", err)
	}
	id, err := implementation{}.PutDocumentBinary(document, []byte("abc"), "text/plain")
	if err != nil {
		t.Fatal(err)
	}
	if bytes, err := (implementation{}).TakeDocumentBinary(document, id); err != nil || string(bytes) != "abc" {
		t.Fatalf("the take %q %v", bytes, err)
	}
	if _, err := (implementation{}).TakeDocumentBinary(document, id); err == nil || err.Error() != "the binary id is not stored" {
		t.Fatalf("a second take: %v", err)
	}
	kept, err := implementation{}.PutDocumentBinary(document, []byte("d"), "text/plain")
	if err != nil {
		t.Fatal(err)
	}
	if err := closeDocument(document); err != nil {
		t.Fatal(err)
	}
	if _, err := (implementation{}).TakeDocumentBinary(document, kept); err == nil || err.Error() != "the document region is closed" {
		t.Fatalf("a take of a closed region: %v", err)
	}
	if _, err := (implementation{}).PutDocumentBinary(document, []byte("d"), "text/plain"); err == nil ||
		err.Error() != "the document region is closed" {
		t.Fatalf("a put of a closed region: %v", err)
	}
}

// A page of the plugin uploads bytes with their type and downloads them once through the scheme.
// contract: platform.windows.document.keeps-the-binary-store
func TestAPageOfThePluginUploadsAndDownloadsItsBytes(t *testing.T) {
	holdDesktop(t)
	window := topLevelWindow(t)
	host := testSurface(t, window)
	root := filepath.Join(os.TempDir(), fmt.Sprintf("soksak-document-binary-%d", os.Getpid()))
	folder := filepath.Join(root, "plugin")
	if err := os.MkdirAll(folder, 0o755); err != nil {
		t.Fatal(err)
	}
	page := `<!doctype html><script>(async () => {
const up = await fetch('/.binary', {method: 'POST', body: new Uint8Array([1, 2, 3]), headers: {'Content-Type': 'application/x-test'}}).then((r) => r.json());
const down = await fetch('/.binary/' + up.id);
const bytes = new Uint8Array(await down.arrayBuffer());
const again = await fetch('/.binary/' + up.id);
document.title = [up.length, down.headers.get('content-type'), bytes.join(','), again.status].join(' ');
})()</script>`
	if err := os.WriteFile(filepath.Join(folder, "index.html"), []byte(page), 0o644); err != nil {
		t.Fatal(err)
	}
	var states []string
	document, err := implementation{}.CreateDocument(windowPointer(host), platform.DocumentOptions{Directory: filepath.Join(root, "store"),
		Folder: folder, Plugin: "test", Label: "test"}, func(state string) { states = append(states, state) })
	if err != nil {
		t.Fatalf("the document region was not created: %v", err)
	}
	if loaded, err := loadDocument(document, "soksak://test/index.html"); !loaded || err != nil {
		t.Fatalf("the page was not loaded: %v, %v", loaded, err)
	}
	answered := func() bool {
		for _, text := range states {
			var state map[string]any
			if json.Unmarshal([]byte(text), &state) == nil && state["title"] == "3 application/x-test 1,2,3 404" {
				return true
			}
		}
		return false
	}
	// The first environment of a test process starts the browser process of WebView2, which can take longer than one wait.
	if !runMessagesUntil(answered) && !runMessagesUntil(answered) {
		t.Fatalf("the bytes did not pass: %v", states)
	}
	if err := closeDocument(document); err != nil {
		t.Fatal(err)
	}
}

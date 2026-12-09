//go:build windows

package windows

import (
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"testing"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// The environment of every region registers the scheme soksak as secure, with an authority (the plugin) and no other origin that may
// request it.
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
	origins := uint32(1)
	var allowed uintptr
	if result := comCall(registration, registrationGetAllowedOrigins, uintptr(unsafe.Pointer(&origins)),
		uintptr(unsafe.Pointer(&allowed))); failedResult(result) || origins != 0 {
		t.Fatalf("another origin may request the scheme: %#x, %d", result, origins)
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

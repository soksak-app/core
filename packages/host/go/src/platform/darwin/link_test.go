//go:build darwin

package darwin

// The link opening of the Go module against the answers of the native library. The library opens the link through AppKit on the
// main thread, which a test of this package does not run, so the test replaces the bound function with one that answers as the
// library answers, in a text that the library allocates, which the module frees.

import (
	"testing"
	"unsafe"
)

// An accepted opening answers no error, a refused one answers the refusal of the library and frees it, and a URL with a NUL byte
// is refused before the library.
// contract: platform.darwin.link-opening-answers-the-refusal-of-the-library
func TestOpenLinkReturnsTheFailureOfTheLibrary(t *testing.T) {
	savedOpen, savedFree := native.MainSpLinkOpen, native.Free
	t.Cleanup(func() { native.MainSpLinkOpen, native.Free = savedOpen, savedFree })
	var given []string
	var refusal *byte
	failure := ""
	native.MainSpLinkOpen = func(url *byte) *byte {
		given = append(given, native.GoString(url))
		if failure == "" {
			return nil
		}
		refusal = native.CString(failure)
		return refusal
	}
	freedRefusal := 0
	native.Free = func(pointer unsafe.Pointer) {
		if refusal != nil && pointer == unsafe.Pointer(refusal) {
			freedRefusal++
		}
		savedFree(pointer)
	}
	if err := (implementation{}).OpenLink("https://example.com/"); err != nil {
		t.Errorf("an accepted opening answered %v", err)
	}
	failure = "NSWorkspace did not open the link URL"
	if err := (implementation{}).OpenLink("mailto:someone@example.com"); err == nil || err.Error() != failure || freedRefusal != 1 {
		t.Errorf("a refused opening answered %v and freed the refusal %d times, want %q and one free", err, freedRefusal, failure)
	}
	if err := (implementation{}).OpenLink("https://example.com/\x00"); err == nil || err.Error() != "link URL contains a NUL byte" {
		t.Errorf("a URL with a NUL byte answered %v", err)
	}
	if len(given) != 2 || given[0] != "https://example.com/" || given[1] != "mailto:someone@example.com" {
		t.Errorf("the library received %q, want the two URLs without NUL", given)
	}
}

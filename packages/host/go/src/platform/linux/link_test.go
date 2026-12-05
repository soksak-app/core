//go:build linux

package linux

// The link opening of the Go module against the answers of the native library. The library asks the portal on the main thread,
// which a Go test does not run, so the test replaces the bound function with one that answers as the library answers
// (packages/native/tests/platform/linux/link_test.c checks the library itself), in a text that the library allocates, which the
// module frees.

import "testing"

// contract: platform.linux.link-opening-answers-the-refusal-of-the-library
func TestOpenLinkReturnsTheFailureOfTheLibrary(t *testing.T) {
	if err := ensureNative(); err != nil {
		t.Fatal(err)
	}
	saved := mainSpLinkOpen
	t.Cleanup(func() { mainSpLinkOpen = saved })
	var given []string
	failure := ""
	mainSpLinkOpen = func(url string) *byte {
		given = append(given, url)
		if failure == "" {
			return nil
		}
		return strdup(failure)
	}
	if err := (implementation{}).OpenLink("https://example.com/"); err != nil {
		t.Errorf("an accepted opening answered %v", err)
	}
	failure = "the OpenURI portal does not open the link URL: refused"
	if err := (implementation{}).OpenLink("mailto:someone@example.com"); err == nil || err.Error() != failure {
		t.Errorf("a refused opening answered %v, want %q", err, failure)
	}
	if err := (implementation{}).OpenLink("https://example.com/\x00"); err == nil || err.Error() != "link URL holds a NUL character" {
		t.Errorf("a URL with a NUL character answered %v", err)
	}
	if len(given) != 2 || given[0] != "https://example.com/" || given[1] != "mailto:someone@example.com" {
		t.Errorf("the library received %q, want the two URLs without NUL", given)
	}
}

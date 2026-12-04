//go:build linux

package linux

import (
	"strings"
	"testing"
)

// The start of the native library runs once: each later call answers the result of the first.
func TestTheNativeStartRunsOnce(t *testing.T) {
	first := ensureNative()
	if first != nil {
		t.Fatal(first)
	}
	if again := ensureNative(); again != first {
		t.Fatalf("a second start answered %v, want the answer of the first", again)
	}
	var worker, main bool
	mainThreadInstalled(&worker, &main)
	if !worker || !main {
		t.Fatalf("the started library holds the worker function %t and the main function %t, want both", worker, main)
	}
}

// A text of the library is copied up to its NUL byte and freed; a failure without a text names that defect.
func TestATextOfTheLibraryIsCopiedAndAMissingTextIsNamed(t *testing.T) {
	if err := ensureNative(); err != nil {
		t.Fatal(err)
	}
	if got := ownedText(strdup("native text")); got != "native text" {
		t.Fatalf("the owned text is %q, want native text", got)
	}
	if got := goString(nil); got != "" {
		t.Fatalf("a nil text is %q, want empty", got)
	}
	if got := ownedText(nil); !strings.Contains(got, "without its error text") {
		t.Fatalf("a missing failure text is %q, want the defect of the library", got)
	}
	if err := installed("native callbacks", nil); err != nil {
		t.Fatalf("a table installation without a failure is %v", err)
	}
	if err := installed("native callbacks", &[]byte("refused\x00")[0]); err == nil || err.Error() != "native callbacks: refused" {
		t.Fatalf("a refused table installation is %v, want native callbacks: refused", err)
	}
}

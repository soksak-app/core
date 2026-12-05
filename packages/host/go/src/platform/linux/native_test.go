//go:build linux

package linux

import (
	"runtime"
	"strings"
	"sync"
	"testing"
)

// The start of the native library runs once: each later call answers the result of the first.
// contract: platform.native.start-runs-once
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

// A thread that the process started is not the main thread. Three goroutines that hold their threads at the same time run on
// three distinct threads, of which at most one is the main thread, so at least two of them answer that their thread is not the
// main thread.
// contract: platform.native.started-thread-is-not-the-main-thread
func TestAStartedThreadIsNotTheMainThread(t *testing.T) {
	const threads = 3
	var held, answered sync.WaitGroup
	held.Add(threads)
	answered.Add(threads)
	release := make(chan struct{})
	answers := make([]bool, threads)
	for index := range threads {
		go func() {
			runtime.LockOSThread()
			defer runtime.UnlockOSThread()
			defer answered.Done()
			held.Done()
			<-release
			answers[index] = isMainThread()
		}()
	}
	held.Wait()
	close(release)
	answered.Wait()
	main := 0
	for _, answer := range answers {
		if answer {
			main++
		}
	}
	if main > 1 {
		t.Fatalf("%d of %d distinct threads answered that they are the main thread, want at most one", main, threads)
	}
}

// A text of the library is copied up to its NUL byte and freed; a failure without a text names that defect.
// contract: platform.native.table-installation-answers-its-failure-text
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

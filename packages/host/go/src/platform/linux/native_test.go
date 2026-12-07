//go:build linux

package linux

import (
	"runtime"
	"strings"
	"sync"
	"testing"

	fixture "github.com/soksak-app/core/packages/host/go/tests/platform/linux/standalone"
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
		t.Fatalf("the started protocol installed the worker function %t and the main function %t, want both", worker, main)
	}
}

// A thread that the process started is not the worker of the main-thread protocol unless it is the thread of the worker loop, so
// three goroutines that hold three distinct threads at the same time answer through the worker query of the library that none of
// them is the worker.
// contract: platform.native.started-thread-is-not-the-main-thread
func TestAStartedThreadIsNotTheMainThread(t *testing.T) {
	if err := ensureNative(); err != nil {
		t.Fatal(err)
	}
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
			answers[index] = onWorker()
		}()
	}
	held.Wait()
	close(release)
	answered.Wait()
	for index, answer := range answers {
		if answer {
			t.Fatalf("the started thread %d answered that it is the worker", index)
		}
	}
}

// The start of the host fails with the name of each main-thread function that the library does not hold, and the start of the
// protocol installs both; a second start and a start on another thread fail before the library is called.
// contract: host.main-thread.start-requires-both-functions
func TestTheStartNamesEachMainThreadFunctionThatIsNotInstalled(t *testing.T) {
	if err := ensureNative(); err != nil {
		t.Fatal(err)
	}
	const starts = "; the framework adapter starts the main-thread protocol of the native library through StartMainThread of the Linux module before the start of the host"
	for _, c := range []struct {
		name         string
		worker, main bool
		want         string
	}{
		{"no function", false, false, "main-thread functions are not installed: hostRunOnWorker and hostRunOnMain" + starts},
		{"no hostRunOnMain", true, false, "main-thread functions are not installed: hostRunOnMain" + starts},
		{"no hostRunOnWorker", false, true, "main-thread functions are not installed: hostRunOnWorker" + starts},
	} {
		if err := missingMainThread(c.worker, c.main); err == nil || err.Error() != c.want {
			t.Fatalf("%s: the start failed with %v, want %q", c.name, err, c.want)
		}
	}
	if err := (implementation{}).RequireMainThread(); err != nil {
		t.Fatalf("the start after the start of the protocol failed with %v", err)
	}
	handoffs, err := fixture.TestOnlyHandoffs()
	if err != nil {
		t.Fatal(err)
	}
	if _, err := StartMainThread(handoffs.Call, handoffs.Enter); err == nil || err.Error() != "the main-thread protocol of the native library is already started" {
		t.Fatalf("a second start answered %v, want that the protocol is already started", err)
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

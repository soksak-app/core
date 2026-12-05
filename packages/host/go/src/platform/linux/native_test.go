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
		t.Fatalf("the started library holds the worker function %t and the main function %t, want both", worker, main)
	}
}

// A thread that the process started is not the thread of the tasks of the library. The tests install the test main-thread
// functions, whose tasks run on the main thread, so three goroutines that hold three distinct threads at the same time answer
// through the worker query of the module that at most one of them is the worker.
// contract: platform.native.started-thread-is-not-the-main-thread
func TestAStartedThreadIsNotTheMainThread(t *testing.T) {
	const threads = 3
	var held, answered sync.WaitGroup
	held.Add(threads)
	answered.Add(threads)
	release := make(chan struct{})
	answers := make([]bool, threads)
	failures := make([]error, threads)
	for index := range threads {
		go func() {
			runtime.LockOSThread()
			defer runtime.UnlockOSThread()
			defer answered.Done()
			held.Done()
			<-release
			answers[index], failures[index] = onWorker()
		}()
	}
	held.Wait()
	close(release)
	answered.Wait()
	worker := 0
	for index, answer := range answers {
		if failures[index] != nil {
			t.Fatal(failures[index])
		}
		if answer {
			worker++
		}
	}
	if worker > 1 {
		t.Fatalf("%d of %d distinct threads answered that they are the worker, want at most one", worker, threads)
	}
}

// The start of the host fails with the name of each main-thread function that the framework did not install, and an installation
// after the start of the library is passed to the library at once.
// contract: host.main-thread.start-requires-both-functions
func TestTheStartNamesEachMainThreadFunctionThatIsNotInstalled(t *testing.T) {
	if err := ensureNative(); err != nil {
		t.Fatal(err)
	}
	functions, err := fixture.TestOnlyMainThread()
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { InstallMainThread(functions.Worker, functions.Main, functions.IsWorker) })
	const installs = "; the framework adapter installs them through InstallMainThread of the Linux module before the start of the library"
	worker, main, query := functions.Worker, functions.Main, functions.IsWorker
	for _, c := range []struct {
		name                   string
		worker, main, isWorker uintptr
		want                   string
	}{
		{"no function", 0, 0, 0, "main-thread functions are not installed: hostRunOnWorker, hostRunOnMain and isWorker" + installs},
		{"no hostRunOnMain", worker, 0, query, "main-thread functions are not installed: hostRunOnMain" + installs},
		{"no hostRunOnWorker", 0, main, query, "main-thread functions are not installed: hostRunOnWorker" + installs},
		{"no isWorker", worker, main, 0, "main-thread functions are not installed: isWorker" + installs},
		{"every function", worker, main, query, ""},
	} {
		t.Run(c.name, func(t *testing.T) {
			InstallMainThread(c.worker, c.main, c.isWorker)
			var installedWorker, installedMain bool
			mainThreadInstalled(&installedWorker, &installedMain)
			if installedWorker != (c.worker != 0) || installedMain != (c.main != 0) {
				t.Fatalf("the library holds the worker function %t and the main function %t after the installation", installedWorker, installedMain)
			}
			err := implementation{}.RequireMainThread()
			if c.want == "" {
				if err != nil {
					t.Fatal(err)
				}
				return
			}
			if err == nil || err.Error() != c.want {
				t.Fatalf("the start failed with %v, want %q", err, c.want)
			}
		})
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

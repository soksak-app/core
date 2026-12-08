//go:build windows

package windows_test

// Tests of the native test interface of Windows (window.go, main_page.go). The windows and the WebView2 of the interface belong to the
// UI thread of the platform, the main thread of the process, so the main goroutine runs the message loop of the tests there
// (tests/platform), and the tests run on goroutines of their own and hand each call to the main thread (onMainThread).

import (
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"runtime"
	"sync"
	"testing"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	testplatform "github.com/soksak-app/core/packages/host/go/tests/platform"
	"github.com/soksak-app/core/packages/host/go/tests/platform/windows"
)

// An init function runs on the main thread, and the lock keeps the main goroutine there.
func init() { runtime.LockOSThread() }

var mainThread struct {
	sync.Mutex
	steps  []func()
	signal func()
}

// onMainThread runs step on the main thread and returns when it returned. A step does not call it.
func onMainThread(step func()) {
	done := make(chan struct{})
	mainThread.Lock()
	mainThread.steps = append(mainThread.steps, func() {
		defer close(done)
		step()
	})
	mainThread.Unlock()
	mainThread.signal()
	<-done
}

// runMainThreadSteps runs the queued steps. The message loop calls it on the main thread.
func runMainThreadSteps() {
	mainThread.Lock()
	steps := mainThread.steps
	mainThread.steps = nil
	mainThread.Unlock()
	for _, step := range steps {
		step()
	}
}

// TestMain makes the main thread the UI thread of the platform and runs the message loop there while the tests run, and ends the
// native test interface after them, as the tests of the host do.
func TestMain(m *testing.M) {
	testplatform.InstallMainThread()
	loop, err := testplatform.StartMainLoop(runMainThreadSteps)
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	mainThread.signal = loop.Signal
	finished := make(chan int, 1)
	go func() {
		code := m.Run()
		if err := windows.EndNativeTest(onMainThread); err != nil {
			fmt.Fprintf(os.Stderr, "the native test interface did not end: %v\n", err)
			if code == 0 {
				code = 1
			}
		}
		// The stop is a step, so it ends a loop that runs.
		onMainThread(loop.Stop)
		finished <- code
	}()
	loop.Run()
	os.Exit(<-finished)
}

// contract: verification.native-test-facade.windows-main-page-is-a-webview2
func TestTheMainPageOfATestWindowIsTheRegisteredWebView2ThatFillsItsClientArea(t *testing.T) {
	window := windows.WindowWithMainPage(t, onMainThread, 320, 200, "main-page.html")
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	var facts string
	var mainErr, factsErr error
	onMainThread(func() {
		var main unsafe.Pointer
		main, mainErr = system.MainWebview(window)
		if mainErr == nil && main == nil {
			mainErr = errors.New("the main web view is nil")
		}
		var begun platform.WindowFactsRead
		begun, factsErr = system.WindowFactsBegin(window)
		if factsErr == nil {
			facts, factsErr = system.WindowFactsFinish(begun)
		}
	})
	if mainErr != nil {
		t.Fatalf("the window has no main web view: %v", mainErr)
	}
	if factsErr != nil {
		t.Fatalf("the platform reads no facts of the window: %v", factsErr)
	}
	var read struct {
		Webviews []struct {
			Width, Height float64
			Document      bool
		}
	}
	if err := json.Unmarshal([]byte(facts), &read); err != nil {
		t.Fatalf("the facts of the window are not JSON: %v: %s", err, facts)
	}
	if len(read.Webviews) != 1 || read.Webviews[0].Document || read.Webviews[0].Width != 320 || read.Webviews[0].Height != 200 {
		t.Fatalf("the window holds the web views %+v, want the main web view of the size of the window", read.Webviews)
	}
}

// contract: verification.native-test-facade.windows-main-page-is-a-webview2
func TestTheMainPagesOfTwoTestWindowsAreTwoWebViews(t *testing.T) {
	first := windows.TitledWindowWithMainPage(t, onMainThread, 300, 200, "main-page.html")
	second := windows.WindowWithMainPage(t, onMainThread, 300, 200, "main-page.html")
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	var one, two unsafe.Pointer
	var oneErr, twoErr error
	onMainThread(func() {
		one, oneErr = system.MainWebview(first)
		two, twoErr = system.MainWebview(second)
	})
	if oneErr != nil || twoErr != nil {
		t.Fatalf("main web views: %v; %v", oneErr, twoErr)
	}
	if one == two {
		t.Fatal("two windows share one main web view")
	}
}

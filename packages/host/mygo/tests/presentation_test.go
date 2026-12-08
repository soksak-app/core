//go:build e2e

package adapter_test

// Checks the frames of a window of the mygo framework adapter. A frame presents only on a display, so these tests are end-to-end
// checks (docs/operations/examples.md#test-kinds).

import (
	"slices"
	"strings"
	"testing"

	"github.com/egoist/mygo"

	host "github.com/soksak-app/core/packages/host/go/src"
	"github.com/soksak-app/core/packages/host/go/src/platform"
	adapter "github.com/soksak-app/core/packages/host/mygo/src"
	"github.com/soksak-app/core/packages/host/mygo/tests/support"
)

// The window goes on the screen only after its first frame. The check reads whether the window is ordered in, not the event
// WindowShow: that event reports a change of the occlusion of the window, and a window of an application that is not active opens
// behind every window (docs/spec/hosts.md#launch-activation), where windows of other applications may cover all of it and its
// occlusion never changes (docs/spec/native-surfaces.md#image-regions). TestE2EAWindowHearsWhenAnotherCoversIt checks the event.
func TestE2EShowWaitsForTheFirstFrame(t *testing.T) {
	_, workbench, window := support.Open(t, "show")
	window.Show()
	support.Wait(t, "the show", window.Window().IsVisible, window.Window().OnShow)
	if !slices.Contains(workbench.Received(), "draw show") {
		t.Fatalf("the window showed before it drew: %v", workbench.Received())
	}
}

// A window that the host shows goes on the screen with the first screen of its workbench, and a check may size and move it before
// that, as e2e/window-occlusion.test.mjs does with the project window that covers the window of the check. The frame set while the
// window waited is the frame it goes on the screen with. The window starts behind the windows of a person, whose cover decides
// whether the window below can hear a change of its occlusion, so the check judges the frame only (docs/spec/hosts.md#launch-activation).
func TestE2EAWindowMovedBeforeItsFirstScreenKeepsItsFrame(t *testing.T) {
	framework, workbench, below := support.Open(t, "below")
	below.Show()
	support.Wait(t, "the window below", below.Window().IsVisible, below.Window().OnShow)
	workbench.HoldFirstScreen()
	above := framework.NewWindow(host.WindowOptions{Name: "above", Title: "soksak", Width: 400, Height: 300}).(*adapter.Frontend)
	t.Cleanup(above.Window().Destroy)
	above.Show()
	support.Wait(t, "the start of the window above", func() bool { return slices.Contains(workbench.Received(), "shown above") }, workbench.OnRecord)
	if above.Window().IsVisible() {
		t.Fatal("the window above went on the screen before the first screen of its workbench")
	}
	x, y := below.Position()
	above.SetSize(600, 500)
	above.SetPosition(x-100, y-100)
	mygo.RunOnMain(above.FirstScreen)
	support.Wait(t, "the window above", above.Window().IsVisible, above.Window().OnShow)
	if ax, ay := above.Position(); ax != x-100 || ay != y-100 {
		t.Fatalf("the window above went on the screen at %v,%v, not at the position %v,%v set before its first screen", ax, ay, x-100, y-100)
	}
}

// presentation runs the presentation notice as a step of the main thread and returns its result.
func presentation(t *testing.T, window *adapter.Frontend) error {
	t.Helper()
	result := make(chan error, 1)
	var failed error
	mygo.RunOnMain(func() { failed = window.AfterPresentation(func(err error) { result <- err }) })
	if failed != nil {
		return failed
	}
	return <-result
}

func TestE2EThePresentationNoticeCallsBackAfterTheFrame(t *testing.T) {
	_, _, window := support.Open(t, "presentation")
	if err := presentation(t, window); err != nil {
		t.Fatalf("the presentation notice failed: %v", err)
	}
	// A frame of an unchanged scene presents nothing, and the content is on the screen.
	if err := presentation(t, window); err != nil {
		t.Fatalf("the notice of an unchanged scene failed: %v", err)
	}
}

func TestE2EThePresentationNoticeReportsAWindowThatClosed(t *testing.T) {
	_, _, window := support.Open(t, "presentation-closed")
	result := make(chan error, 1)
	var failed error
	mygo.RunOnMain(func() {
		failed = window.AfterPresentation(func(err error) { result <- err })
		window.Window().Destroy()
	})
	if failed != nil {
		t.Fatal(failed)
	}
	if err := <-result; err == nil || !strings.Contains(err.Error(), "did not present") {
		t.Fatalf("the notice of a closed window reported %v", err)
	}
}

// settle runs the settled wait of the platform over the settled presentation of window. Call it on the main thread.
func settle(window *adapter.Frontend, done func(displayed float64, err error)) error {
	system, err := platform.Current()
	if err != nil {
		return err
	}
	present, err := window.SettledPresentation()
	if err != nil {
		return err
	}
	return system.AfterSettled(window.NativeWindow(), present, done)
}

func TestE2ETheSettledPresentationCallsBackOnTheMainThread(t *testing.T) {
	_, workbench, window := support.Open(t, "settled")
	type settled struct {
		displayed float64
		err       error
	}
	result := make(chan settled, 1)
	var failed error
	mygo.RunOnMain(func() {
		failed = settle(window, func(displayed float64, err error) { result <- settled{displayed, err} })
	})
	if failed != nil {
		t.Fatal(failed)
	}
	if got := <-result; got.err != nil || got.displayed <= 0 {
		t.Fatalf("the settled presentation reported %+v", got)
	}
	if !slices.Contains(workbench.Received(), "draw settled") {
		t.Fatalf("the window settled without a frame of its workbench: %v", workbench.Received())
	}
}

// settledAfter fails unless the last frame of window, which ended before a step of the main thread that runs after it, asked for no
// frame after it: a settled window draws no frame until a request.
func settledAfter(t *testing.T, window *adapter.Frontend) {
	t.Helper()
	mygo.RunOnMain(func() {})
	if got := window.Frames().Counters(); !*got.Settled {
		t.Fatalf("window %s asked for a frame after its frame", window.Name())
	}
}

// held opens a window of a framework whose surface layout transactions hold frames.
func held(t *testing.T, name string) (*adapter.Framework, *support.SceneWorkbench, *adapter.Frontend) {
	t.Helper()
	framework, workbench, window := support.Open(t, name)
	if err := framework.ObserveLayout(); err != nil {
		t.Fatal(err)
	}
	if err := presentation(t, window); err != nil {
		t.Fatal(err)
	}
	return framework, workbench, window
}

// begin starts a surface layout transaction of window and returns the commit of it.
func begin(t *testing.T, window *adapter.Frontend, ticket uint64) (commit func()) {
	t.Helper()
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	ready := make(chan bool, 1)
	mygo.RunOnMain(func() {
		err = system.BeginLayout(window.NativeWindow(), ticket, func(allowed bool) { ready <- allowed })
	})
	if err != nil {
		t.Fatal(err)
	}
	if !<-ready {
		t.Fatal("the transaction did not start")
	}
	return func() {
		t.Helper()
		var committed bool
		mygo.RunOnMain(func() { committed = system.CommitLayout(window.NativeWindow(), ticket) })
		if !committed {
			t.Fatal("the transaction did not commit")
		}
	}
}

func TestE2EARecordingHoldsTheRequestAndThePresentationOfTheFrameOfATransaction(t *testing.T) {
	_, _, window := held(t, "recording")
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	capture, ok := system.(platform.Capturer)
	if !ok {
		t.Fatal("the platform has no capture")
	}
	mygo.RunOnMain(capture.LayoutTraceStart)
	commit := begin(t, window, 9)
	if err := presentation(t, window); err != nil {
		t.Fatal(err)
	}
	commit()
	// A notice outside a transaction belongs to no transaction, so it adds no record.
	if err := presentation(t, window); err != nil {
		t.Fatal(err)
	}
	var records []platform.LayoutRecord
	mygo.RunOnMain(func() { records, err = capture.LayoutTraceStop() })
	if err != nil {
		t.Fatal(err)
	}
	if len(records) != 1 {
		t.Fatalf("the recording holds %d transactions, want one: %v", len(records), records)
	}
	record := records[0]
	if record.Ticket != 9 {
		t.Fatalf("the record has the ticket %v, want 9", record.Ticket)
	}
	if !(record.Begun <= record.Requested && record.Requested <= record.Presented && record.Presented <= record.Committed) {
		t.Fatalf("begun %v, requested %v, presented %v, committed %v are not in this order", record.Begun, record.Requested, record.Presented, record.Committed)
	}
	if record.CommitPath != "present" {
		t.Fatalf("the record names the commit path %q, want the presentation of the host", record.CommitPath)
	}
}

// draws returns how many frames the workbench drew in window.
func draws(workbench *support.SceneWorkbench, name string) int {
	count := 0
	for _, record := range workbench.Received() {
		if record == "draw "+name {
			count++
		}
	}
	return count
}

// drawsNothing fails unless window holds its frames after the requests made before it (support.HoldsFrames) and drew none of them.
func drawsNothing(t *testing.T, workbench *support.SceneWorkbench, window *adapter.Frontend) {
	t.Helper()
	name := window.Name()
	before := draws(workbench, name)
	support.HoldsFrames(t, window)
	if after := draws(workbench, name); after != before {
		t.Fatalf("window %s drew %d frames while it holds its frames", name, after-before)
	}
}

func TestE2ETheNoticeHoldsTheFramesOfTheWindowUntilTheTransactionEnds(t *testing.T) {
	_, workbench, window := held(t, "hold")
	commit := begin(t, window, 1)
	result := make(chan error, 1)
	var failed error
	// The request in the callback runs in the step of the notice, after its hold.
	mygo.RunOnMain(func() {
		failed = window.AfterPresentation(func(err error) {
			result <- err
			window.Window().Invalidate()
		})
	})
	if failed != nil {
		t.Fatal(failed)
	}
	if err := <-result; err != nil {
		t.Fatalf("the notice failed: %v", err)
	}
	drawsNothing(t, workbench, window)
	before := draws(workbench, "hold")
	window.Window().Invalidate()
	drawsNothing(t, workbench, window)
	commit()
	support.Wait(t, "the frame after the transaction", func() bool { return draws(workbench, "hold") > before }, workbench.OnRecord)
	settledAfter(t, window)
	if count := draws(workbench, "hold") - before; count != 1 {
		t.Fatalf("the window drew %d frames after the transaction, want one", count)
	}
}

func TestE2EAResizeAndAZoomInATransactionDrawOneFrameAtTheEnd(t *testing.T) {
	_, workbench, window := held(t, "resize")
	commit := begin(t, window, 1)
	if err := presentation(t, window); err != nil {
		t.Fatal(err)
	}
	before := draws(workbench, "resize")
	window.Window().SetSize(520, 410)
	drawsNothing(t, workbench, window)
	window.Window().Maximize()
	drawsNothing(t, workbench, window)
	commit()
	support.Wait(t, "the frame after the transaction", func() bool { return draws(workbench, "resize") > before }, workbench.OnRecord)
	settledAfter(t, window)
	if count := draws(workbench, "resize") - before; count != 1 {
		t.Fatalf("the window drew %d frames after the transaction, want one", count)
	}
}

func TestE2EATransactionHoldsTheOtherWindowsAndTheWindowsOpenedMeanwhile(t *testing.T) {
	framework, workbench, first := held(t, "first")
	second := framework.NewWindow(host.WindowOptions{Name: "second", Title: "soksak", Width: 400, Height: 300}).(*adapter.Frontend)
	t.Cleanup(second.Window().Destroy)
	if err := presentation(t, second); err != nil {
		t.Fatal(err)
	}
	before := draws(workbench, "second")
	commit := begin(t, first, 1)
	second.Window().Invalidate()
	third := framework.NewWindow(host.WindowOptions{Name: "third", Title: "soksak", Width: 400, Height: 300}).(*adapter.Frontend)
	t.Cleanup(third.Window().Destroy)
	drawsNothing(t, workbench, second)
	if count := draws(workbench, "third"); count != 0 {
		t.Fatalf("the window opened meanwhile drew %d frames", count)
	}
	commit()
	support.Wait(t, "the frame of the other window", func() bool { return draws(workbench, "second") > before }, workbench.OnRecord)
	support.Wait(t, "the first frame of the window opened meanwhile", func() bool { return draws(workbench, "third") > 0 }, workbench.OnRecord)
}

func TestE2EANewerPreparationReleasesTheHoldOfItsWindow(t *testing.T) {
	_, _, window := held(t, "newer")
	begin(t, window, 1)
	if err := presentation(t, window); err != nil {
		t.Fatal(err)
	}
	commit := begin(t, window, 2)
	if err := presentation(t, window); err != nil {
		t.Fatalf("the notice of the newer preparation failed: %v", err)
	}
	commit()
}

// A preparation that takes over a transaction whose frame an earlier preparation asked for hears that frame: the window has held its
// frames since that frame, which drew the lines that the newer preparation places. The window changed meanwhile, as a resize does,
// so a second frame would wait for the commit that waits for the notice; the frame of the change presents after the commit
// (docs/spec/hosts.md#native-views).
func TestE2EAPreparationAfterTheFrameOfItsTransactionHearsThatFrame(t *testing.T) {
	_, _, window := held(t, "newer-changed")
	begin(t, window, 1)
	window.Window().SetSize(520, 410)
	if err := presentation(t, window); err != nil {
		t.Fatal(err)
	}
	commit := begin(t, window, 2)
	window.Window().SetSize(560, 430)
	result := make(chan error, 1)
	var failed error
	mygo.RunOnMain(func() { failed = window.AfterPresentation(func(err error) { result <- err }) })
	if failed != nil {
		t.Fatal(failed)
	}
	// A notice that waits for the commit, which comes after it, leaves the check to the limit of its runner.
	if err := <-result; err != nil {
		t.Fatalf("the notice of the newer preparation failed: %v", err)
	}
	commit()
	if err := presentation(t, window); err != nil {
		t.Fatalf("the frame after the commit did not present: %v", err)
	}
}

// A frame that draws other surface lines opens the layout of its window while it builds and presents in it, and the preparation of
// those lines takes the transaction over (docs/spec/hosts.md#native-views). That frame drew the lines that the preparation places, so
// it is the frame of the transaction, which the notice of the preparation hears: the window changes again before the preparation asks
// for its frame, as a resize does, and a second frame would wait for the commit that the preparation makes after its notice, which
// would hold the preparation until the host gives up. The frame of the change presents after the commit.
func TestE2EAPreparationThatTakesOverTheLayoutOfAFrameHearsItsFrame(t *testing.T) {
	_, workbench, window := held(t, "taken")
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	opened := make(chan error, 1)
	workbench.InNextDraw(func() { opened <- system.BeginLayout(window.NativeWindow(), 1, func(bool) {}) })
	window.Window().SetSize(520, 410)
	// A frame that never comes leaves the check to the limit of its runner.
	if err := <-opened; err != nil {
		t.Fatalf("the frame did not open the layout of its window: %v", err)
	}
	commit := begin(t, window, 2)
	window.Window().SetSize(560, 430)
	result := make(chan error, 1)
	var failed error
	mygo.RunOnMain(func() { failed = window.AfterPresentation(func(err error) { result <- err }) })
	if failed != nil {
		t.Fatal(failed)
	}
	// A notice that waits for the commit, which comes after it, leaves the check to the limit of its runner.
	if err := <-result; err != nil {
		t.Fatalf("the notice of the preparation that took the layout over failed: %v", err)
	}
	commit()
	if err := presentation(t, window); err != nil {
		t.Fatalf("the frame after the commit did not present: %v", err)
	}
}

// The frame that opens the layout of its window asks for no frame after it, so a window that changes nothing during the transaction
// is settled once that frame ended and draws no frame after the commit (docs/spec/hosts.md#native-views).
func TestE2EAFrameThatOpensTheLayoutLeavesItsWindowSettled(t *testing.T) {
	_, workbench, window := held(t, "opening-settled")
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	opened := make(chan error, 1)
	workbench.InNextDraw(func() { opened <- system.BeginLayout(window.NativeWindow(), 1, func(bool) {}) })
	mygo.RunOnMain(window.Invalidate)
	// A frame that never comes leaves the check to the limit of its runner.
	if err := <-opened; err != nil {
		t.Fatalf("the frame did not open the layout of its window: %v", err)
	}
	// The step runs after the frame that opened the layout ended.
	mygo.RunOnMain(func() {})
	if got := window.Frames().Counters(); !*got.Settled {
		t.Fatal("the frame that opened the layout asked for a frame after it")
	}
	commit := begin(t, window, 2)
	if err := presentation(t, window); err != nil {
		t.Fatalf("the notice of the preparation that took the layout over failed: %v", err)
	}
	commit()
	if got := window.Frames().Counters(); !*got.Settled {
		t.Fatal("the window asked for a frame after the commit of a transaction that changed nothing")
	}
}

func TestE2ETheSettledPresentationWaitsForTheTransactionOfAnotherWindow(t *testing.T) {
	framework, workbench, first := held(t, "owner")
	other := framework.NewWindow(host.WindowOptions{Name: "other", Title: "soksak", Width: 400, Height: 300}).(*adapter.Frontend)
	t.Cleanup(other.Window().Destroy)
	if err := presentation(t, other); err != nil {
		t.Fatal(err)
	}
	commit := begin(t, first, 1)
	result := make(chan error, 1)
	var failed error
	mygo.RunOnMain(func() {
		failed = settle(other, func(_ float64, err error) { result <- err })
		other.Window().Invalidate()
	})
	if failed != nil {
		t.Fatal(failed)
	}
	before := draws(workbench, "other")
	// The transaction holds the frames of the other window, so its settled presentation cannot answer before the commit.
	drawsNothing(t, workbench, other)
	select {
	case err := <-result:
		t.Fatalf("the settled presentation answered %v during the transaction of the other window", err)
	default:
	}
	commit()
	if err := <-result; err != nil {
		t.Fatalf("the settled presentation failed: %v", err)
	}
	if draws(workbench, "other") == before {
		t.Fatal("the settled presentation answered before the window drew")
	}
}

// A presentation notice asked outside a layout transaction waits for the release when the transaction of another window starts
// before its frame presents: the frame of the window presents after that commit, as the end capture of a check asks for the frame
// of window main while the closing project window prepares its layout (e2e/window-close.test.mjs).
func TestE2EANoticeAskedBeforeTheTransactionOfAnotherWindowWaitsForItsCommit(t *testing.T) {
	framework, workbench, first := held(t, "starter")
	other := framework.NewWindow(host.WindowOptions{Name: "waiter", Title: "soksak", Width: 400, Height: 300}).(*adapter.Frontend)
	t.Cleanup(other.Window().Destroy)
	if err := presentation(t, other); err != nil {
		t.Fatal(err)
	}
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	result := make(chan error, 1)
	ready := make(chan bool, 1)
	var failed error
	// The notice asks for a frame of the other window, and the transaction starts in the same step, before that frame.
	mygo.RunOnMain(func() {
		if failed = other.AfterPresentation(func(err error) { result <- err }); failed != nil {
			return
		}
		other.Window().Invalidate()
		failed = system.BeginLayout(first.NativeWindow(), 1, func(allowed bool) { ready <- allowed })
	})
	if failed != nil {
		t.Fatal(failed)
	}
	if !<-ready {
		t.Fatal("the transaction did not start")
	}
	before := draws(workbench, "waiter")
	drawsNothing(t, workbench, other)
	select {
	case err := <-result:
		t.Fatalf("the notice answered %v during the transaction of the other window", err)
	default:
	}
	var committed bool
	mygo.RunOnMain(func() { committed = system.CommitLayout(first.NativeWindow(), 1) })
	if !committed {
		t.Fatal("the transaction did not commit")
	}
	if err := <-result; err != nil {
		t.Fatalf("the notice failed after the commit: %v", err)
	}
	if draws(workbench, "waiter") == before {
		t.Fatal("the notice answered before the window drew")
	}
}

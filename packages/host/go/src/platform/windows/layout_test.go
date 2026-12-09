//go:build windows

package windows

import (
	"errors"
	"math"
	"reflect"
	"strings"
	"testing"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// layoutAnswer is the answer of a preparation of a test with its ticket.
type layoutAnswer struct {
	ticket  uint64
	allowed bool
}

// layoutAnswers records the answers of the preparations of a test in their order; answer makes the answer of a ticket.
type layoutAnswers struct{ got []layoutAnswer }

func (a *layoutAnswers) answer(ticket uint64) func(bool) {
	return func(allowed bool) { a.got = append(a.got, layoutAnswer{ticket, allowed}) }
}

func (a *layoutAnswers) expect(t *testing.T, want ...layoutAnswer) {
	t.Helper()
	if !reflect.DeepEqual(a.got, want) && !(len(a.got) == 0 && len(want) == 0) {
		t.Fatalf("answers %v, want %v", a.got, want)
	}
}

// watchLayoutEnds watches the ends of the transactions of window and returns the ends, in their order. The functions of
// WatchLayoutEnds stay for the process, so the function of a test notes only the ends of its own window.
func watchLayoutEnds(t *testing.T, window uintptr) *[]uintptr {
	t.Helper()
	var ends []uintptr
	if err := (implementation{}).WatchLayoutEnds(func(ended platform.Window) {
		if uintptr(ended) == window {
			ends = append(ends, window)
		}
	}); err != nil {
		t.Fatal(err)
	}
	return &ends
}

func beginLayout(t *testing.T, window uintptr, ticket uint64, answers *layoutAnswers) {
	t.Helper()
	if err := (implementation{}).BeginLayout(platform.Window(window), ticket, answers.answer(ticket)); err != nil {
		t.Fatal(err)
	}
}

func commitLayout(window uintptr, ticket uint64) bool {
	return (implementation{}).CommitLayout(platform.Window(window), ticket)
}

// contract: platform.windows.layout.begin-opens-and-commit-ends
func TestAPreparationOpensTheTransactionAndItsCommitEndsIt(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	ends := watchLayoutEnds(t, window)
	answers := &layoutAnswers{}
	beginLayout(t, window, 1, answers)
	answers.expect(t, layoutAnswer{1, true})
	if commitLayout(window, 2) {
		t.Fatal("another ticket committed the transaction")
	}
	if len(*ends) != 0 {
		t.Fatalf("ends %v before the commit", *ends)
	}
	if !commitLayout(window, 1) {
		t.Fatal("the open preparation did not commit")
	}
	if !reflect.DeepEqual(*ends, []uintptr{window}) {
		t.Fatalf("ends %v, want the window once", *ends)
	}
	if commitLayout(window, 1) {
		t.Fatal("an ended transaction committed again")
	}
}

// contract: platform.windows.layout.preparation-extends-the-open-transaction
func TestALaterPreparationExtendsTheOpenTransaction(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	ends := watchLayoutEnds(t, window)
	answers := &layoutAnswers{}
	beginLayout(t, window, 1, answers)
	beginLayout(t, window, 2, answers)
	answers.expect(t, layoutAnswer{1, true}, layoutAnswer{2, true})
	if commitLayout(window, 1) {
		t.Fatal("a preparation that was taken over committed")
	}
	if !commitLayout(window, 2) {
		t.Fatal("the open preparation did not commit")
	}
	if len(*ends) != 1 {
		t.Fatalf("ends %v, want one", *ends)
	}
}

// contract: platform.windows.layout.drawn-preparation-waits-for-the-end
func TestAPreparationAfterTheDrawingNoticeWaitsForTheEndOfTheTransaction(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	ends := watchLayoutEnds(t, window)
	answers := &layoutAnswers{}
	beginLayout(t, window, 1, answers)
	layoutDrawnNoticed(window, 1)
	beginLayout(t, window, 2, answers)
	answers.expect(t, layoutAnswer{1, true})
	if !commitLayout(window, 1) {
		t.Fatal("the drawn preparation did not commit")
	}
	if len(*ends) != 1 {
		t.Fatalf("ends %v, want one", *ends)
	}
	// The waiting preparation starts in the next turn, and a preparation of that turn starts behind it.
	beginLayout(t, window, 3, answers)
	answers.expect(t, layoutAnswer{1, true})
	if !runMessagesUntil(func() bool { return len(answers.got) == 3 }) {
		t.Fatalf("answers %v, want the waiting preparations started", answers.got)
	}
	answers.expect(t, layoutAnswer{1, true}, layoutAnswer{2, true}, layoutAnswer{3, true})
	if !commitLayout(window, 3) {
		t.Fatal("the open preparation did not commit")
	}
}

// contract: platform.windows.layout.cancel-refuses-and-ends
func TestTheCancelOfAWindowRefusesItsWaitingPreparationsAndEndsItsTransaction(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	ends := watchLayoutEnds(t, window)
	answers := &layoutAnswers{}
	if err := (implementation{}).CancelLayout(platform.Window(window)); err != nil {
		t.Fatal(err)
	}
	if len(*ends) != 0 {
		t.Fatal("a window without a transaction ended one")
	}
	beginLayout(t, window, 1, answers)
	layoutDrawnNoticed(window, 1)
	beginLayout(t, window, 2, answers)
	if err := (implementation{}).CancelLayout(platform.Window(window)); err != nil {
		t.Fatal(err)
	}
	answers.expect(t, layoutAnswer{1, true}, layoutAnswer{2, false})
	if len(*ends) != 1 {
		t.Fatalf("ends %v, want one", *ends)
	}
	if commitLayout(window, 1) {
		t.Fatal("a cancelled preparation committed")
	}
}

// contract: platform.windows.layout.cancel-of-a-ticket-names-one-preparation
func TestTheCancelOfATicketRefusesOrEndsOnlyThatTicket(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	ends := watchLayoutEnds(t, window)
	answers := &layoutAnswers{}
	beginLayout(t, window, 1, answers)
	layoutDrawnNoticed(window, 1)
	beginLayout(t, window, 2, answers)
	beginLayout(t, window, 3, answers)
	if err := (implementation{}).CancelLayoutTicket(platform.Window(window), 2); err != nil {
		t.Fatal(err)
	}
	answers.expect(t, layoutAnswer{1, true}, layoutAnswer{2, false})
	if len(*ends) != 0 {
		t.Fatal("the cancel of a waiting ticket ended the transaction")
	}
	if err := (implementation{}).CancelLayoutTicket(platform.Window(window), 1); err != nil {
		t.Fatal(err)
	}
	if len(*ends) != 1 {
		t.Fatalf("ends %v, want one", *ends)
	}
	if !runMessagesUntil(func() bool { return len(answers.got) == 3 }) {
		t.Fatalf("answers %v, want the waiting preparation started", answers.got)
	}
	answers.expect(t, layoutAnswer{1, true}, layoutAnswer{2, false}, layoutAnswer{3, true})
	if !commitLayout(window, 3) {
		t.Fatal("the open preparation did not commit")
	}
}

// contract: platform.windows.layout.destruction-cancels-the-transaction
func TestTheDestructionOfTheWindowCancelsItsTransaction(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	ends := watchLayoutEnds(t, window)
	answers := &layoutAnswers{}
	beginLayout(t, window, 1, answers)
	layoutDrawnNoticed(window, 1)
	beginLayout(t, window, 2, answers)
	destroyTestWindow(t, window)
	answers.expect(t, layoutAnswer{1, true}, layoutAnswer{2, false})
	if len(*ends) != 1 {
		t.Fatalf("ends %v, want one", *ends)
	}
}

// contract: platform.windows.layout.begin-needs-a-window
func TestAPreparationOfNoWindowIsRefused(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	destroyTestWindow(t, window)
	answers := &layoutAnswers{}
	if err := (implementation{}).BeginLayout(platform.Window(window), 1, answers.answer(1)); err == nil {
		t.Fatal("a preparation of no window began")
	}
	answers.expect(t)
}

// contract: platform.windows.layout.join-needs-the-open-ticket
func TestAViewJoinsNoTransactionOnWindows(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	answers := &layoutAnswers{}
	join := func(ticket uint64) (bool, error) {
		var view byte
		abandon, joined, err := (implementation{}).JoinView(platform.Window(window), ticket, unsafe.Pointer(&view), func() {}, func(string) {})
		if abandon != nil {
			t.Fatal("a join that did not join has an abandon")
		}
		return joined, err
	}
	if joined, err := join(1); joined || err != nil {
		t.Fatalf("a join without a transaction answered %v %v", joined, err)
	}
	beginLayout(t, window, 1, answers)
	if joined, err := join(2); joined || err != nil {
		t.Fatalf("a join of another ticket answered %v %v", joined, err)
	}
	joined, err := join(1)
	if joined || err == nil || !strings.Contains(err.Error(), "view presentation wait is not implemented on windows") {
		t.Fatalf("a join of the open transaction answered %v %v, want the refusal", joined, err)
	}
}

// contract: platform.windows.layout.observer-sees-each-start-and-end
func TestTheLayoutObserverSeesEachStartAndEnd(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	var started, ended []uintptr
	note := func(into *[]uintptr) func(platform.Window) {
		return func(observed platform.Window) {
			if uintptr(observed) == window {
				*into = append(*into, window)
			}
		}
	}
	if err := (implementation{}).ObserveLayout(note(&started), note(&ended)); err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() {
		if err := (implementation{}).ObserveLayout(nil, nil); err != nil {
			t.Error(err)
		}
	})
	answers := &layoutAnswers{}
	beginLayout(t, window, 1, answers)
	beginLayout(t, window, 2, answers)
	if len(started) != 2 || len(ended) != 0 {
		t.Fatalf("starts %v and ends %v, want two starts", started, ended)
	}
	if !commitLayout(window, 2) {
		t.Fatal("the open preparation did not commit")
	}
	if len(ended) != 1 {
		t.Fatalf("ends %v, want one", ended)
	}
}

// contract: platform.windows.presentation.waits-need-a-main-web-view
func TestThePresentationWaitsNeedAMainWebView(t *testing.T) {
	holdDesktop(t)
	window := topLevelWindow(t)
	if err := (implementation{}).AfterPresentation(window, func() { t.Error("a wait without a main web view ended") }); err == nil {
		t.Fatal("a presentation wait started without a main web view")
	}
	if err := (implementation{}).AfterDrawn(window, 1, func(error) { t.Error("a wait without a main web view ended") }); err == nil {
		t.Fatal("a drawing wait started without a main web view")
	}
	if _, err := (implementation{}).MainPresentation(window); err == nil {
		t.Fatal("a presentation was made without a main web view")
	}
}

// contract: platform.windows.presentation.settled-wait-takes-the-presentation
func TestTheSettledWaitTakesTheMainPresentation(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	_, presented := drawingTestWebview(t, window)
	present, err := (implementation{}).MainPresentation(platform.Window(window))
	if err != nil {
		t.Fatal(err)
	}
	presentations.Lock()
	_, held := presentations.of[present]
	presentations.Unlock()
	if !held {
		t.Fatal("the presentation is not held for its owner")
	}
	settled := waitSettled(t, window, present)
	if !runMessagesUntil(func() bool { return settled.ended }) {
		t.Fatal("the settled wait did not end")
	}
	if settled.err != nil || math.IsNaN(settled.time) || settled.time <= 0 || *presented != 1 {
		t.Fatalf("the settled wait answered %v at %v after %d presentations", settled.err, settled.time, *presented)
	}
	presentations.Lock()
	_, held = presentations.of[present]
	presentations.Unlock()
	if held {
		t.Fatal("the settled wait did not release the presentation")
	}
}

// settledAnswer is the answer of a settled or a refresh wait of a test: whether it ended, with its time and its failure.
type settledAnswer struct {
	ended bool
	time  float64
	err   error
}

// waitSettled starts the settled wait of window with present and returns its answer, which the wait fills when it ends.
func waitSettled(t *testing.T, window uintptr, present unsafe.Pointer) *settledAnswer {
	t.Helper()
	answer := &settledAnswer{}
	if err := (implementation{}).AfterSettled(platform.Window(window), present, func(time float64, err error) {
		answer.ended, answer.time, answer.err = true, time, err
	}); err != nil {
		t.Fatal(err)
	}
	return answer
}

// settleFunction starts the settled wait of window with a presentation of a function that answers failure, and returns whether the
// function ran and the answer of the wait.
func settleFunction(t *testing.T, window uintptr, failure error) (*bool, *settledAnswer) {
	t.Helper()
	called := new(bool)
	present, err := (implementation{}).FunctionPresentation(func(presented func(error)) error {
		if *called {
			t.Error("the presentation ran twice")
		}
		*called = true
		presented(failure)
		return nil
	})
	if err != nil {
		t.Fatal(err)
	}
	return called, waitSettled(t, window, present)
}

// contract: platform.windows.presentation.settled-wait-ends-after-the-composition
func TestTheSettledWaitOfAFunctionEndsAfterTheCompositionThatFollowsItsAnswer(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	before := layoutClock()
	called, settled := settleFunction(t, window, nil)
	if !runMessagesUntil(func() bool { return settled.ended }) || !*called {
		t.Fatalf("the settled wait ended %v, called the presentation %v", settled.ended, *called)
	}
	if settled.err != nil || !(settled.time >= before) {
		t.Fatalf("the settled wait answered %v at %v, before the call at %v", settled.err, settled.time, before)
	}
	_, failed := settleFunction(t, window, errors.New("the frame was not drawn"))
	if !runMessagesUntil(func() bool { return failed.ended }) {
		t.Fatal("the failed settled wait did not end")
	}
	if failed.err == nil || !strings.Contains(failed.err.Error(), "the frame was not drawn") {
		t.Fatalf("the failed settled wait answered %v", failed.err)
	}
}

// waitRefresh starts the refresh wait of window and returns its answer.
func waitRefresh(t *testing.T, window uintptr) *settledAnswer {
	t.Helper()
	answer := &settledAnswer{}
	if err := (implementation{}).AfterRefresh(platform.Window(window), func(time float64, err error) {
		answer.ended, answer.time, answer.err = true, time, err
	}); err != nil {
		t.Fatal(err)
	}
	return answer
}

// contract: platform.windows.presentation.settled-wait-follows-the-open-transaction
func TestASettledWaitWaitsForTheOpenTransactionOfItsWindow(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	answers := &layoutAnswers{}
	beginLayout(t, window, 1, answers)
	called, settled := settleFunction(t, window, nil)
	// Two refreshes after the answer of the presentation: a wait that did not follow the transaction would have ended by then.
	for range 2 {
		refreshed := waitRefresh(t, window)
		if !runMessagesUntil(func() bool { return refreshed.ended }) {
			t.Fatal("the refresh wait did not end")
		}
	}
	if !*called || settled.ended {
		t.Fatalf("called the presentation %v, the settled wait ended %v inside the open transaction", *called, settled.ended)
	}
	if !commitLayout(window, 1) {
		t.Fatal("the transaction was not committed")
	}
	if !runMessagesUntil(func() bool { return settled.ended }) || settled.err != nil {
		t.Fatalf("the settled wait after the commit ended %v with %v", settled.ended, settled.err)
	}
}

// contract: platform.windows.presentation.injected-failure-fails-one-settled-wait
func TestAnInjectedFailureFailsTheNextSettledWaitOnce(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	if err := (implementation{}).InjectSettledFailure(platform.Window(window)); err != nil {
		t.Fatal(err)
	}
	_, failed := settleFunction(t, window, nil)
	if !runMessagesUntil(func() bool { return failed.ended }) || failed.err == nil {
		t.Fatalf("the injected settled wait ended %v with %v", failed.ended, failed.err)
	}
	_, settled := settleFunction(t, window, nil)
	if !runMessagesUntil(func() bool { return settled.ended }) || settled.err != nil {
		t.Fatalf("the next settled wait ended %v with %v", settled.ended, settled.err)
	}
}

// contract: platform.windows.presentation.refresh-wait-ends-at-the-next-composition
func TestTheRefreshWaitEndsOnTheUIThreadAfterTheCall(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	before := layoutClock()
	refreshed := waitRefresh(t, window)
	if !runMessagesUntil(func() bool { return refreshed.ended }) {
		t.Fatal("the refresh wait did not end")
	}
	if refreshed.err != nil || !(refreshed.time >= before) {
		t.Fatalf("the refresh wait answered %v at %v, before the call at %v", refreshed.err, refreshed.time, before)
	}
	destroyed := testWindow(t)
	destroyTestWindow(t, destroyed)
	if err := (implementation{}).AfterRefresh(platform.Window(destroyed), func(float64, error) {}); err == nil {
		t.Fatal("a destroyed window took a refresh wait")
	}
}

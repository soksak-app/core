//go:build windows

package windows

import (
	"errors"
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

// settledAnswer is the answer of a settled wait of a test.
type settledAnswer struct {
	answered  bool
	displayed float64
	err       error
}

// afterSettled starts a settled wait of window with a function presentation that counts its calls and answers with the failure of
// presented.
func afterSettled(t *testing.T, window uintptr, presented error) (*settledAnswer, *int) {
	t.Helper()
	calls := 0
	present, err := (implementation{}).FunctionPresentation(func(done func(error)) error {
		calls++
		done(presented)
		return nil
	})
	if err != nil {
		t.Fatal(err)
	}
	answer := &settledAnswer{}
	if err := (implementation{}).AfterSettled(platform.Window(window), present, func(displayed float64, err error) {
		*answer = settledAnswer{true, displayed, err}
	}); err != nil {
		t.Fatal(err)
	}
	presentations.Lock()
	_, held := presentations.of[present]
	presentations.Unlock()
	if held {
		t.Fatal("the settled wait did not take the presentation")
	}
	return answer, &calls
}

// contract: platform.windows.presentation.settled-wait-takes-the-presentation
func TestTheSettledWaitOfAWindowWithoutATransactionAnswersAfterThePresentation(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	before := layoutClock()
	answer, calls := afterSettled(t, window, nil)
	if !answer.answered || answer.err != nil || *calls != 1 {
		t.Fatalf("the settled wait answered %+v after %d presentations, want one presentation and its answer", *answer, *calls)
	}
	if answer.displayed < before || answer.displayed > layoutClock() {
		t.Fatalf("the settled wait answered the time %v, want the time of the end of the presentation", answer.displayed)
	}
}

// contract: platform.windows.presentation.settled-wait-waits-for-the-transactions
func TestTheSettledWaitWaitsForTheTransactionsOfItsWindow(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	answers := &layoutAnswers{}
	beginLayout(t, window, 1, answers)
	layoutDrawnNoticed(window, 1)
	beginLayout(t, window, 2, answers)
	answer, calls := afterSettled(t, window, nil)
	if answer.answered || *calls != 0 {
		t.Fatalf("the settled wait answered %+v after %d presentations while the window had a transaction", *answer, *calls)
	}
	if len(settling.waits) != 1 || settling.waits[0].stage != settleTransaction {
		t.Fatalf("the settled waits %+v, want one at the stage of the transaction", settling.waits)
	}
	if !commitLayout(window, 1) {
		t.Fatal("the open preparation did not commit")
	}
	// The waiting preparation starts in the next turn, so the window still has a transaction.
	if answer.answered || *calls != 0 {
		t.Fatalf("the settled wait answered %+v while a preparation waited for the next turn", *answer)
	}
	if !runMessagesUntil(func() bool { return len(answers.got) == 2 }) {
		t.Fatalf("answers %v, want the waiting preparation started", answers.got)
	}
	if answer.answered {
		t.Fatal("the settled wait answered while the started preparation was open")
	}
	if !commitLayout(window, 2) {
		t.Fatal("the started preparation did not commit")
	}
	if !answer.answered || answer.err != nil || *calls != 1 || len(settling.waits) != 0 {
		t.Fatalf("the settled wait answered %+v after %d presentations with the waits %v, want its answer once the window settled",
			*answer, *calls, settling.waits)
	}
}

// contract: platform.windows.presentation.settled-wait-ends-with-its-failure
func TestTheSettledWaitEndsWithTheFailureOfItsPresentationOrOfTheInjection(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	failure := errors.New("the content did not present")
	answer, _ := afterSettled(t, window, failure)
	if !answer.answered || answer.err != failure {
		t.Fatalf("the settled wait answered %+v, want the failure of the presentation", *answer)
	}
	if err := (implementation{}).InjectSettledFailure(platform.Window(window)); err != nil {
		t.Fatal(err)
	}
	answer, calls := afterSettled(t, window, nil)
	if !answer.answered || answer.err == nil || answer.err.Error() != "injected native presentation failure" || *calls != 0 {
		t.Fatalf("the settled wait after the injection answered %+v after %d presentations, want the injected failure", *answer, *calls)
	}
	if answer, _ := afterSettled(t, window, nil); !answer.answered || answer.err != nil {
		t.Fatalf("the settled wait after the injected one answered %+v, want its answer", *answer)
	}
	var refused error
	if err := (implementation{}).AfterSettled(platform.Window(window), unsafe.Pointer(&refused), func(_ float64, err error) {
		refused = err
	}); err != nil {
		t.Fatal(err)
	}
	if refused == nil || refused.Error() != "the settled wait has no presentation" {
		t.Fatalf("the settled wait of no presentation answered %v", refused)
	}
}

// refreshAnswer is the answer of a refresh wait of a test: the target time, the time of the clock of the capture at the answer, the
// failure, and whether the answer ran on the UI thread.
type refreshAnswer struct {
	target, answered float64
	err              error
	onUI             bool
}

// afterRefresh starts the refresh wait of window on the UI thread of the test and returns the channel of its answer.
func afterRefresh(t *testing.T, window uintptr) <-chan refreshAnswer {
	t.Helper()
	answers := make(chan refreshAnswer, 1)
	onUI(t, func() {
		if err := (implementation{}).AfterRefresh(platform.Window(window), func(target float64, err error) {
			answers <- refreshAnswer{target: target, answered: clockNow(t), err: err, onUI: onUIThread()}
		}); err != nil {
			t.Errorf("the refresh wait was refused: %v", err)
		}
	})
	return answers
}

// contract: platform.windows.presentation.refresh-wait-answers-the-next-refresh
func TestTheRefreshWaitAnswersAtTheNextRefreshOfTheDisplayOfTheWindow(t *testing.T) {
	holdDesktop(t)
	if err := startTestUIThread(); err != nil {
		t.Fatal(err)
	}
	window := transparentShownWindow(t)
	rate, err := (implementation{}).WindowRefreshRate(platform.Window(window))
	if err != nil || rate == nil {
		t.Fatalf("the window has the refresh rate %v (%v), want one", rate, err)
	}
	called := clockNow(t)
	answer := <-afterRefresh(t, window)
	if answer.err != nil {
		t.Fatal(answer.err)
	}
	if !answer.onUI {
		t.Fatal("the refresh wait answered outside the UI thread")
	}
	period := 1000 / float64(*rate)
	if answer.target <= called || answer.target > answer.answered+period {
		t.Fatalf("the target time %v, want later than the call at %v and at most the period %v ms later than the answer at %v",
			answer.target, called, period, answer.answered)
	}
}

// contract: platform.windows.presentation.refresh-wait-answers-the-next-refresh
func TestTheRefreshWaitOfAWindowOnNoScreenAnswersItsError(t *testing.T) {
	holdDesktop(t)
	if err := startTestUIThread(); err != nil {
		t.Fatal(err)
	}
	window := testWindow(t)
	for _, state := range []string{"hidden", "destroyed"} {
		if state == "destroyed" {
			destroyTestWindow(t, window)
		}
		answer := <-afterRefresh(t, window)
		if answer.err == nil || answer.err.Error() != "the window is on no screen" || !answer.onUI {
			t.Fatalf("the refresh wait of a %s window answered %+v, want that it is on no screen on the UI thread", state, answer)
		}
	}
}

// clockNow is the time (ms) of the clock of the capture, the clock of MonotonicNanos.
func clockNow(t *testing.T) float64 {
	nanos, err := (implementation{}).MonotonicNanos()
	if err != nil {
		t.Error(err)
	}
	return float64(nanos) / 1e6
}

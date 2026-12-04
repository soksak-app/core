//go:build windows

package windows

import (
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
	window := uintptr(0x7005)
	var controller byte
	registerTestWebview(t, window, unsafe.Pointer(&controller))
	if err := (implementation{}).SetMainWebview(platform.Window(window)); err != nil {
		t.Fatal(err)
	}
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
	if err := (implementation{}).AfterSettled(platform.Window(window), present, func(float64, error) {}); err == nil {
		t.Fatal("the settled wait ran on Windows")
	}
	presentations.Lock()
	_, held = presentations.of[present]
	presentations.Unlock()
	if held {
		t.Fatal("the settled wait did not release the presentation")
	}
}

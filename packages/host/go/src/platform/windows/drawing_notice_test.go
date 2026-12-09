//go:build windows

package windows

import (
	"errors"
	"slices"
	"testing"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// contract: platform.windows.presentation.drawing-wait-follows-the-notice
func TestTheDrawingNoticeIsTheWebMessageOfItsTicket(t *testing.T) {
	holdDesktop(t)
	for message, want := range map[string]struct {
		ticket uint64
		ok     bool
	}{
		`{"surfaceDrawn":7}`:   {7, true},
		`{"surfaceDrawn":0}`:   {0, true},
		`"surfaceDrawn"`:       {},
		`{"call":"Workspace"}`: {},
		`no JSON`:              {},
	} {
		if ticket, ok, err := drawnTicket(message); ticket != want.ticket || ok != want.ok || err != nil {
			t.Errorf("%s: %d, %v, %v, want %d, %v", message, ticket, ok, err, want.ticket, want.ok)
		}
	}
}

// A notice whose ticket JSON cannot carry arrives with null, since the page wrote NaN or Infinity as null; it and any other value
// that is no ticket are refused with the message, never taken for a message of the framework (docs/spec/hosts.md#rules).
func TestADrawingNoticeThatNamesNoTicketIsRefusedWithItsMessage(t *testing.T) {
	for _, message := range []string{
		`{"surfaceDrawn":null}`,
		`{"surfaceDrawn":"seven"}`,
		`{"surfaceDrawn":-1}`,
		`{"surfaceDrawn":1.5}`,
	} {
		want := "the drawing notice " + message + " names no whole number from 0 as its ticket"
		if _, ok, err := drawnTicket(message); !ok || err == nil || err.Error() != want {
			t.Errorf("%s: %v, %v, want true, %s", message, ok, err, want)
		}
	}
}

// drawingTestWebview registers a main web view of window whose presentation wait answers at once and records each wait.
func drawingTestWebview(t *testing.T, window uintptr) (*nativeWebview, *int) {
	t.Helper()
	view := mainTestWebview(t, window)
	presented := new(int)
	view.present = func(done func(error)) error {
		*presented++
		done(nil)
		return nil
	}
	return view, presented
}

// contract: platform.windows.presentation.drawing-wait-follows-the-notice
func TestTheDrawingWaitEndsAtThePresentationAfterTheNotice(t *testing.T) {
	holdDesktop(t)
	window := uintptr(0x7006)
	view, presented := drawingTestWebview(t, window)
	var answers []error
	if err := (implementation{}).AfterDrawn(platform.Window(window), 3, func(err error) { answers = append(answers, err) }); err != nil {
		t.Fatal(err)
	}
	if *presented != 0 || len(answers) != 0 {
		t.Fatal("the wait presented before the notice of its ticket")
	}
	view.noticeDrawn(2)
	if *presented != 0 {
		t.Fatal("the notice of another ticket ended the wait")
	}
	view.noticeDrawn(3)
	if *presented != 1 || !slices.Equal(answers, []error{nil}) {
		t.Fatalf("presented %d, answers %v after the notice", *presented, answers)
	}
	// A notice that arrives before its wait ends the wait at the next presentation.
	view.noticeDrawn(4)
	if err := (implementation{}).AfterDrawn(platform.Window(window), 4, func(err error) { answers = append(answers, err) }); err != nil {
		t.Fatal(err)
	}
	if *presented != 2 || len(answers) != 2 {
		t.Fatalf("presented %d, answers %v for a notice before its wait", *presented, answers)
	}
}

// contract: platform.windows.presentation.drawing-wait-follows-the-notice
func TestTheCloseOfTheWindowEndsTheDrawingWait(t *testing.T) {
	holdDesktop(t)
	window := uintptr(0x7007)
	view, _ := drawingTestWebview(t, window)
	var answer error
	if err := (implementation{}).AfterDrawn(platform.Window(window), 5, func(err error) { answer = err }); err != nil {
		t.Fatal(err)
	}
	view.endDrawnWaits()
	if answer == nil || answer.Error() != "the window closed before the drawing presented" {
		t.Fatalf("answer %v, want the close of the window", answer)
	}
	if err := (implementation{}).AfterDrawn(platform.Window(0x7008), 1, func(error) {}); err == nil || !errors.Is(err, errNoMainWebview) {
		t.Fatalf("error %v, want the missing main web view", err)
	}
}

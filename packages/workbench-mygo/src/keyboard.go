package workbench

import (
	"fmt"
	"math"
	"slices"

	sok "github.com/soksak-app/core/packages/sok/go/src"
)

// The keyboard of the window follows the focus ring (docs/spec/exposure.md#keyboard-focus): while no modal is open, the active
// surface of the card with the ring holds the keyboard. Every move of the ring goes through focusCard, and the frame that shows
// the move sends the one host call surfaceFocus. A surface that an earlier placement gave the host receives the call ahead of the
// placement of the frame, so the host gives it the keyboard at the release of the press that moved the ring, before a key that
// follows the release; a surface that the host does not hold yet receives the call after the placement that holds it, when it
// stands. A command that moved the ring answers after the host answered the keyboard call that the move owes, so a key that the
// caller sends after the answer reaches the surface (docs/spec/exposure.md#the-keyboard-follows-the-focus-ring).
// The keys of the window wait from the release of a press on the workbench for a call that carries decided. The framework runs
// the click of a press in the pass that the release asks for, so that pass answers the release once its handlers ran, with one
// decided call for the releases that it answers, also for the same target or for the workbench
// (docs/spec/native-surfaces.md#keyboard-of-a-surface).

// keyboardOrder is the order of the keyboard calls: each follows the previous one, and none waits for a placement.
const keyboardOrder = "keyboard"

// keyboardState is what the workbench last asked of the host about the keyboard.
type keyboardState struct {
	// owed tells that the keyboard has to move even when the target is the same: a path moved the ring, or the first responder
	// left the target.
	owed bool
	// due tells that a release on the workbench waits for the pass that answers it with the decided call.
	due bool
	// target is the surface of the last call. It starts nil, because a window starts with the keyboard in its workbench.
	target *string
	// decided holds the answers that wait for the keyboard decision that follows their placement, and answered those that
	// wait for the keyboard calls that run. sending counts those calls.
	decided, answered []func(err error)
	sending           int
	// sent counts the keyboard calls to each surface that the host has not answered. A placement that leaves such a surface out
	// waits for them (placeSurfaces).
	sent map[string]int
}

// keyboardPressed follows the release of a left press on the workbench: the pass that it asks for runs the click of the press
// and answers the release (keyboardDecide).
func (s *Shell) keyboardPressed() {
	s.keyboard.due = true
	s.options.Invalidate()
}

// keyboardDue starts the decision of the releases that the pass being drawn answers: it runs as the step after the frame, once
// the actions of the pass ran the click of the press.
func (s *Shell) keyboardDue() {
	if !s.keyboard.due {
		return
	}
	s.keyboard.due = false
	s.options.Post(s.keyboardDecide)
}

// keyboardDecide sends the decided call at once, from the state that the handlers of the press left: to the surface of the ring
// when the host holds it, and to the workbench otherwise. A placement that later gives the host the surface moves the keyboard with
// a call without decided.
func (s *Shell) keyboardDecide() {
	target := s.keyboardTarget()
	if target != nil && (s.surfaces.held[*target] == nil || !s.surfaces.held[*target].hosted) {
		target = nil
	}
	s.recordKeyboard("press", target, "send", true)
	s.sendKeyboard(target, true)
}

// recordKeyboard writes one decision of the keyboard as workbench.keyboard.follow, with the state before it, so a ring that the
// keyboard does not follow is found in the event log (docs/spec/exposure.md#the-keyboard-follows-the-focus-ring).
func (s *Shell) recordKeyboard(cause string, target *string, decision string, decided bool) {
	sent, owed := s.keyboard.target, s.keyboard.owed
	s.events.Emit(sok.LevelDebug, "workbench.keyboard.follow", func() map[string]any {
		// A nil surface is written as null, the workbench.
		return map[string]any{"cause": cause, "target": target, "sent": sent, "owed": owed, "decided": decided, "decision": decision}
	}, nil)
}

// sendKeyboard sends the host call surfaceFocus to target in the order of the keyboard calls.
func (s *Shell) sendKeyboard(target *string, decided bool) {
	request := map[string]any{"surface": target}
	if decided {
		request["decided"] = true
	}
	s.keyboard.owed, s.keyboard.target = false, target
	s.keyboard.sending++
	if target != nil {
		if s.keyboard.sent == nil {
			s.keyboard.sent = map[string]int{}
		}
		s.keyboard.sent[*target]++
	}
	s.calls.CallInOrder(keyboardOrder, "surfaceFocus", request, func(_ any, err error) {
		s.keyboard.sending--
		if target != nil {
			if s.keyboard.sent[*target]--; s.keyboard.sent[*target] == 0 {
				delete(s.keyboard.sent, *target)
			}
		}
		if err != nil {
			err = fmt.Errorf("surface focus: %w", err)
			s.fail(err)
		}
		s.answerKeyboard(err)
	})
}

// focusCard moves the focus ring to card and owes the keyboard to its active surface. The frame that it asks for shows the move.
func (s *Shell) focusCard(card string) {
	s.focused = card
	// Focusing a card marks its notices read (docs/spec/notifications.md#places).
	if card != "" {
		s.errors.CardFocused(card)
	}
	s.keyboard.owed = true
	// The window sidebars of the sides follow the set that the focused card gives them, so the next frame arranges them again
	// (docs/spec/external-sidebars.md#fixed-placement-and-persistence).
	s.columnsChanged = true
	s.options.Invalidate()
}

// followCommand holds the answer of a command whose run asked for a frame until the placement of that frame ran and the host
// answered the keyboard call that follows it, so a request after the answer finds what the frame shows; a move of the ring is
// one such change. A run that asked for no frame, or that failed, answers at once. A placement or a keyboard call that fails has
// shown its failure in its own line, and the command answers with the result of its run (docs/spec/exposure.md#registration). A run
// that wrote settings first waits until the host wrote them (afterSettingsWrites).
// Each command answers once: a second answer of the same run is a defect of the command, which the workbench shows and does not pass
// on (docs/spec/exposure.md#registration).
func (s *Shell) followCommand(name string, answer func(value any, err error)) func(value any, err error) {
	requests, writes := s.frameRequests.Load(), s.settingsIssued
	s.commands++
	number := s.commands
	// A command that a surface serves is no answer that the window owes: the close of the window ends its surface, which ends the
	// command with surface-closed, so a close waits for none of them, and a command of a plugin that waits for hours holds no close
	// and no quit (afterCommands, docs/spec/exposure.md#registration).
	owed := !registeredBySurface("command", name)
	if owed {
		if s.answering == nil {
			s.answering = map[int]string{}
		}
		s.answering[number] = name
	}
	answered := func(value any, err error) {
		answer(value, err)
		if owed {
			delete(s.answering, number)
			s.endAnswerWaits()
		}
	}
	once := false
	return func(value any, err error) {
		if once {
			s.fail(fmt.Errorf("command %s answered a second time", name))
			return
		}
		once = true
		s.afterSettingsWrites(writes, func(failure error) {
			if err == nil && failure != nil {
				value, err = nil, failure
			}
			if err != nil || s.frameRequests.Load() == requests {
				answered(value, err)
				return
			}
			// The answer follows the statuses of that frame, so a request after it reads what the frame showed, and the retains
			// that its placement sent, so a request after it finds the sessions that the placement left ended (afterRetains).
			s.afterPlacement(func(error) { s.afterRetains(func() { s.afterStatuses(func() { answered(value, nil) }) }) })
		})
	}
}

// answerWait is a step that waits for the answers of the commands up to the number until.
type answerWait struct {
	until int
	run   func()
}

// commandMark is the number of the last command that started: a step decided now waits for the commands up to it (afterCommands).
func (s *Shell) commandMark() int { return s.commands }

// afterCommands runs run once every command up to the number mark has answered, at once when none of them runs: a step that ends the
// document of the window, as its close, comes after the answers that the document owed when the step was decided, and a command
// that starts later does not delay it, because the end of the workbench ends that command (followCommand,
// docs/spec/exposure.md#registration).
func (s *Shell) afterCommands(mark int, run func()) {
	s.answerWaits = append(s.answerWaits, answerWait{until: mark, run: run})
	s.endAnswerWaits()
}

// endAnswerWaits runs each wait whose commands have answered, in the order of the waits.
func (s *Shell) endAnswerWaits() {
	oldest := math.MaxInt
	for number := range s.answering {
		oldest = min(oldest, number)
	}
	ended := 0
	for ended < len(s.answerWaits) && s.answerWaits[ended].until < oldest {
		ended++
	}
	runs := slices.Clone(s.answerWaits[:ended])
	s.answerWaits = s.answerWaits[ended:]
	for _, wait := range runs {
		wait.run()
	}
}

// keyboardSentToAnyBut tells whether a keyboard call that the host has not answered goes to a surface that is not in kept.
func (s *Shell) keyboardSentToAnyBut(kept []string) bool {
	for surface := range s.keyboard.sent {
		if !slices.Contains(kept, surface) {
			return true
		}
	}
	return false
}

// afterKeyboard gives answers of a placement that ended to the keyboard decision that follows it.
func (s *Shell) afterKeyboard(answers []func(err error)) {
	s.keyboard.decided = append(s.keyboard.decided, answers...)
}

// answerKeyboard answers what waits for the keyboard calls once none runs.
func (s *Shell) answerKeyboard(err error) {
	if s.keyboard.sending > 0 {
		return
	}
	answered := s.keyboard.answered
	s.keyboard.answered = nil
	s.answerCommits(answered, err)
}

// keyboardTarget is the surface that holds the keyboard, and nil when the workbench holds it: while a modal is open, while the
// window shows the project home, while a rename field is open, and for a card without a surface. It reads the seats of the frame that
// was drawn.
func (s *Shell) keyboardTarget() *string {
	// An open dialog surface holds the keyboard as a modal of the kind dialog, from the placement that holds it
	// (docs/spec/plugins.md#dialogs).
	if s.dialog != nil {
		id := s.dialog.id()
		if _, seated := s.surfaces.drawn[id]; !seated {
			return nil
		}
		return &id
	}
	if s.modalName() != nil || s.browsing || s.renaming != nil || s.plane == nil || s.opened() == nil {
		return nil
	}
	data, err := s.cardData(s.focused)
	if err != nil || data == nil || data.ActiveTab() == nil {
		return nil
	}
	// The shown overlay of the active tab holds the keyboard of its card (docs/spec/plugins.md#tab-overlays).
	id := s.seatedID(*data.ActiveTab())
	if _, seated := s.surfaces.drawn[id]; !seated {
		return nil
	}
	// A spec surface has no view, so the window draws its tree and the workbench keeps the keyboard (docs/spec/spec-renderer.md#seats-without-a-view).
	if s.specMountedSurface(id) {
		return nil
	}
	return &id
}

// followKeyboard ends a frame: it sends the host call when the target changed or a path owes the keyboard. Ahead of the placement
// of the frame it sends only a call for a surface that a finished placement held, whose view the host already holds.
// After the placement a placement that runs holds the call, because its end draws a frame.
func (s *Shell) followKeyboard(ahead bool) {
	target := s.keyboardTarget()
	hosted := target != nil && s.surfaces.held[*target] != nil && s.surfaces.held[*target].hosted
	cause := "placed"
	if ahead {
		cause = "ring"
	}
	if ahead {
		if !hosted {
			if target != nil && (s.keyboard.owed || !sameSurface(target, s.keyboard.target)) {
				s.recordKeyboard(cause, target, "wait", false)
			}
			return
		}
	} else if s.surfaces.running {
		if s.keyboard.owed || !sameSurface(target, s.keyboard.target) {
			s.recordKeyboard(cause, target, "wait", false)
		}
		return
	} else if !hosted {
		// A surface that a frame drew after the last placement started is not held by the host yet: the workbench holds the
		// keyboard until the placement that holds the surface ends and calls again.
		target = nil
	}
	if !ahead {
		s.keyboard.answered = append(s.keyboard.answered, s.keyboard.decided...)
		s.keyboard.decided = nil
	}
	same := sameSurface(target, s.keyboard.target)
	if same && !s.keyboard.owed {
		s.answerKeyboard(nil)
		return
	}
	decision := "send"
	if same {
		decision = "same"
	}
	s.recordKeyboard(cause, target, decision, false)
	s.sendKeyboard(target, false)
}

// sameSurface tells whether two keyboard targets name the same surface, or both the workbench.
func sameSurface(a, b *string) bool {
	return (a == nil) == (b == nil) && (a == nil || *a == *b)
}

// keyboardLeft follows a first responder that reached the workbench while a surface should hold the keyboard: a press on the
// workbench, or AppKit moving it from a view that it hides or closes.
func (s *Shell) keyboardLeft(responder Responder) {
	if target := s.keyboardTarget(); responder.Owner == "workbench" && target != nil {
		s.recordKeyboard("responder", target, "wait", false)
		s.keyboard.owed = true
		s.options.Invalidate()
	}
}

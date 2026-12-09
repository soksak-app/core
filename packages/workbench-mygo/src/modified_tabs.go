package workbench

import (
	"encoding/json"
	"fmt"
	"slices"
	"strings"
	"unicode"

	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// The question about a modified tab (docs/spec/plugins.md#tab-reports): core.tab.close, core.card.close and core.space.close do not
// close a modified tab, the selection layer asks whether to save, discard or keep it, and the command answers closed false.

// closed is the answer of a close command.
func closed(done bool) map[string]bool { return map[string]bool{"closed": done} }

// tabModified tells whether the surface of tab holds changes that are not saved.
func (s *Shell) tabModified(tab string) bool {
	report := s.surfaces.reports[tab]
	return report != nil && report.Modified
}

// modifiedAnswers are the names of the answers of the question about a modified tab.
type modifiedAnswers struct{ save, discard, keep string }

// The answers when a tab, a card, a space or the window closes, and when a plugin change applies
// (docs/spec/installation.md#applying-a-change).
var (
	closeAnswers = modifiedAnswers{save: "저장하고 닫기", discard: "저장하지 않고 닫기", keep: "닫지 않기"}
	applyAnswers = modifiedAnswers{save: "저장하고 적용", discard: "저장하지 않고 적용", keep: "적용하지 않기"}
)

// askModified asks about the modified tab of card with the answers words and gives answered true when its changes were saved or
// discarded. The layer stands at the button of the tab, and at the card when its head shows no such button.
func (s *Shell) askModified(card string, tab layout.Tab, words modifiedAnswers, answered func(settled bool)) {
	save := ""
	if owner := s.loadedPlugin(tab.Plugin); owner != nil {
		save = owner.Save
	}
	items := []pickerItem{{Key: "discard", Name: words.discard}, {Key: "keep", Name: words.keep}}
	if save != "" {
		items = slices.Insert(items, 0, pickerItem{Key: "save", Name: words.save})
	}
	layer, err := s.openPicker(s.tabName(tab)+" 탭에 저장하지 않은 변경이 있습니다", items, func(key string) error {
		switch key {
		case "keep":
			answered(false)
		case "discard":
			answered(true)
		default:
			s.saveTab(tab.ID, save, answered)
		}
		return nil
	})
	if err != nil {
		// A refused question keeps the tab, as the keep answer does.
		s.fail(err)
		answered(false)
		return
	}
	layer.anchor = "core.card.tab/" + tab.ID
	if _, drawn := layer.drawn[layer.anchor]; !drawn {
		layer.anchor = "core.card/" + card
	}
	// Closing the layer keeps the tab, as the keep answer does.
	layer.dismiss = func() { answered(false) }
}

// tabErrorLimit is the longest text of a tab error in UTF-16 code units, which the page counts (docs/spec/plugins.md#tab-reports).
const tabErrorLimit = 1024

// saveRefusal is the shown text of a save that the surface refused and the detail that the log adds to it. The shown text names the
// operation and keeps the cause within tabErrorLimit, cut by characters with an ellipsis; a cut cause is written in full as the detail.
// Each control character of the cause is written as a space, as reportSaveError of packages/workbench/plane.js does.
func saveRefusal(save, cause string) (string, string) {
	return tabRefusal("저장하지 못했습니다 · "+save+": ", cause)
}

// tabRefusal is the shown text of a failed operation of a tab, prefix and its cause, and the detail that the log adds to it, with the
// cut and the control characters of saveRefusal.
func tabRefusal(prefix, cause string) (string, string) {
	cause = strings.Map(func(r rune) rune {
		if unicode.IsControl(r) {
			return ' '
		}
		return r
	}, cause)
	if shown := prefix + cause; utf16Length(shown) <= tabErrorLimit {
		return shown, ""
	}
	const ellipsis = "…"
	kept := ""
	for _, r := range cause {
		if utf16Length(prefix+kept+string(r)+ellipsis) > tabErrorLimit {
			break
		}
		kept += string(r)
	}
	return prefix + kept + ellipsis, "; full cause: " + cause
}

// saveTab runs the save command of a surface. The answer is true when the command succeeds and the tab is no longer modified.
func (s *Shell) saveTab(tab, save string, answered func(settled bool)) {
	s.registry.RunOn(save, json.RawMessage(`{}`), tab, func(_ any, err error) {
		present := s.cardOfTab(tab) != "" // The tab leaves with its plane while the view saves, and then nothing is left to close.
		failure, detail := "", ""
		switch {
		case err != nil:
			failure, detail = saveRefusal(save, err.Error())
		case present && s.tabModified(tab):
			failure = UnsavedText(save, "tab")
		}
		switch {
		case failure == "":
		case present:
			// The failure is the error of the tab, which core.grid reports and its card shows and records, as reportError of
			// packages/workbench/plane.js reports it (docs/spec/plugins.md#tab-reports).
			s.report(tab).Error = failure
			s.report(tab).errorDetail = detail
			s.options.Invalidate()
			s.settle()
		default:
			// The tab left with its plane, so no card shows the failure, which lost the work of the person.
			s.errors.Show(tab, failure, detail)
			s.settle()
		}
		answered(failure == "" && present)
	})
}

// askedCloseTab closes the tab id when it is not modified and asks about it otherwise. It tells whether the tab closed. While the
// question about the tab is open, a close opens no other question.
func (s *Shell) askedCloseTab(id string) (bool, error) {
	tab, err := s.tabOf(id)
	if err != nil {
		return false, err
	}
	if !s.tabModified(id) {
		return true, s.closeRestored(id)
	}
	if s.asked[id] {
		return false, nil
	}
	s.asked[id] = true
	s.askModified(s.cardOfTab(id), tab, closeAnswers, func(settled bool) {
		delete(s.asked, id)
		if settled {
			s.showFailure(s.closeRestored(id))
		}
	})
	return false, nil
}

// closeRestored restores the arrangement of a fullscreen card and closes the tab id, as closeTabById and closeInLayout of
// packages/workbench/plane.js do: the layout does not change while a card is fullscreen, and the close of the last tab of a card
// closes the card.
func (s *Shell) closeRestored(id string) error {
	if s.fullscreen != "" {
		s.fullscreen = ""
		s.options.Invalidate()
	}
	return s.closeTab(id)
}

// showFailure shows err when there is one.
func (s *Shell) showFailure(err error) {
	if err != nil {
		s.fail(err)
	}
}

// askedCloseCard closes the card id when no tab of it is modified. Otherwise it asks about the first modified tab; once that tab is
// closed, closing the card asks about the next one or closes the card. It tells whether the card closed.
func (s *Shell) askedCloseCard(id string) (bool, error) {
	if err := s.paneCard(id); err != nil {
		return false, err
	}
	// A fullscreen arrangement refuses the close before the layout is asked, as closeCard of packages/workbench/plane.js does.
	if err := s.layoutChangeable(id); err != nil {
		return false, err
	}
	if !s.planes.CanClose(id) {
		return false, fmt.Errorf("card %s cannot close", id)
	}
	if s.isGroup(id) {
		return s.closeGroupAsked(id)
	}
	data, err := s.cardData(id)
	if err != nil {
		return false, err
	}
	if data != nil {
		for _, tab := range data.TabList() {
			if s.tabModified(tab.ID) {
				s.askModified(id, tab, closeAnswers, func(settled bool) {
					if !settled {
						return
					}
					if err := s.closeTab(tab.ID); err != nil {
						s.fail(err)
						return
					}
					if _, still := s.findCard(id); still {
						_, err := s.askedCloseCard(id)
						s.showFailure(err)
					}
				})
				return false, nil
			}
		}
	}
	return true, s.closeCard(id)
}

// settleModified asks about each modified tab of the plane in turn with the answers words, and gives done false when a tab is kept. The
// project home shows no space, so the window has no tab to ask about.
func (s *Shell) settleModified(words modifiedAnswers, done func(settled bool)) {
	type asked struct {
		card string
		tab  layout.Tab
	}
	var modified []asked
	if s.plane != nil && !s.browsing {
		for _, card := range s.contentCards() {
			data, err := s.cardData(card.ID)
			if err != nil || data == nil {
				continue // A card without tabs has nothing to ask, and the plane shows the error of a card that does not read.
			}
			for _, tab := range data.TabList() {
				if s.tabModified(tab.ID) {
					modified = append(modified, asked{card.ID, tab})
				}
			}
		}
	}
	var next func(index int)
	next = func(index int) {
		if index == len(modified) {
			done(true)
			return
		}
		s.askModified(modified[index].card, modified[index].tab, words, func(settled bool) {
			if !settled {
				done(false)
				return
			}
			next(index + 1)
		})
	}
	next(0)
}

// closeWindowAsked answers a close request of the window: a modified tab that the person keeps keeps the window open, and the host hears
// of it, because the request may belong to a quit.
func (s *Shell) closeWindowAsked() {
	s.closeStep = "tabs"
	s.settleModified(closeAnswers, func(settled bool) {
		// The close is decided here, so it waits for the commands that run now and for none that starts later (afterCommands).
		mark := s.commandMark()
		if !settled {
			s.closeStep = "close"
			cids := s.events.BeginOperation("workbench.window.operation", map[string]any{"action": "close_kept"})
			s.calls.Caused(cids).CallInOrder("workspace", "windowCloseKept", nil, func(_ any, err error) {
				s.closeStep = ""
				if err != nil {
					s.fail(err)
				}
			})
			return
		}
		s.keep()
		s.closeStep = "save"
		s.saveGeometry(func(err error) {
			if err != nil {
				s.fail(err)
			}
			s.flushTabs(func() {
				// The call ends the workbench of the window, so its first event leaves before the call, and it waits for the answers
				// that the window owed when the close was decided, as the answer of the pick that closes it (afterCommands).
				s.closeStep, s.closeMark = "commands", mark
				s.afterCommands(mark, func() {
					s.closeStep = "close"
					cids := s.events.BeginOperation("workbench.window.operation", map[string]any{"action": "close"})
					s.events.Flush(func() {
						s.calls.Caused(cids).CallInOrder("workspace", "windowClose", nil, func(_ any, err error) {
							s.closeStep = ""
							if err != nil {
								s.fail(err)
							}
						})
					})
				})
			})
		})
	})
}

// settleSpace returns the shown space of the window for the questions (ModifiedQuestions): its content cards with their tabs, and the
// sidebars that hold section surfaces, each with the section surfaces of its set in the order of the set. The project home shows no space.
func (s *Shell) settleSpace() (SettleSpace, map[string]layout.Tab, error) {
	return SettleSpace{}, nil, nil
}

// showSection shows the sidebar that holds the section surface surface of the section section and gives shown nil after the first frame
// that draws its body: a fullscreen card that hides the sidebar restores the arrangement, a hidden window sidebar shows by
// core.sidebar.toggle, a folded card sidebar by core.card.sidebar.toggle, and a tabs set selects the section.
func (s *Shell) showSection(sidebar, section, surface string, shown func(err error)) {}

// askSection asks about the modified section surface surface of the sidebar sidebar with the answers words at its section, which
// showSection shows first, and gives answered true when its changes were saved or discarded. The sidebar stays shown after the answer.
func (s *Shell) askSection(sidebar, surface string, words modifiedAnswers, answered func(settled bool)) {
}

package workbench

import (
	"cmp"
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
	anchor := "core.card.tab/" + tab.ID
	if _, drawn := s.picker.drawn[anchor]; !drawn {
		anchor = "core.card/" + card
	}
	s.askSurface(s.tabName(tab)+" 탭에 저장하지 않은 변경이 있습니다", anchor, tab.ID, s.saveOf(tab.Plugin), "tab", words, answered)
}

// saveOf is the save command that the plugin declares in surface.save, and "" for a plugin that declares none or is not loaded.
func (s *Shell) saveOf(plugin string) string {
	if owner := s.loadedPlugin(plugin); owner != nil {
		return owner.Save
	}
	return ""
}

// askSurface opens the question ask at anchor about the modified surface of kind tab or section, whose plugin saves with the command
// save or has none (""), and gives answered true when its changes were saved or discarded.
func (s *Shell) askSurface(ask, anchor, surface, save, kind string, words modifiedAnswers, answered func(settled bool)) {
	items := []pickerItem{{Key: "discard", Name: words.discard}, {Key: "keep", Name: words.keep}}
	if save != "" {
		items = slices.Insert(items, 0, pickerItem{Key: "save", Name: words.save})
	}
	layer, err := s.openPicker(ask, items, func(key string) error {
		switch key {
		case "keep":
			answered(false)
		case "discard":
			answered(true)
		default:
			s.saveSurface(surface, save, kind, answered)
		}
		return nil
	})
	if err != nil {
		// A refused question keeps the surface, as the keep answer does.
		s.fail(err)
		answered(false)
		return
	}
	layer.anchor = anchor
	// Closing the layer keeps the surface, as the keep answer does.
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

// saveSurface runs the save command save of the surface of kind tab or section. The answer is true when the command succeeds and the
// surface is no longer modified.
func (s *Shell) saveSurface(surface, save, kind string, answered func(settled bool)) {
	s.registry.RunOn(save, json.RawMessage(`{}`), surface, func(_ any, err error) {
		// The surface leaves with its plane or its sidebar while the view saves, and then nothing is left to close.
		present := s.cardOfTab(surface) != ""
		if kind == "section" {
			_, present = s.surfaces.seated[surface]
		}
		failure, detail := "", ""
		switch {
		case err != nil:
			failure, detail = saveRefusal(save, err.Error())
		case present && s.tabModified(surface):
			failure = UnsavedText(save, kind)
		}
		switch {
		case failure == "":
		case present && kind == "tab":
			// The failure is the error of the tab, which core.grid reports and its card shows and records, as reportError of
			// packages/workbench/plane.js reports it (docs/spec/plugins.md#tab-reports).
			s.report(surface).Error = failure
			s.report(surface).errorDetail = detail
			s.options.Invalidate()
			s.settle()
		case present:
			s.sectionError(s.surfaces.seated[surface], failure, detail)
			s.settle()
		default:
			// The surface left with its plane or its sidebar, so no card or sidebar shows the failure, which lost the work of the
			// person. The error display of the window shows it and records it.
			s.errors.Show(surface, failure, detail)
			s.settle()
		}
		answered(failure == "" && present)
	})
}

// sectionError shows text, the error of an operation of the section surface of seat, as an error notice of its sidebar with the name of
// the section as its title and detail after the text of its error line (saveRefusal), because a section surface has no card (docs/spec/plugins.md#tab-reports,
// docs/spec/notifications.md#sidebar-notice). The notice of a later error of the same surface takes the place of the earlier one.
func (s *Shell) sectionError(seat SidebarSeat, text, detail string) {
	// A window sidebar has no card, and its notice names none.
	card := ""
	if before, _, onCard := strings.Cut(seat.Sidebar, ":"); onCard {
		card = before
	}
	s.errors.NotifyFrom("section-error:"+seat.SurfaceID, NoticeFields{Kind: "error", Title: seat.Title, Text: text, Detail: detail},
		NoticeSource{Kind: "sidebar", Card: card, Sidebar: seat.Sidebar, Plugin: seat.Plugin})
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

// askedCloseCard closes the card id when no tab of it and no section surface of its card sidebars is modified. Otherwise it asks about
// the first modified tab; once that tab is closed, closing the card asks about the next one, then about each modified section surface
// of its card sidebars (askCardSections), or closes the card. It tells whether the card closed.
func (s *Shell) askedCloseCard(id string) (bool, error) {
	return s.closeCardSettled(id, map[string]bool{})
}

// closeCardSettled is askedCloseCard, where settled holds the section surfaces whose changes this close already saved or discarded.
func (s *Shell) closeCardSettled(id string, settled map[string]bool) (bool, error) {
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
	again := func() {
		if _, still := s.findCard(id); still {
			_, err := s.closeCardSettled(id, settled)
			s.showFailure(err)
		}
	}
	if data != nil {
		for _, tab := range data.TabList() {
			if s.tabModified(tab.ID) {
				s.askModified(id, tab, closeAnswers, func(answered bool) {
					if !answered {
						return
					}
					if err := s.closeTab(tab.ID); err != nil {
						s.fail(err)
						return
					}
					again()
				})
				return false, nil
			}
		}
	}
	asks, err := s.askCardSections([]string{id}, settled, again)
	if asks || err != nil {
		return false, err
	}
	return true, s.closeCard(id)
}

// askCardSections asks about the first modified section surface of the card sidebars of the cards cards that settled does not hold,
// before the close that ends them, and tells whether it asks. A save or a discard adds the surface to settled and runs then; a keep ends
// the close (docs/spec/plugins.md#tab-reports).
func (s *Shell) askCardSections(cards []string, settled map[string]bool, then func()) (bool, error) {
	space, _, err := s.settleSpace()
	if err != nil {
		return false, err
	}
	space.Cards = make([]SettleCard, len(cards))
	for i, card := range cards {
		space.Cards[i] = SettleCard{ID: card}
	}
	space.Sidebars = slices.DeleteFunc(space.Sidebars, func(sidebar SettleSidebar) bool {
		return !slices.ContainsFunc(cards, func(card string) bool { return strings.HasPrefix(sidebar.ID, card+":") })
	})
	questions := s.surfaceQuestions(space)
	ask := slices.IndexFunc(questions, func(question ModifiedQuestion) bool { return !settled[question.Surface] })
	if ask < 0 {
		return false, nil
	}
	question := questions[ask]
	s.askSection(question.Sidebar, question.Surface, closeAnswers, func(answered bool) {
		if !answered {
			return
		}
		settled[question.Surface] = true
		then()
	})
	return true, nil
}

// settleModified asks about each modified surface of the shown space in turn with the answers words, in the order of
// ModifiedQuestions: its tabs, then its section surfaces. It gives done false when a surface is kept. The project home shows no space,
// so the window has no surface to ask about, and the window holds the surfaces of the shown space only.
func (s *Shell) settleModified(words modifiedAnswers, done func(settled bool)) {
	if s.plane == nil || s.browsing {
		done(true)
		return
	}
	space, tabs, err := s.settleSpace()
	if err != nil {
		// A space whose sidebars do not read keeps every surface, as a kept question does.
		s.fail(err)
		done(false)
		return
	}
	questions := s.surfaceQuestions(space)
	var next func(index int)
	next = func(index int) {
		if index == len(questions) {
			done(true)
			return
		}
		question := questions[index]
		// A save of an earlier answer can save another surface too, which is then not asked about.
		if !s.tabModified(question.Surface) {
			next(index + 1)
			return
		}
		answered := func(settled bool) {
			if !settled {
				done(false)
				return
			}
			next(index + 1)
		}
		if question.Kind == "tab" {
			s.askModified(question.Card, tabs[question.Surface], words, answered)
			return
		}
		s.askSection(question.Sidebar, question.Surface, words, answered)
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

// settleSpace returns the shown space of the window for the questions (ModifiedQuestions) with its tabs by id: its content cards with
// their tabs, and the sidebars that hold section surfaces in the workbench order, each with the section surfaces of its set in the order
// of the set (spaceSections). A section surface that the last frame does not seat does not exist (docs/spec/plugins.md#sections).
func (s *Shell) settleSpace() (SettleSpace, map[string]layout.Tab, error) {
	project := s.opened()
	space := SettleSpace{ID: project.ActiveSpaceID, Shown: true, Cards: []SettleCard{}, Sidebars: []SettleSidebar{}}
	tabs := map[string]layout.Tab{}
	cards := s.contentCards()
	for _, card := range cards {
		data, err := s.cardData(card.ID)
		if err != nil || data == nil {
			continue // A card without tabs has nothing to ask, and the plane shows the error of a card that does not read.
		}
		settled := SettleCard{ID: card.ID, Tabs: []SettleTab{}}
		for _, tab := range data.TabList() {
			settled.Tabs = append(settled.Tabs, SettleTab{ID: tab.ID, Plugin: tab.Plugin})
			tabs[tab.ID] = tab
		}
		space.Cards = append(space.Cards, settled)
	}
	sections, err := s.spaceSections(project, space.ID, cards)
	if err != nil {
		return SettleSpace{}, nil, fmt.Errorf("space %s: %w", space.ID, err)
	}
	seen := map[string]bool{}
	for _, id := range sections {
		seat, seated := s.surfaces.seated[id]
		if !seated || seen[id] {
			continue
		}
		seen[id] = true
		at := slices.IndexFunc(space.Sidebars, func(sidebar SettleSidebar) bool { return sidebar.ID == seat.Sidebar })
		if at < 0 {
			space.Sidebars = append(space.Sidebars, SettleSidebar{ID: seat.Sidebar, Sections: []SettleSection{}})
			at = len(space.Sidebars) - 1
		}
		space.Sidebars[at].Sections = append(space.Sidebars[at].Sections, SettleSection{Surface: id, Plugin: seat.Plugin})
	}
	// The sidebars go in the workbench order in which the last frame drew them, as core.sidebars reports them; a sidebar that the frame
	// does not draw, such as a hidden window sidebar, goes after them (docs/spec/example-model.md#example-model).
	drawn := s.sidebars.drawnOrder()
	rank := func(id string) int {
		if at := slices.Index(drawn, id); at >= 0 {
			return at
		}
		return len(drawn)
	}
	slices.SortStableFunc(space.Sidebars, func(a, b SettleSidebar) int { return cmp.Compare(rank(a.ID), rank(b.ID)) })
	return space, tabs, nil
}

// surfaceQuestions returns the questions about the modified surfaces of the shown space space in the order that the window asks them.
func (s *Shell) surfaceQuestions(space SettleSpace) []ModifiedQuestion {
	saves := map[string]string{}
	for _, plugin := range s.plugins {
		if plugin.Save != "" {
			saves[plugin.ID] = plugin.Save
		}
	}
	var modified []string
	for _, card := range space.Cards {
		for _, tab := range card.Tabs {
			if s.tabModified(tab.ID) {
				modified = append(modified, tab.ID)
			}
		}
	}
	for _, sidebar := range space.Sidebars {
		for _, section := range sidebar.Sections {
			if s.tabModified(section.Surface) {
				modified = append(modified, section.Surface)
			}
		}
	}
	return ModifiedQuestions([]SettleSpace{space}, saves, modified, "").Questions
}

// sectionAnchor is the anchor of the body of the section section of the sidebar sidebar, which drawSectionSeat records while it shows.
func sectionAnchor(sidebar, section string) string {
	return "core.sidebar.section/" + sidebar + "/" + section
}

// runLater runs the command name with params and gives answer its answer.
func (s *Shell) runLater(name string, params any, answer func(err error)) {
	raw, err := json.Marshal(params)
	if err != nil {
		answer(err)
		return
	}
	s.registry.RunLater(name, raw, func(_ any, err error) { answer(err) })
}

// showSection shows the sidebar that holds the section surface surface of the section section and gives shown nil after the first frame
// that draws its body: a fullscreen card that hides the sidebar restores the arrangement, a hidden window sidebar shows by
// core.sidebar.toggle, a folded card sidebar by core.card.sidebar.toggle, and a tabs set selects the section (whenSectionShown).
func (s *Shell) showSection(sidebar, section, surface string, shown func(err error)) {
	card, side, onCard := strings.Cut(sidebar, ":")
	// A fullscreen card covers the window sidebars and every card outside it.
	if full := s.fullscreen; full != "" && (!onCard || (card != full && !(s.isGroup(full) && slices.Contains(s.planes.ContentInside(full), card)))) {
		s.fullscreen = ""
		s.options.Invalidate()
	}
	wait := func(err error) {
		if err != nil {
			shown(err)
			return
		}
		s.whenSectionShown(sidebar, section, surface, shown)
	}
	if !onCard {
		if on, _ := s.settings.Value(sidebar).(bool); !on { // silent: the settings store checks the type of the value.
			s.runLater("core.sidebar.toggle", sideToggleParam{Side: sidebar}, wait)
			return
		}
		wait(nil)
		return
	}
	data, err := s.cardData(card)
	if err != nil {
		shown(err)
		return
	}
	rect, _ := s.planes.Rect(card) // silent: cardData found the card.
	presented, err := s.presentCard(card, data, rect)
	if err != nil {
		shown(err)
		return
	}
	current, ok := presented[layout.Side(side)]
	if !ok {
		shown(fmt.Errorf("card %s has no %s sidebar", card, side))
		return
	}
	if current.Collapsed {
		s.runLater("core.card.sidebar.toggle", cardSideParam{Card: card, Side: side}, wait)
		return
	}
	wait(nil)
}

// whenSectionShown gives shown nil in the step after the first frame that draws the body of the section of sidebar, which a tabs set shows
// after core.sidebar.section.select, or after the first frame that no longer seats the surface or in which it is no longer modified. Each
// check runs on the event of a drawn frame (afterFrame), never on a time.
func (s *Shell) whenSectionShown(sidebar, section, surface string, shown func(err error)) {
	selected := false
	var check func()
	check = func() {
		if _, seated := s.surfaces.seated[surface]; !seated || !s.tabModified(surface) {
			shown(nil)
			return
		}
		if drawn, err := s.sidebars.held(sidebar, section); err == nil && drawn.frame.Layout == "tabs" && drawn.frame.Tab != section && !selected {
			selected = true
			s.runLater("core.sidebar.section.select", sectionParam{Sidebar: sidebar, Section: section}, func(err error) {
				if err != nil {
					shown(err)
					return
				}
				s.afterFrame(check)
			})
			return
		}
		if _, drawn := s.picker.drawn[sectionAnchor(sidebar, section)]; drawn {
			shown(nil)
			return
		}
		s.afterFrame(check)
	}
	s.afterFrame(check)
	s.options.Invalidate()
}

// afterFrame runs then in the step after the next frame (statusesAfterFrame), where the element tree of that frame can be read.
func (s *Shell) afterFrame(then func()) {
	s.afterFramed = append(s.afterFramed, then)
}

// askSection asks about the modified section surface surface of the sidebar sidebar with the answers words at its section, which
// showSection shows first, and gives answered true when its changes were saved or discarded. The sidebar stays shown after the answer.
// A section that left the window or was saved before its question has nothing to ask.
func (s *Shell) askSection(sidebar, surface string, words modifiedAnswers, answered func(settled bool)) {
	seat, seated := s.surfaces.seated[surface]
	if !seated {
		answered(true)
		return
	}
	s.showSection(sidebar, seat.Section, surface, func(err error) {
		if err != nil {
			// A sidebar that does not show keeps the surface, as the keep answer does.
			s.fail(err)
			answered(false)
			return
		}
		seat, seated := s.surfaces.seated[surface]
		if !seated || !s.tabModified(surface) {
			answered(true)
			return
		}
		s.askSurface(seat.Title+" 섹션에 저장하지 않은 변경이 있습니다", sectionAnchor(sidebar, seat.Section), surface, s.saveOf(seat.Plugin), "section", words,
			answered)
	})
}

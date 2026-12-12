package workbench

import (
	"bytes"
	"encoding/json"
	"fmt"
	"time"

	sok "github.com/soksak-app/core/packages/sok/go/src"
	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// params reads the parameters of a command.
func params[T any](raw json.RawMessage) (T, error) {
	var value T
	if len(raw) == 0 {
		return value, nil
	}
	return value, json.Unmarshal(raw, &value)
}

// command registers name with a function of its parameters, which runs in a step of the main thread.
func command[T any](s *Shell, name string, run func(value T) (any, error)) {
	s.registry.Command(name, func(raw json.RawMessage) (any, error) {
		value, err := params[T](raw)
		if err != nil {
			return nil, fmt.Errorf("%s: %w", name, err)
		}
		return run(value)
	})
}

// recordStatusRead stores the event workbench.status.read of a status read that names a surface. The session of the surface is looked
// up only while the gate stores the event.
func (s *Shell) recordStatusRead(name, surface string, elapsed time.Duration) {
	if !s.events.Admits(sok.LevelDebug, "workbench.status.read") {
		return
	}
	session := ""
	if shown, ok := s.layoutShownSessions()[surface]; ok {
		session = shown.Session
	}
	s.events.StatusRead(name, surface, session, elapsed)
}

// watchLayout is the watcher of the registry that records each command name with its parameters raw that changed the layout of the
// active space, whether it answers at once or later: the event workbench.layout.change (docs/spec/events.json). It reads the layout
// only while the gate stores the event.
func (s *Shell) watchLayout(name string, raw json.RawMessage) func(result any, err error) {
	if s.events == nil || !s.events.Admits(sok.LevelDebug, "workbench.layout.change") {
		return func(any, error) {}
	}
	before := s.layoutText()
	return func(result any, err error) {
		if err != nil {
			return
		}
		if after := s.layoutText(); !bytes.Equal(after, before) {
			s.events.LayoutChange(name, raw, result, after)
		}
	}
}

// layoutText is the JSON text of the stored layout of the active space, {state, leader, lastCard}, or nil without a plane.
func (s *Shell) layoutText() []byte {
	if s.plane == nil || s.planes == nil {
		return nil
	}
	state, leader, last := s.planes.Stored()
	text, err := json.Marshal(map[string]any{"state": state, "leader": leader, "lastCard": last})
	if err != nil {
		return []byte(fmt.Sprintf("unserializable: %v", err))
	}
	return text
}

// later registers name with a function of its parameters that answers in a later step.
func later[T any](s *Shell, name string, run func(value T, answer func(any, error))) {
	s.registry.CommandLater(name, func(raw json.RawMessage, answer func(any, error)) {
		value, err := params[T](raw)
		if err != nil {
			answer(nil, fmt.Errorf("%s: %w", name, err))
			return
		}
		run(value, answer)
	})
}

// act is a command without an answer.
func act[T any](s *Shell, name string, run func(value T) error) {
	command(s, name, func(value T) (any, error) { return nil, run(value) })
}

// focusParam is the parameter of core.card.focus: a card, or nil, which clears the focus (docs/spec/groups.md#focus).
type focusParam struct {
	Card *string `json:"card"`
}

type cardParam struct {
	Card string `json:"card"`
	// Side and Plugin are omitted when empty, so a run of the workbench gives a command only the members that it declares.
	Side   string `json:"side,omitempty"`
	Plugin string `json:"plugin,omitempty"`
}

// splitCardParam retains the side field's presence until its declared error is
// formed; JSON null and an absent field are distinct protocol values.
type splitCardParam struct {
	Card   string          `json:"card"`
	Side   json.RawMessage `json:"side"`
	Plugin string          `json:"plugin"`
}

type addTabParam struct {
	Card   string          `json:"card"`
	Plugin string          `json:"plugin"`
	Params json.RawMessage `json:"params"`
}

type boundaryParam struct {
	Axis     layout.Axis `json:"axis"`
	Line     int         `json:"line"`
	Position *float64    `json:"position,omitempty"`
}

type tabParam struct {
	Tab string `json:"tab"`
}

type idParam struct {
	ID string `json:"id"`
}

// requirePlane returns the error of a command of the plane in a window that shows no project.
func (s *Shell) requirePlane() error {
	if s.plane == nil || s.browsing {
		return fmt.Errorf("no project is shown")
	}
	return nil
}

// register adds the commands of the shell to the registry.
func (s *Shell) register() {
	s.registerHome()
	s.registerRename()
	s.registerSettings()
	s.registerPicker()
	Functions{Text: s.text, Focus: s.exposedFocus, Pointer: s.pointer, Contributions: s.contributions}.Register(s.registry)
	s.registerTabDrag()
	s.registerGroups()
	s.registerCardSidebars()
	s.registerPlugins()
	s.registerSetup()
	s.registerAccounts()
	s.registerDebug()
	s.registerAppearance()
	// The project home shows the projects (docs/spec/projects.md#project-home).
	act(s, "core.projects.browse", func(struct{}) error {
		return s.browse()
	})
	later(s, "core.projects.flush", func(_ struct{}, answer func(any, error)) { s.flushProjects(answerNull(answer)) })
	// core.plugins.apply answers {reloaded} before the new start (docs/spec/installation.md#applying-a-change).
	later(s, "core.plugins.apply", func(_ struct{}, answer func(any, error)) {
		s.applyPlugins(func(reloaded bool, err error) {
			if err != nil {
				answer(nil, err)
				return
			}
			answer(map[string]bool{"reloaded": reloaded}, nil)
		})
	})
	s.registerProjectOpen()
	s.registerFixture()
	s.registerPlacementLast()
	s.registry.Method("surface.window", s.surfaceSpace)
	// The activation answers when the project is shown, as activate of packages/workbench/projects.js resolves after showProject; an
	// activation that is refused shows its error, as core.home.open does.
	later(s, "core.project.activate", func(value idParam, answer func(any, error)) {
		// The work screen comes to the front; an open settings tab stays open behind it (docs/spec/settings.md#opening-and-closing).
		s.settingsState.front = false
		s.activateThen(value.ID, func(err error) {
			s.failed(err)
			answer(nil, nil)
		})
	})
	s.registerProjectClose()
	s.registerNotices()
	s.registerSpecCommands()
	s.registerSidebarToggle()
	s.registry.Command("core.notices.close", func(raw json.RawMessage) (any, error) {
		var params struct {
			ID string `json:"id"`
		}
		if err := json.Unmarshal(raw, &params); err != nil || params.ID == "" {
			return nil, Refuse(InvalidParams, "core.notices.close requires an id")
		}
		if !s.errors.CloseNotice(params.ID) {
			return nil, Refuse(InvalidParams, "notice %s is not shown", params.ID)
		}
		s.options.Invalidate()
		return nil, nil
	})

	// The role handshake of a tab (docs/spec/agent-roles.md#change-of-a-running-agent): the ordered change and the confirmation
	// run in the workspace store of the host; the confirmation names no tab, because it runs on the surface of its caller.
	s.registry.StatusOnSurface("core.tab.role", s.roleStatus)
	s.registry.CommandLater("core.tab.role", func(raw json.RawMessage, answer func(any, error)) {
		var params struct {
			Tab  string  `json:"tab"`
			Role *string `json:"role"`
		}
		if err := json.Unmarshal(raw, &params); err != nil {
			answer(nil, err)
			return
		}
		role := any(nil)
		if params.Role != nil {
			role = *params.Role
		}
		s.calls.CallInOrder("role", "workspace", map[string]any{"kind": "rolePut", "tab": params.Tab, "role": role},
			func(value any, err error) {
				switch {
				case err == nil:
					s.clearRoleFailure(params.Tab)
					s.roleAnswered(params.Tab, value)
				case s.cardOfTab(params.Tab) != "":
					// A role that core cannot assign is the error of the tab, so the person sees it (docs/spec/agent-roles.md#tab-role-state).
					named := "null"
					if params.Role != nil {
						named = *params.Role
					}
					s.showRoleFailure(params.Tab, named, err)
				}
				answer(value, err)
			})
	})
	// The role definitions (docs/spec/agent-roles.md#commands): the host notifies every window of a change of roles.json, which reads
	// core.roles again (refreshRolesStatus).
	s.registry.Status("core.roles", s.rolesDefinitions)
	s.registry.CommandLater("core.role.define", func(raw json.RawMessage, answer func(any, error)) {
		var params struct {
			ID    string   `json:"id"`
			Text  string   `json:"text"`
			Ko    string   `json:"ko"`
			Files []string `json:"files"`
		}
		if err := json.Unmarshal(raw, &params); err != nil {
			answer(nil, err)
			return
		}
		entry := map[string]any{"text": params.Text, "ko": params.Ko, "files": params.Files}
		s.calls.CallInOrder("role define", "workspace", map[string]any{"kind": "roleDefine", "id": params.ID, "entry": entry},
			func(value any, err error) { answer(value, err) })
	})
	s.registry.CommandLater("core.role.remove", func(raw json.RawMessage, answer func(any, error)) {
		var params struct {
			ID string `json:"id"`
		}
		if err := json.Unmarshal(raw, &params); err != nil {
			answer(nil, err)
			return
		}
		s.calls.CallInOrder("role remove", "workspace", map[string]any{"kind": "roleDefinitionRemove", "id": params.ID},
			func(value any, err error) { answer(value, err) })
	})
	s.registry.CommandLaterOnSurface("core.tab.role.confirm", func(raw json.RawMessage, surface string, answer func(any, error)) {
		var params struct {
			Fingerprint string `json:"fingerprint"`
		}
		if err := json.Unmarshal(raw, &params); err != nil {
			answer(nil, err)
			return
		}
		s.calls.CallInOrder("role confirm", "workspace", map[string]any{"kind": "roleConfirm", "tab": surface, "fingerprint": params.Fingerprint},
			func(value any, err error) {
				if err == nil {
					s.roleAnswered(surface, value)
				}
				answer(value, err)
			})
	})

	s.registry.CommandLater("core.window.new", func(_ json.RawMessage, answer func(any, error)) {
		s.newWindow(func(err error) { answer(nil, err) })
	})
	act(s, "core.space.activate", func(value idParam) error { return s.activateSpace(value.ID) })
	act(s, "core.grid.size", func(value struct {
		Card string      `json:"card"`
		Axis layout.Axis `json:"axis"`
		Size float64     `json:"size"`
	}) error {
		if err := s.requirePlane(); err != nil {
			return err
		}
		if !s.plane.SetSize(value.Card, value.Axis, &value.Size) {
			return fmt.Errorf("cannot size %s on %s", value.Card, value.Axis)
		}
		s.settle()
		return nil
	})
	s.registry.CommandLater("core.space.close", func(raw json.RawMessage, answer func(any, error)) {
		value, err := params[idParam](raw)
		if err != nil {
			answer(nil, fmt.Errorf("core.space.close: %w", err))
			return
		}
		project := s.opened()
		if project == nil {
			answer(nil, fmt.Errorf("no project is shown"))
			return
		}
		// The last space does not close. Only the active space has tabs in the plane, so only it can hold a modified tab.
		if len(project.Spaces) == 1 {
			answer(closed(false), nil)
			return
		}
		closeIt := func(settled bool) {
			if !settled {
				answer(closed(false), nil)
				return
			}
			if err := s.closeSpace(value.ID); err != nil {
				answer(nil, err)
				return
			}
			answer(closed(true), nil)
		}
		if value.ID == project.ActiveSpaceID {
			s.settleModified(closeAnswers, closeIt)
			return
		}
		closeIt(true)
	})
	command(s, "core.space.add", func(struct{}) (any, error) {
		space, err := s.addSpace()
		if err != nil {
			return nil, err
		}
		return map[string]string{"id": space.ID, "title": space.Title}, nil
	})
	act(s, "core.layout.balance", func(struct{}) error {
		if err := s.requirePlane(); err != nil {
			return err
		}
		// The card auto-arrange command keeps the layout and gives every card a fair share, which is the resize rule
		// (docs/spec/groups.md#card-commands-on-a-group-card).
		if err := s.planes.Balance(false); err != nil {
			return err
		}
		s.settle()
		return nil
	})
	act(s, "core.card.focus", func(value focusParam) error {
		s.events.Trace("action", func() map[string]any { return map[string]any{"kind": "card.focus", "card": value.Card} })
		if err := s.requirePlane(); err != nil {
			return err
		}
		// null clears the focus: no card holds the ring and the keyboard stays with the workbench (docs/spec/groups.md#focus).
		if value.Card == nil {
			s.focusCard("")
			return nil
		}
		if _, ok := s.findCard(*value.Card); !ok {
			return fmt.Errorf("no card %s", *value.Card)
		}
		// A group card takes no focus ring: its focus is the first content card inside it (docs/spec/groups.md#focus).
		focused := s.planes.Focusable(*value.Card)
		s.focusCard(focused)
		// A card inside a fullscreen group card keeps the fullscreen (docs/spec/groups.md#card-commands-on-a-group-card).
		if !s.shownFullscreen(focused) {
			s.fullscreen = ""
		}
		s.options.Invalidate()
		return nil
	})
	act(s, "core.card.fullscreen", func(value cardParam) error {
		if err := s.requirePlane(); err != nil {
			return err
		}
		if err := s.paneCard(value.Card); err != nil {
			return err
		}
		// A group card shows across the work area with the cards inside it, and its focus is its first content card.
		s.focusCard(s.planes.Focusable(value.Card))
		if s.fullscreen == value.Card {
			s.fullscreen = ""
		} else {
			s.fullscreen = value.Card
		}
		s.options.Invalidate()
		return nil
	})
	command(s, "core.card.split", func(value splitCardParam) (any, error) {
		side := "undefined"
		if len(value.Side) != 0 {
			if string(value.Side) == "null" {
				side = "null"
			} else if err := json.Unmarshal(value.Side, &side); err != nil {
				return nil, fmt.Errorf("core.card.split: %w", err)
			}
		}
		if err := s.requirePlane(); err != nil {
			return nil, err
		}
		return s.splitCard(value.Card, side, value.Plugin)
	})
	command(s, "core.card.close", func(value cardParam) (any, error) {
		if err := s.requirePlane(); err != nil {
			return nil, err
		}
		done, err := s.askedCloseCard(value.Card)
		return closed(done), err
	})
	command(s, "core.boundary.move", func(value boundaryParam) (any, error) {
		if err := s.requirePlane(); err != nil {
			return nil, err
		}
		if !s.plane.HasBoundary(value.Axis, value.Line) {
			return nil, fmt.Errorf("no %s boundary at line %d", value.Axis, value.Line)
		}
		// The registry refused params without the required position before the run (docs/spec/exposure.md#command-parameters).
		moved := s.planes.MoveBoundaryTo(value.Axis, value.Line, *value.Position)
		s.settle()
		return map[string]float64{"position": moved}, nil
	})
	command(s, "core.boundary.center", func(value boundaryParam) (any, error) {
		if err := s.requirePlane(); err != nil {
			return nil, err
		}
		if !s.plane.HasBoundary(value.Axis, value.Line) {
			return nil, fmt.Errorf("no %s boundary at line %d", value.Axis, value.Line)
		}
		centred := s.planes.CenterBoundary(value.Axis, value.Line)
		s.settle()
		return map[string]float64{"position": centred}, nil
	})
	command(s, "core.card.add-tab", func(value addTabParam) (any, error) {
		if err := s.requirePlane(); err != nil {
			return nil, err
		}
		tab, err := s.addTab(value.Card, value.Plugin, value.Params)
		if err != nil {
			return nil, err
		}
		return map[string]string{"tab": tab}, nil
	})
	act(s, "core.tab.select", func(value tabParam) error {
		s.events.Trace("action", func() map[string]any { return map[string]any{"kind": "tab.select", "tab": value.Tab} })
		if err := s.requirePlane(); err != nil {
			return err
		}
		return s.selectTab(value.Tab)
	})
	s.registerTabReload()
	s.registerServiceReload()
	command(s, "core.tab.close", func(value tabParam) (any, error) {
		if err := s.requirePlane(); err != nil {
			return nil, err
		}
		// A tab that the window closed answers closed, as core.layout.close does: a second press on the × of the tab names a tab
		// that is no longer in the plane (F2004).
		if s.closedTabs[value.Tab] {
			return closed(true), nil
		}
		done, err := s.askedCloseTab(value.Tab)
		return closed(done), err
	})
}

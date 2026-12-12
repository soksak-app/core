package workbench

import (
	"context"
	"encoding/json"
	"fmt"
	"slices"
	"strings"

	host "github.com/soksak-app/core/packages/host/go/src"
	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// viewSource is the source of a view that the host mounted on a surface: its generation and the context that carries the source, which
// ends with the source.
type viewSource struct {
	generation uint64
	ctx        context.Context
	cancel     context.CancelFunc
}

// viewSourceEvent is the value of the events view-source-registered and view-source-ended.
type viewSourceEvent struct {
	Plugin     string `json:"plugin"`
	Surface    string `json:"surface"`
	Generation uint64 `json:"generation"`
}

// viewSourceRegistered records the source of the view that the host mounted on a surface and answers the requests that wait for it.
func (s *Shell) viewSourceRegistered(data []any) {
	event, err := s.viewSourceOf("view source registered", data)
	if err != nil {
		s.fail(err)
		return
	}
	if earlier, ok := s.surfaces.sources[event.Surface]; ok {
		earlier.cancel()
	}
	ctx, cancel := context.WithCancel(host.WithViewSource(s.calls.ctx, event.Surface, event.Generation))
	s.surfaces.sources[event.Surface] = viewSource{generation: event.Generation, ctx: ctx, cancel: cancel}
	s.answerMounts(event.Surface, nil)
}

// viewSourceEnded removes the source of a view that ended. An end of an earlier generation than the recorded one changes nothing.
func (s *Shell) viewSourceEnded(data []any) {
	event, err := s.viewSourceOf("view source ended", data)
	if err != nil {
		s.fail(err)
		return
	}
	if current, ok := s.surfaces.sources[event.Surface]; ok && current.generation == event.Generation {
		current.cancel()
		delete(s.surfaces.sources, event.Surface)
	}
}

func (s *Shell) viewSourceOf(place string, data []any) (viewSourceEvent, error) {
	if len(data) != 1 {
		return viewSourceEvent{}, fmt.Errorf("%s: the event carries %d values, want one", place, len(data))
	}
	event, err := decode[viewSourceEvent](data[0])
	if err != nil {
		return viewSourceEvent{}, fmt.Errorf("%s: %w", place, err)
	}
	if event.Surface == "" || event.Generation == 0 {
		return viewSourceEvent{}, fmt.Errorf("%s: the event names no surface and generation", place)
	}
	return event, nil
}

// mountedView answers with the view source of surface. A held surface whose placement has not finished may still mount a view, so its
// answer waits for the mount or the end of the placement; every other surface answers at once.
func (s *Shell) mountedView(surface string, answer func(MountedView, bool, error)) {
	if source, ok := s.surfaces.sources[surface]; ok {
		answer(MountedView{Generation: source.generation, Context: source.ctx}, true, nil)
		return
	}
	if held := s.surfaces.held[surface]; held != nil && !held.hosted {
		s.surfaces.mounts[surface] = append(s.surfaces.mounts[surface], answer)
		return
	}
	answer(MountedView{}, false, nil)
}

// answerMounts answers the requests that wait for the mount of surface: with err when it is not nil, and else with the current source.
func (s *Shell) answerMounts(surface string, err error) {
	waiting := s.surfaces.mounts[surface]
	delete(s.surfaces.mounts, surface)
	for _, answer := range waiting {
		if err != nil {
			answer(MountedView{}, false, err)
			continue
		}
		s.mountedView(surface, answer)
	}
}

// ownedPorts returns the ports of the owned sessions of the window: the sidecars of the plugins that declare sessions, the layout and the
// status and event writers of the window.
func (s *Shell) ownedPorts() OwnedPorts {
	return OwnedPorts{
		Sidecar: func(plugin string) (string, bool) {
			unit := s.units[plugin]
			if unit == nil || !unit.Sessions {
				return "", false
			}
			if len(unit.Sidecars) != 1 {
				return "", true
			}
			return unit.Sidecars[0], true
		},
		Sidecars: func() []string {
			var names []string
			for _, unit := range s.units {
				if unit.Sessions && len(unit.Sidecars) == 1 {
					names = append(names, unit.Sidecars[0])
				}
			}
			slices.Sort(names)
			return slices.Compact(names)
		},
		Port:    func(name string) OwnedSidecar { return s.tabs.sidecars.OwnedPort(name) },
		Plugin:  s.layoutPluginOf,
		Mounted: s.mountedView,
		Shown:   s.layoutShownSessions,
		Random:  func() string { return issueID(s.options.Random, "os-", func(string) bool { return false }) },
		Emit:    s.emitTabEvent,
		Listen: func(name, surface string, listener func(json.RawMessage), answer func(func(), error)) {
			s.tabs.sidecars.Port(name).On(surface, listener, answer)
		},
		Fail: func(place, text string) {
			s.errors.Show(place, text, "")
			s.options.Invalidate()
		},
		Changed: func() {
			if err := s.registry.Changed(); err != nil {
				s.fail(err)
			}
		},
		Elsewhere: func(surface string) bool {
			// Only an id that the window does not hold is read by its form (docs/spec/exposure.md#surface-ids).
			return s.surfaceKind(surface) == "" && serviceSurface(surface) && !strings.HasPrefix(surface, servicePrefix+s.options.Name+"/")
		},
	}
}

// registerOwnedSessions registers the owned-session commands and the status core.sessions (docs/spec/plugins.md#owned-sessions).
func (s *Shell) registerOwnedSessions() {
	type sessionParam struct {
		Plugin   string          `json:"plugin"`
		Params   json.RawMessage `json:"params"`
		Size     Size            `json:"size"`
		Env      json.RawMessage `json:"env"`
		Deferred bool            `json:"deferred"`
		Input    json.RawMessage `json:"input"`
	}
	s.registry.CommandLaterOnSurface("core.session.open", func(raw json.RawMessage, surface string, answer func(any, error)) {
		value, err := params[sessionParam](raw)
		if err != nil {
			answer(nil, fmt.Errorf("core.session.open: %w", err))
			return
		}
		if surface == "" {
			answer(nil, fmt.Errorf("core.session.open needs the surface of its caller"))
			return
		}
		s.owned.Open(surface, value.Plugin, value.Params, value.Size, value.Env, value.Deferred, value.Input, func(session string, err error) {
			if err != nil {
				answer(nil, err)
				return
			}
			answer(map[string]string{"session": session}, nil)
		})
	})
	type startParam struct {
		Session string `json:"session"`
	}
	s.registry.CommandLaterOnSurface("core.session.start", func(raw json.RawMessage, surface string, answer func(any, error)) {
		value, err := params[startParam](raw)
		if err != nil {
			answer(nil, fmt.Errorf("core.session.start: %w", err))
			return
		}
		if surface == "" {
			answer(nil, fmt.Errorf("core.session.start needs the surface of its caller"))
			return
		}
		s.owned.Start(surface, value.Session, func(err error) {
			if err != nil {
				answer(nil, err)
				return
			}
			answer(map[string]string{"session": value.Session}, nil)
		})
	})
	type secretsParam struct {
		Session string          `json:"session"`
		Secrets json.RawMessage `json:"secrets"`
	}
	s.registry.CommandLaterOnSurface("core.session.secrets", func(raw json.RawMessage, surface string, answer func(any, error)) {
		value, err := params[secretsParam](raw)
		if err != nil {
			answer(nil, fmt.Errorf("core.session.secrets: %w", err))
			return
		}
		s.addSessionSecrets(surface, value.Session, value.Secrets, func(err error) {
			if err != nil {
				answer(nil, err)
				return
			}
			answer(map[string]any{}, nil)
		})
	})
	type resizeParam struct {
		Session string `json:"session"`
		Size    Size   `json:"size"`
	}
	s.registry.CommandLaterOnSurface("core.session.resize", func(raw json.RawMessage, surface string, answer func(any, error)) {
		value, err := params[resizeParam](raw)
		if err != nil {
			answer(nil, fmt.Errorf("core.session.resize: %w", err))
			return
		}
		s.owned.Resize(surface, value.Session, value.Size, func(err error) { answer(nil, err) })
	})
	type endParam struct {
		Session string `json:"session"`
	}
	s.registry.CommandLaterOnSurface("core.session.end", func(raw json.RawMessage, surface string, answer func(any, error)) {
		value, err := params[endParam](raw)
		if err != nil {
			answer(nil, fmt.Errorf("core.session.end: %w", err))
			return
		}
		s.owned.End(surface, value.Session, func(err error) { answer(nil, err) })
	})
	type textParam struct {
		Session string  `json:"session"`
		Text    *string `json:"text"`
	}
	s.registry.CommandLaterOnSurface("core.session.input", func(raw json.RawMessage, surface string, answer func(any, error)) {
		value, err := params[textParam](raw)
		if err != nil {
			answer(nil, fmt.Errorf("core.session.input: %w", err))
			return
		}
		if surface == "" {
			answer(nil, fmt.Errorf("core.session.input requires the surface of its caller"))
			return
		}
		if value.Text == nil {
			answer(nil, fmt.Errorf("core.session.input text must be a string"))
			return
		}
		s.owned.Input(surface, value.Session, *value.Text, func(err error) {
			if err != nil {
				answer(nil, err)
				return
			}
			answer(map[string]any{}, nil)
		})
	})
	// pasted answers a command of name that pastes its text and then types an input of the session through call
	// (docs/spec/plugins.md#owned-sessions).
	pasted := func(name string, call func(caller, session, text string, answer func(error))) func(json.RawMessage, string, func(any, error)) {
		return func(raw json.RawMessage, surface string, answer func(any, error)) {
			value, err := params[textParam](raw)
			if err != nil {
				answer(nil, fmt.Errorf("%s: %w", name, err))
				return
			}
			if surface == "" {
				answer(nil, fmt.Errorf("%s requires the surface of its caller", name))
				return
			}
			if value.Text == nil {
				answer(nil, fmt.Errorf("%s text must be a string", name))
				return
			}
			call(surface, value.Session, *value.Text, func(err error) {
				if err != nil {
					answer(nil, err)
					return
				}
				answer(map[string]any{}, nil)
			})
		}
	}
	s.registry.CommandLaterOnSurface("core.session.send", pasted("core.session.send", s.owned.Send))
	s.registry.CommandLaterOnSurface("core.session.sendnow", pasted("core.session.sendnow", s.owned.SendNow))
	type readParam struct {
		Session string          `json:"session"`
		From    json.RawMessage `json:"from"`
		Count   json.RawMessage `json:"count"`
	}
	s.registry.CommandLaterOnSurface("core.session.read", func(raw json.RawMessage, surface string, answer func(any, error)) {
		value, err := params[readParam](raw)
		if err != nil {
			answer(nil, fmt.Errorf("core.session.read: %w", err))
			return
		}
		if surface == "" {
			answer(nil, fmt.Errorf("core.session.read requires the surface of its caller"))
			return
		}
		s.owned.Read(surface, value.Session, value.From, value.Count, func(screen json.RawMessage, err error) {
			if err != nil {
				answer(nil, err)
				return
			}
			answer(screen, nil)
		})
	})
	s.registry.Status("core.sessions", func() any { return s.owned.Status() })
}

// layoutOpenWithSession opens the tab of core.layout.open. When its params name a session, the session must be open, and the tab shows it
// (docs/spec/plugins.md#owned-sessions).
func (s *Shell) layoutOpenWithSession(value layoutOpenParam) (map[string]string, error) {
	session, err := sessionOfParams(value.Params)
	if err != nil {
		return nil, err
	}
	if session != "" && !s.owned.IsOpen(session) {
		return nil, fmt.Errorf("session %s is not open", session)
	}
	result, err := s.openLayoutTab(value)
	if err != nil {
		return nil, err
	}
	if session != "" {
		s.owned.Show(result["tab"], session, s.cardSizeOf(result["tab"]), func(err error) {
			if err != nil {
				s.fail(err)
			}
		})
	}
	return result, nil
}

// sessionOfParams returns the session that the params name, or "" when they name none.
func sessionOfParams(raw json.RawMessage) (string, error) {
	if len(raw) == 0 {
		return "", nil
	}
	var named struct {
		Session *string `json:"session"`
	}
	if err := json.Unmarshal(raw, &named); err != nil {
		return "", fmt.Errorf("core.layout.open params: %w", err)
	}
	if named.Session == nil {
		return "", nil
	}
	return *named.Session, nil
}

// adoptSessions adopts the owned sessions of the restored layout and then runs then (docs/spec/persistent-services.md#owned-sessions).
func (s *Shell) adoptSessions(then func()) {
	surfaces, err := s.layoutSurfaces()
	if err != nil {
		s.fail(err)
		then()
		return
	}
	s.owned.Adopt(s.liveOwners(surfaces), func(err error) {
		if err != nil {
			s.fail(err)
		}
		then()
	})
}

// liveOwners returns the test of the owners whose sessions stay: the surfaces that the list holds and the service of each loaded plugin
// in this window, which restarts with the window as a restored tab does (docs/spec/persistent-services.md#owned-sessions).
func (s *Shell) liveOwners(surfaces []retainedSurface) func(string) bool {
	live := map[string]bool{}
	for _, item := range surfaces {
		live[item.Surface] = true
	}
	for id, unit := range s.units {
		if unit.Service != nil {
			live[s.serviceID(id)] = true
		}
	}
	return func(surface string) bool { return live[surface] }
}

// cardSizeOf returns the size of the card of tab in points at the backing scale of the window, or the zero size when the card has no
// rectangle yet.
func (s *Shell) cardSizeOf(tab string) Size {
	card := s.cardOfTab(tab)
	rect, ok := s.cardRect(card)
	if !ok {
		return Size{}
	}
	window, err := s.windowView()
	if err != nil {
		s.failWindowRead(err)
		return Size{}
	}
	return Size{Width: float64(rect.W), Height: float64(rect.H), Scale: float64(window.Scale)}
}

// sizeChangedCards sends the size of each card whose frame changed since the last layout to the sessions that its tabs show. A frame
// that did not change and a card without a measured frame send nothing (docs/spec/plugins.md#owned-sessions).
func (s *Shell) sizeChangedCards(scale float64) {
	if s.cardFrames == nil {
		s.cardFrames = map[string]layout.Rect{}
	}
	shown := s.owned.ShownTabs()
	for _, id := range s.planes.Cards() {
		rect, ok := s.cardRect(id)
		if !ok {
			continue
		}
		size := Size{Width: float64(rect.W), Height: float64(rect.H), Scale: scale}
		// A card without a measured frame, such as a card that a fullscreen card hides, gives no size: its frame is not recorded, so the
		// next layout that measures the card sends its size.
		if !size.positive() {
			delete(s.cardFrames, id)
			continue
		}
		if last, seen := s.cardFrames[id]; seen && last == rect {
			continue
		}
		s.cardFrames[id] = rect
		for _, tab := range shown {
			if s.cardOfTab(tab) != id {
				continue
			}
			s.owned.CardFrame(tab, size, func(err error) {
				if err != nil {
					s.fail(err)
				}
			})
		}
	}
}

// layoutShownSessions returns the sessions that the tabs of the layouts name in their params, with the stored titles of the tabs.
func (s *Shell) layoutShownSessions() map[string]ShownTab {
	shown := map[string]ShownTab{}
	for i := range s.projects {
		for _, space := range s.projects[i].Spaces {
			var stored storedLayout
			if err := json.Unmarshal(space.Layout, &stored); err != nil {
				s.fail(fmt.Errorf("space %s: %w", space.ID, err))
				return shown
			}
			cards, err := stored.State.Cards()
			if err != nil {
				s.fail(fmt.Errorf("space %s: %w", space.ID, err))
				return shown
			}
			visit := func(tab layout.Tab, _ bool) {
				session, err := sessionOfParams(tab.Rest["params"])
				if err != nil {
					s.fail(fmt.Errorf("tab %s: %w", tab.ID, err))
					return
				}
				if session != "" {
					shown[tab.ID] = ShownTab{Session: session, Title: tab.Title}
				}
			}
			eachTab(cards, visit)
			// The layers without a home are tabs of the space too (docs/spec/plugins.md#layers).
			eachLooseTab(stored.Layers, visit)
		}
	}
	return shown
}

// layoutPluginOf returns the plugin of the surface in the layouts of the window, or "".
func (s *Shell) layoutPluginOf(surface string) string {
	surfaces, err := s.layoutSurfaces()
	if err != nil {
		s.fail(err)
		return ""
	}
	for _, item := range surfaces {
		if item.Surface == surface {
			return item.Plugin
		}
	}
	return ""
}

// accountKeyConsumed refuses the item of the key of the account of a custom provider of plugin before any read: a caller that is not a
// surface of plugin, which is the consumer of the key, an account that is not a record of plugin and an account of a kind
// (docs/spec/plugins.md#owned-sessions).
func (s *Shell) accountKeyConsumed(plugin, account, surface string) error {
	if s.surfacePlugin(surface) != plugin {
		return fmt.Errorf("account %s/%s is read by %s only", plugin, account, plugin)
	}
	_, err := s.accounts.provided(plugin, account, noKey)
	return err
}

// addSessionSecrets runs core.session.secrets for the caller surface: the consumer of secret settings adds them to the environment of a
// deferred session that has not started, also of a session that another surface owns (docs/spec/plugins.md#owned-sessions). The refusals
// come in the order of the form, the session and each setting, before any keychain read; the shell then reads each value itself, and a
// setting without a stored value sends nothing. The variables go in one env message under the owner surface; no answer or error holds a
// value.
func (s *Shell) addSessionSecrets(surface, session string, raw json.RawMessage, answer func(error)) {
	secrets, err := sessionSecrets(raw)
	if err != nil {
		answer(err)
		return
	}
	if _, err := s.owned.unstarted(session); err != nil {
		answer(err)
		return
	}
	for _, secret := range secrets {
		check := s.secretConsumed
		if secret.Account != "" {
			check = s.accountKeyConsumed
		}
		if err := check(secret.Plugin, secret.Account+secret.Key, surface); err != nil {
			answer(err)
			return
		}
	}
	env := make([]map[string]string, 0, len(secrets))
	var next func(index int)
	next = func(index int) {
		if index == len(secrets) {
			s.owned.addEnv(session, env, answer)
			return
		}
		secret := secrets[index]
		if secret.Account != "" {
			// The key of an account is read with accountKeyGet and goes only into the env message (docs/spec/plugins.md#custom-providers).
			s.accounts.storedKey(secret.Plugin, secret.Account, func(value string, found bool, err error) {
				// The host answers a keychain failure with account key <id>: <reason>, which names the account and holds no value, and the
				// page passes it as it comes (packages/workbench/owned-sessions.js).
				if err != nil {
					answer(err)
					return
				}
				if !found {
					answer(fmt.Errorf("account %s/%s has no stored key for variable %s", secret.Plugin, secret.Account, secret.Name))
					return
				}
				env = append(env, map[string]string{"name": secret.Name, "value": value})
				next(index + 1)
			})
			return
		}
		s.secretStored(secret.Plugin, secret.Key, func(value string, found bool, err error) {
			if err != nil {
				answer(err)
				return
			}
			if !found {
				answer(fmt.Errorf("secret %s.%s has no stored value for variable %s", secret.Plugin, secret.Key, secret.Name))
				return
			}
			env = append(env, map[string]string{"name": secret.Name, "value": value})
			next(index + 1)
		})
	}
	next(0)
}

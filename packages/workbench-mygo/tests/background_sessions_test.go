// A background session keeps the sidecar session of a tab that has no mounted surface (docs/spec/plugins.md). A tab whose surface
// stays mounted while another tab of its card is shown already owns its session with its image region, so a background open for it
// would be a second owner of the same surface. Each decision is the event workbench.background.session.
package workbench_test

import (
	"context"
	"encoding/json"
	"errors"
	"sync"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

type sentMessage struct {
	surface string
	body    string
}

// backgroundHost is the host side of the sidecar calls of a window. The window reaches it through the real ports of its sidecars
// (HostSidecars): it records each message that the window sends, keeps the surfaces that the window listens to, and takes the
// failures and the held registration that the test sets.
type backgroundHost struct {
	mu        sync.Mutex
	sends     []sentMessage
	listening map[string]bool
	// listenFailure and sendFailure are the errors of each sidecarListen and sidecarSend.
	listenFailure error
	sendFailure   error
	// listenGate, when set, holds each registration of a listener after the host recorded it, until it opens.
	listenGate *gate
	// answer is the reply body of each sidecarSend that waits for its answer, and asks the correlation identifiers of those sends.
	answer json.RawMessage
	asks   [][]string
}

func (b *backgroundHost) table() map[string]workbench.HostCall {
	return map[string]workbench.HostCall{
		"sidecarListen": func(_ context.Context, argument json.RawMessage) (any, error) {
			var request struct {
				ID string
				On bool
			}
			if err := json.Unmarshal(argument, &request); err != nil {
				return nil, err
			}
			b.mu.Lock()
			failure, gate := b.listenFailure, b.listenGate
			if failure == nil {
				if request.On {
					b.listening[request.ID] = true
				} else {
					delete(b.listening, request.ID)
				}
			}
			b.mu.Unlock()
			if failure != nil {
				return nil, failure
			}
			if gate != nil && request.On {
				gate.wait()
			}
			return nil, nil
		},
		"sidecarSend": func(_ context.Context, argument json.RawMessage) (any, error) {
			var request struct {
				Surface string
				Body    json.RawMessage
				Cids    []string
				Answer  bool
			}
			if err := json.Unmarshal(argument, &request); err != nil {
				return nil, err
			}
			b.mu.Lock()
			defer b.mu.Unlock()
			if b.sendFailure != nil {
				return nil, b.sendFailure
			}
			b.sends = append(b.sends, sentMessage{request.Surface, string(request.Body)})
			if request.Answer {
				b.asks = append(b.asks, request.Cids)
				return b.answer, nil
			}
			return nil, nil
		},
	}
}

// opened returns the messages that the host received.
func (b *backgroundHost) opened() []sentMessage {
	b.mu.Lock()
	defer b.mu.Unlock()
	return append([]sentMessage(nil), b.sends...)
}

// listens returns the number of surfaces that the window listens to.
func (b *backgroundHost) listens() int {
	b.mu.Lock()
	defer b.mu.Unlock()
	return len(b.listening)
}

func (b *backgroundHost) listensTo(surface string) bool {
	b.mu.Lock()
	defer b.mu.Unlock()
	return b.listening[surface]
}

const backgroundSidecar = "@scope/fixture-sidecar"

type backgroundHarness struct {
	sessions *workbench.BackgroundSessions
	sidecar  *backgroundHost
	ports    *workbench.HostSidecars
	pending  steps
	tabs     []workbench.BackgroundTab
	mounted  map[string]bool
	held     map[string]bool
	reports  []string
	events   *stateEvents
	ready    bool
	failed   bool
	wait     func(error)
	settings map[string]any
	missing  bool
	// start declares the fields directory and params of the declaration.
	start bool
	// programs records each program state that the sessions gave and each end of one, as "set <tab> <sidecar> <value>" and "end <tab>".
	programs []string
}

func newBackground() *backgroundHarness {
	h := &backgroundHarness{sidecar: &backgroundHost{listening: map[string]bool{}}, mounted: map[string]bool{}, held: map[string]bool{},
		events: &stateEvents{}, ready: true, pending: make(steps, 256)}
	h.ports = workbench.NewHostSidecars(workbench.NewCalls(h.sidecar.table(), h.pending.post), func(text string) { h.reports = append(h.reports, text) })
	h.sessions = workbench.NewBackgroundSessions(workbench.BackgroundPorts{
		Ready:  func() bool { return h.ready },
		Failed: func() bool { return h.failed },
		Wait:   func(answer func(error)) { h.wait = answer },
		Tabs:   func() []workbench.BackgroundTab { return h.tabs },
		Declaration: func(plugin string) *workbench.BackgroundDeclaration {
			if plugin != "session" {
				return nil
			}
			declaration := &workbench.BackgroundDeclaration{Sidecar: backgroundSidecar, Operation: "open"}
			if h.settings != nil {
				declaration.Settings = map[string]string{"shell": "program", "absent": "unset"}
			}
			if h.start {
				declaration.Directory = "directory"
				declaration.Params = map[string]string{"program": "program", "args": "args", "directory": "directory"}
			}
			return declaration
		},
		Held:    func(tab string) bool { return h.held[tab] },
		Mounted: func(tab string) bool { return h.mounted[tab] },
		Sidecar: func(name string) workbench.BackgroundSidecar {
			if h.missing {
				return nil
			}
			return h.ports.Port(name)
		},
		Settings: func(string) map[string]any { return h.settings },
		Report:   func(text string) { h.reports = append(h.reports, text) },
		Emit:     h.events.emit,
		Program: func(tab, sidecar string, value json.RawMessage) {
			h.programs = append(h.programs, "set "+tab+" "+sidecar+" "+string(value))
		},
		ProgramEnd: func(tab string) { h.programs = append(h.programs, "end "+tab) },
		Activity: func(tab, sidecar string, value json.RawMessage) {
			h.programs = append(h.programs, "activity "+tab+" "+sidecar+" "+string(value))
		},
		Correlation: func() string { return "bg-1" },
	})
	return h
}

func (h *backgroundHarness) sync(t *testing.T) {
	t.Helper()
	if err := h.sessions.Sync(); err != nil {
		t.Fatal(err)
	}
	h.pending.drain(t)
}

// deliver gives the message body of surface to the window as the host does, and runs the steps that follow it.
func (h *backgroundHarness) deliver(t *testing.T, surface, body string) {
	t.Helper()
	h.ports.Message(backgroundSidecar, surface, json.RawMessage(body))
	h.pending.drain(t)
}

func (h *backgroundHarness) decisions(tab string) []string {
	var decisions []string
	for _, event := range h.events.events {
		if event.name == "workbench.background.session" && event.fields["tab"] == tab {
			decisions = append(decisions, event.fields["action"].(string)+":"+event.fields["surface"].(string))
		}
	}
	return decisions
}

func (h *backgroundHarness) opens(tab string) int {
	count := 0
	for _, send := range h.sidecar.opened() {
		if send.surface == tab {
			count++
		}
	}
	return count
}

func twoTabs() []workbench.BackgroundTab {
	return []workbench.BackgroundTab{{ID: "shown", Plugin: "session", Active: true}, {ID: "hidden", Plugin: "session"}}
}

func TestABackgroundSessionOpensOnlyForATabWithoutAMountedSurfaceAndEndsWhenItsSurfaceMounts(t *testing.T) {
	h := newBackground()
	h.ready = false
	h.tabs = twoTabs()
	h.mounted["shown"] = true
	h.sync(t)
	equal(t, len(h.sidecar.opened()), 0)
	h.sync(t)
	// A sync before the project context is committed waits once, and the commit syncs.
	h.ready = true
	h.wait(nil)
	h.pending.drain(t)
	equal(t, h.opens("hidden"), 1)
	equal(t, h.sidecar.opened()[0], sentMessage{"hidden", `{"operation":"open"}`})
	equal(t, h.decisions("hidden"), []string{"open:absent"})
	equal(t, h.events.events[0], savedEvent{"info", "workbench.background.session",
		map[string]any{"tab": "hidden", "plugin": "session", "sidecar": backgroundSidecar, "action": "open", "surface": "absent"}})

	// A tab of another plugin is shown in the card. The surface of the first tab stays mounted and keeps its session.
	h.tabs = []workbench.BackgroundTab{{ID: "shown", Plugin: "session"}, {ID: "hidden", Plugin: "session"}, {ID: "doc", Plugin: "document", Active: true}}
	h.sync(t)
	h.sync(t)
	equal(t, h.opens("shown"), 0)
	equal(t, h.decisions("shown"), []string{"skip:mounted"})
	equal(t, len(h.decisions("doc")), 0)

	// The tab that had a background session is shown: its surface mounts and owns the session from then on.
	h.tabs[1].Active, h.tabs[2].Active = true, false
	h.mounted["hidden"] = true
	h.sync(t)
	equal(t, h.decisions("hidden"), []string{"open:absent", "stop:mounted"})
	// A respawned service announces the new connection; only a background session reopens, and this tab has none any more.
	h.deliver(t, "hidden", `{"event":"connection","connected":true}`)
	equal(t, h.opens("hidden"), 1)
	equal(t, len(h.reports), 0)
}

func TestAFailedProjectContextStartsNoSessionAndReportsNothing(t *testing.T) {
	h := newBackground()
	h.ready = false
	h.tabs = twoTabs()
	h.sync(t)
	h.failed = true
	h.wait(errors.New("initial project context failed"))
	h.pending.drain(t)
	h.sync(t)
	equal(t, len(h.sidecar.opened()), 0)
	equal(t, len(h.reports), 0)
}

func TestATabWithoutADeclarationOrWithAHeldImageDetachOpensNoSession(t *testing.T) {
	h := newBackground()
	h.tabs = []workbench.BackgroundTab{{ID: "held", Plugin: "session"}, {ID: "doc", Plugin: "document"}}
	h.held["held"] = true
	h.sync(t)
	equal(t, len(h.sidecar.opened()), 0)
	equal(t, len(h.events.events), 0)
	h.held["held"] = false
	h.sync(t)
	equal(t, h.opens("held"), 1)
}

func TestAnUnavailableSidecarIsRefused(t *testing.T) {
	h := newBackground()
	h.tabs = []workbench.BackgroundTab{{ID: "a", Plugin: "session"}}
	h.missing = true
	equal(t, message(h.sessions.Sync()), "background sidecar unavailable: "+backgroundSidecar)
}

func TestTheDeclaredSettingsFillTheirRequestFields(t *testing.T) {
	h := newBackground()
	h.settings = map[string]any{"program": "zsh"}
	h.tabs = []workbench.BackgroundTab{{ID: "a", Plugin: "session"}}
	h.sync(t)
	equal(t, h.sidecar.opened()[0].body, `{"operation":"open","shell":"zsh"}`)
}

// The request starts the session as the surface of the tab would: in the start directory of the tab, with the mapped parameters that
// the tab holds, a parameter replacing the start directory in the same field (docs/spec/plugins.md#background-sessions).
func TestTheStartDirectoryAndTheMappedTabParametersFillTheirRequestFields(t *testing.T) {
	h := newBackground()
	h.start = true
	root := "/work/session"
	h.tabs = []workbench.BackgroundTab{
		{ID: "a", Plugin: "session", Directory: &root, Params: map[string]json.RawMessage{"program": json.RawMessage(`"claude"`), "args": json.RawMessage(`["--verbose"]`)}},
		{ID: "b", Plugin: "session", Directory: &root, Params: map[string]json.RawMessage{"directory": json.RawMessage(`"/work/other"`)}},
		{ID: "c", Plugin: "session"},
	}
	h.sync(t)
	opened := h.sidecar.opened()
	equal(t, len(opened), 3)
	bodies := map[string]string{}
	for _, message := range opened {
		bodies[message.surface] = message.body
	}
	equal(t, bodies["a"], `{"args":["--verbose"],"directory":"/work/session","operation":"open","program":"claude"}`)
	equal(t, bodies["b"], `{"directory":"/work/other","operation":"open"}`)
	equal(t, bodies["c"], `{"operation":"open"}`)
}

func TestAReconnectionOpensAgainWithTheCurrentSettingsAndIsRecordedEachTime(t *testing.T) {
	h := newBackground()
	h.settings = map[string]any{"program": "zsh"}
	h.tabs = []workbench.BackgroundTab{{ID: "a", Plugin: "session"}}
	h.sync(t)
	h.settings["program"] = "fish"
	h.deliver(t, "a", `{"event":"connection","connected":true}`)
	h.deliver(t, "a", `{"event":"connection","connected":true}`)
	equal(t, h.sidecar.opened()[1].body, `{"operation":"open","shell":"fish"}`)
	equal(t, h.decisions("a"), []string{"open:absent", "reopen:absent", "reopen:absent"})
}

func TestTheFailuresOfASessionAreReported(t *testing.T) {
	h := newBackground()
	h.tabs = []workbench.BackgroundTab{{ID: "a", Plugin: "session"}}
	h.sync(t)
	h.deliver(t, "a", `{"event":"connection","connected":false}`)
	h.deliver(t, "a", `{"event":"connection","connected":false,"reason":"spawn failed"}`)
	h.deliver(t, "a", `{"error":"bad"}`)
	h.deliver(t, "a", `{"error":"bad","reason":"why"}`)
	h.deliver(t, "a", `{"body":{"error":"inner","reason":"deep"}}`)
	h.deliver(t, "a", `{"ok":true}`)
	h.deliver(t, "a", `{"error":""}`)
	h.deliver(t, "a", `null`)
	equal(t, h.reports, []string{
		"background session a: sidecar connection failed",
		"background session a: sidecar connection failed: spawn failed",
		"background session a: bad",
		"background session a: bad: why",
		"background session a: inner: deep",
	})
	h.sidecar.sendFailure = errors.New("closed")
	h.deliver(t, "a", `{"event":"connection","connected":true}`)
	equal(t, h.reports[len(h.reports)-1], "background session a reopen failed: closed")
}

func TestAFailedOpenEndsTheSessionSoTheNextSyncOpensAgain(t *testing.T) {
	h := newBackground()
	h.tabs = []workbench.BackgroundTab{{ID: "a", Plugin: "session"}}
	h.sidecar.sendFailure = errors.New("closed")
	h.sync(t)
	// The port of the sidecar reports the failed send, and the session reports that its open failed.
	equal(t, h.reports, []string{"sidecar " + backgroundSidecar + ": send failed: closed", "background session a open failed: closed"})
	h.sidecar.sendFailure = nil
	h.sync(t)
	equal(t, h.opens("a"), 1)
}

func TestAFailedSubscriptionIsReportedAndSendsNothing(t *testing.T) {
	h := newBackground()
	h.tabs = []workbench.BackgroundTab{{ID: "a", Plugin: "session"}}
	h.sidecar.listenFailure = errors.New("refused")
	h.sync(t)
	equal(t, h.reports, []string{"background session a listener failed: refused"})
	equal(t, len(h.sidecar.opened()), 0)
}

func TestTheOpenFollowsTheSubscription(t *testing.T) {
	h := newBackground()
	h.sidecar.listenGate = newGate()
	h.tabs = []workbench.BackgroundTab{{ID: "a", Plugin: "session"}}
	h.sync(t)
	equal(t, len(h.sidecar.opened()), 0)
	h.sidecar.listenGate.open()
	h.pending.drain(t)
	equal(t, h.opens("a"), 1)
}

func TestABackgroundSessionWhoseTabClosesBeforeItsSubscriptionFinishedEndsTheSubscription(t *testing.T) {
	h := newBackground()
	h.sidecar.listenGate = newGate()
	h.tabs = []workbench.BackgroundTab{{ID: "a", Plugin: "session"}}
	h.sync(t)
	if !h.sidecar.listensTo("a") {
		t.Fatal("no listener")
	}
	h.tabs = nil
	h.sync(t)
	h.sidecar.listenGate.open()
	h.pending.drain(t)
	equal(t, h.sidecar.listens(), 0)
	equal(t, len(h.sidecar.opened()), 0)
	equal(t, len(h.reports), 0)
}

func TestClosingATabEndsItsSessionAndForgetsItsDecision(t *testing.T) {
	h := newBackground()
	h.tabs = []workbench.BackgroundTab{{ID: "a", Plugin: "session"}}
	h.sync(t)
	h.tabs = nil
	h.sync(t)
	equal(t, h.sidecar.listens(), 0)
	h.tabs = []workbench.BackgroundTab{{ID: "a", Plugin: "session"}}
	h.sync(t)
	equal(t, h.decisions("a"), []string{"open:absent", "open:absent"})
}

func TestTheHostSidecarsShareOneOrderAndOneRegistrationOfAPair(t *testing.T) {
	var calls []string
	queue := make(chan struct{}, 8)
	host := workbench.NewCalls(map[string]workbench.HostCall{
		"sidecarListen": recordCall(&calls, "listen", queue),
		"sidecarSend":   recordCall(&calls, "send", queue),
	}, func(task func()) { task() })
	sidecars := workbench.NewHostSidecars(host, func(text string) { calls = append(calls, "report "+text) })
	port := sidecars.Port("fieldprobe")
	var messages []string
	var stops []func()
	listen := func() {
		done := make(chan struct{})
		port.On("a", func(body json.RawMessage) { messages = append(messages, string(body)) }, func(stop func(), err error) {
			if err != nil {
				t.Error(err)
			}
			stops = append(stops, stop)
			close(done)
		})
		<-done
	}
	listen()
	listen()
	sidecars.Message("fieldprobe", "a", json.RawMessage(`{"n":1}`))
	sidecars.Message("fieldprobe", "b", json.RawMessage(`{"n":2}`))
	sidecars.Message("other", "a", json.RawMessage(`{"n":3}`))
	equal(t, messages, []string{`{"n":1}`, `{"n":1}`})
	sent := make(chan struct{})
	port.Send("a", map[string]any{"operation": "open"}, func(err error) {
		if err != nil {
			t.Error(err)
		}
		close(sent)
	})
	<-sent
	stops[0]()
	equal(t, len(messages), 2)
	sidecars.Message("fieldprobe", "a", json.RawMessage(`{"n":4}`))
	equal(t, len(messages), 3)
	stops[1]()
	<-queue
	<-queue
	<-queue
	equal(t, calls, []string{
		`listen {"id":"a","on":true,"sidecar":"fieldprobe"}`,
		`send {"body":{"operation":"open"},"cids":[],"sidecar":"fieldprobe","surface":"a"}`,
		`listen {"id":"a","on":false,"sidecar":"fieldprobe"}`,
	})
}

func recordCall(calls *[]string, name string, done chan struct{}) workbench.HostCall {
	return func(_ context.Context, argument json.RawMessage) (any, error) {
		*calls = append(*calls, name+" "+string(argument))
		done <- struct{}{}
		return nil, nil
	}
}

// A tab whose params name an owned session shows that session through its surface, which attaches to it; the sidecar keeps the owned
// session without a surface. A background open for such a tab started a second session on the surface of the tab, and the attach of
// the surface that became visible was then refused with "surface already holds a session".
func TestATabThatShowsAnOwnedSessionOpensNoBackgroundSession(t *testing.T) {
	h := newBackground()
	h.start = true
	owned := map[string]json.RawMessage{"session": json.RawMessage(`"owned-1"`)}
	h.tabs = []workbench.BackgroundTab{{ID: "shown", Plugin: "session", Active: true}, {ID: "member", Plugin: "session", Params: owned}}
	h.mounted["shown"] = true
	h.sync(t)
	h.sync(t)
	equal(t, h.opens("member"), 0)
	equal(t, h.sidecar.listensTo("member"), false)
	equal(t, h.decisions("member"), []string{"owned:absent"})

	// The tab is shown: its surface mounts and attaches to the owned session, and no background session ends.
	h.tabs[0].Active, h.tabs[1].Active = false, true
	h.mounted["member"] = true
	h.sync(t)
	equal(t, h.opens("member"), 0)
	equal(t, h.decisions("member"), []string{"owned:absent", "owned:mounted"})
	equal(t, len(h.reports), 0)
}

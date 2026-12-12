package workbench

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"math"
	"slices"
	"sort"
	"strings"
)

// OwnedSidecar is the port of the persistent sidecar of owned sessions.
type OwnedSidecar interface {
	// Request sends body for surface with the correlation identifier cid and answers with the body of its reply.
	Request(surface string, body any, cid string, answer func(body json.RawMessage, err error))
	// RequestMounted sends body for the surface of a mounted view through the view, with its source generation, and answers as Request does.
	RequestMounted(view MountedView, surface string, body any, cid string, answer func(body json.RawMessage, err error))
	// Sessions answers with the owned sessions that the service holds for the client, as a JSON array.
	Sessions(answer func(sessions json.RawMessage, err error))
}

// MountedView is the view that a surface has mounted: its source generation and the context that carries the view source.
type MountedView struct {
	Generation uint64
	Context    context.Context
}

// ShownTab is a restored tab whose params name a session: the session and the stored title of the tab.
type ShownTab struct {
	Session string
	Title   string
}

// OwnedPorts is what the owned sessions use. Every port and every answer runs in a step of the main thread.
type OwnedPorts struct {
	// Sidecar returns the name of the persistent sidecar of plugin, and whether the plugin declares sessions. The name is empty when the
	// plugin does not declare exactly one sidecar.
	Sidecar func(plugin string) (string, bool)
	// Sidecars returns the names of the persistent sidecars of the plugins that declare sessions.
	Sidecars func() []string
	// Port returns the port of the sidecar name.
	Port func(name string) OwnedSidecar
	// Plugin returns the plugin of a surface of the layout, or "" when no layout holds the surface.
	Plugin func(surface string) string
	// Mounted answers with the view that the host mounted on a surface, or false for a surface without a mounted view. For a surface whose
	// placement has not finished it answers when the view mounts or the placement finishes, and with an error when the surface closes first.
	Mounted func(surface string, answer func(view MountedView, mounted bool, err error))
	// Shown returns the sessions that the restored tabs name in their params, as tab identifier to the session and the stored title.
	Shown func() map[string]ShownTab
	// Random returns a new identifier for a creation or a correlation identifier.
	Random  func() string
	Emit    func(level, name string, fields map[string]any)
	Changed func()
	// Listen registers listener for each message of surface of the sidecar name, and answers with the function that stops it.
	Listen func(name, surface string, listener func(body json.RawMessage), answer func(stop func(), err error))
	// Fail shows an error of place with its text through the error display of the window.
	Fail func(place, text string)
	// Elsewhere tells whether surface is the service of another window, which owns its sessions while that window is open; the retain of
	// the host ends them once it closed. nil holds no such surface (docs/spec/persistent-services.md#owned-sessions).
	Elsewhere func(surface string) bool
}

// Size is the size of a session: the width and height of its card in points and the backing scale of the window. The sidecar converts
// it to its own units (docs/spec/persistent-services.md#owned-session-messages).
type Size struct {
	Width  float64 `json:"width"`
	Height float64 `json:"height"`
	Scale  float64 `json:"scale"`
}

// positive tells whether every member of the size is a positive number.
func (z Size) positive() bool { return z.Width > 0 && z.Height > 0 && z.Scale > 0 }

// body returns the size as the members of a request body.
func (z Size) body() map[string]any {
	return map[string]any{"width": z.Width, "height": z.Height, "scale": z.Scale}
}

// OwnedSession is an open owned session: its owner surface, the plugin that opened it, its size and the tab that shows it.
type OwnedSession struct {
	Session, Plugin, Owner string
	Size                   Size
	ShownBy                string
	// Program is the program state reported by the sidecar (idle, working or blocked), or "" while none is reported or the reported
	// state is null.
	Program string
	// Params are the decoded parameters of the open request, which the sidecar stores and lists; nil when the open named none.
	Params any
	// Input is the input that send and sendnow type after the paste, which the open declared or the default input.
	Input SessionInput
	// Deferred is true when the open held the session until its start, and Started is true once the process of the session was asked to start.
	Deferred, Started bool
	// screen holds the screen watches of the views of the owner (docs/spec/persistent-services.md#owned-session-messages).
	screen screenWatch
}

// SessionInput is the input of a session (docs/spec/plugins.md#owned-sessions): Steer is what core.session.send types after the paste,
// and SendNow what core.session.sendnow types, "" for a session whose open declared none.
type SessionInput struct {
	Steer, SendNow string
}

// defaultInput is the input of a session whose open declared none: send types Enter, and the session has no sendNow.
var defaultInput = SessionInput{Steer: "\r"}

// body returns the input as the open message and the status core.sessions state it.
func (i SessionInput) body() map[string]any {
	body := map[string]any{"steer": i.Steer}
	if i.SendNow != "" {
		body["sendNow"] = i.SendNow
	}
	return body
}

// inputOf reads an input {steer, sendNow?}, each a non-empty text and no other member, or answers false.
func inputOf(raw json.RawMessage) (SessionInput, bool) {
	var members map[string]json.RawMessage
	if err := json.Unmarshal(raw, &members); err != nil || members == nil {
		return SessionInput{}, false
	}
	text := func(name string) (string, bool) {
		var value string
		if err := json.Unmarshal(members[name], &value); err != nil || value == "" {
			return "", false
		}
		return value, true
	}
	var input SessionInput
	for name := range members {
		value, ok := text(name)
		switch {
		case !ok:
			return SessionInput{}, false
		case name == "steer":
			input.Steer = value
		case name == "sendNow":
			input.SendNow = value
		default:
			return SessionInput{}, false
		}
	}
	if input.Steer == "" {
		return SessionInput{}, false
	}
	return input, true
}

// sessionInput checks the input of core.session.open and returns it with whether the request gave it; the checks are those of
// checkInput in packages/workbench/owned-sessions.js, with the same text (docs/spec/plugins.md#owned-sessions).
func sessionInput(raw json.RawMessage) (SessionInput, bool, error) {
	if len(raw) == 0 {
		return defaultInput, false, nil
	}
	input, ok := inputOf(raw)
	if !ok {
		return SessionInput{}, false, errors.New("core.session.open input must be {steer, sendNow?} with non-empty texts")
	}
	return input, true, nil
}

// screenWatch is the screen watch state of a session: the listeners of the views that watch it, whether the sidecar holds the
// registration of its connection, whether a watch request has no reply yet, and the answers that wait for the next request.
type screenWatch struct {
	listeners  []*screenListener
	registered bool
	busy       bool
	waiters    []func(error)
}

// screenListener is the watch of one view: notify runs for each session.screen of the session, and ended once at the end of the session.
type screenListener struct {
	notify, ended func()
}

// OwnedSessions holds the owned sessions of a window (docs/spec/plugins.md#owned-sessions). A session is open from its open reply until
// its end, which the owner, the end of the owner surface or the restart ends (docs/spec/persistent-services.md#owned-sessions).
type OwnedSessions struct {
	ports    OwnedPorts
	sessions map[string]*OwnedSession
	// order lists the open sessions in the order that they opened.
	order []string
	// pending holds the size of each session whose resize request has no reply yet.
	pending map[string]Size
	// listens holds the listener of each owner surface that has an open session, while the window listens to the surface.
	listens map[string]*ownedListen
}

// ownedListen is the listener of an owner surface: its stop function, which is nil until the host answers the registration, and
// whether the owner has no session left, so that the stop runs when the registration is answered.
type ownedListen struct {
	stop    func()
	dropped bool
}

// NewOwnedSessions returns the owned sessions over ports.
func NewOwnedSessions(ports OwnedPorts) *OwnedSessions {
	return &OwnedSessions{ports: ports, sessions: map[string]*OwnedSession{}, pending: map[string]Size{}, listens: map[string]*ownedListen{}}
}

// sessionEnv checks the env of core.session.open and returns it as the open message sends it, or nil when the request gives none. A
// refusal names the variable and never its value (docs/spec/plugins.md#owned-sessions). The checks are those of checkEnv in
// packages/workbench/owned-sessions.js, in the same order and with the same texts.
func sessionEnv(raw json.RawMessage) (any, error) {
	if len(raw) == 0 {
		return nil, nil
	}
	var items []any
	if err := json.Unmarshal(raw, &items); err != nil || items == nil {
		return nil, errors.New("core.session.open env must be an array")
	}
	names := map[string]bool{}
	for index, item := range items {
		object, isObject := item.(map[string]any)
		name, named := object["name"].(string)
		if !isObject || !named || name == "" || strings.ContainsAny(name, "=\x00") {
			return nil, fmt.Errorf("core.session.open env[%d] name must be a non-empty text without = or NUL", index)
		}
		var unknown []string
		for key := range object {
			if key != "name" && key != "value" {
				unknown = append(unknown, key)
			}
		}
		if len(unknown) > 0 {
			sort.Strings(unknown)
			return nil, fmt.Errorf("core.session.open env[%d] has unknown member %s", index, unknown[0])
		}
		value, valued := object["value"].(string)
		if !valued {
			return nil, fmt.Errorf("core.session.open env %s value must be a string", name)
		}
		if strings.Contains(value, "\x00") {
			return nil, fmt.Errorf("core.session.open env %s value must not contain NUL", name)
		}
		if names[name] {
			return nil, fmt.Errorf("core.session.open env %s is given twice", name)
		}
		names[name] = true
	}
	return items, nil
}

// Open opens a session of plugin that owner owns, with the size, the parameters params, the secret environment env (nil when none),
// deferred, which holds the session until Start, and the input inputRaw (nil when none) that Send and SendNow type after the paste. It
// answers with the session identifier that the service allocated (docs/spec/persistent-services.md#owned-session-messages).
func (o *OwnedSessions) Open(owner, plugin string, params json.RawMessage, size Size, envRaw json.RawMessage, deferred bool, inputRaw json.RawMessage, answer func(session string, err error)) {
	env, err := sessionEnv(envRaw)
	if err != nil {
		answer("", err)
		return
	}
	input, given, err := sessionInput(inputRaw)
	if err != nil {
		answer("", err)
		return
	}
	name, declared := o.ports.Sidecar(plugin)
	if !declared {
		answer("", fmt.Errorf("plugin %s declares no sessions", plugin))
		return
	}
	if name == "" {
		answer("", fmt.Errorf("plugin %s must declare one sidecar for its sessions", plugin))
		return
	}
	if !size.positive() {
		answer("", errors.New("size width, height and scale must be positive numbers"))
		return
	}
	// default: an open without params sends null, the value of an absent parameter set, which the sidecar receives unchanged.
	if len(params) == 0 {
		params = json.RawMessage("null")
	}
	var decoded any
	if err := json.Unmarshal(params, &decoded); err != nil {
		answer("", fmt.Errorf("params of plugin %s are not JSON: %v", plugin, err))
		return
	}
	creation := o.ports.Random()
	body := map[string]any{"operation": "open", "session": map[string]any{"creation": creation}, "plugin": plugin, "size": size.body(), "params": params}
	// env, deferred and input are sent only when the request gives them.
	if env != nil {
		body["env"] = env
	}
	if deferred {
		body["deferred"] = true
	}
	if given {
		body["input"] = input.body()
	}
	o.request(o.ports.Port(name), owner, body, func(reply json.RawMessage, err error) {
		if err != nil {
			answer("", err)
			return
		}
		var answered struct {
			Session  string `json:"session"`
			Creation string `json:"creation"`
		}
		if err := ownedReplyOf(reply, &answered); err != nil {
			answer("", err)
			return
		}
		if answered.Session == "" || answered.Creation != creation {
			answer("", fmt.Errorf("the open reply of plugin %s names no session of creation %s", plugin, creation))
			return
		}
		o.add(&OwnedSession{Session: answered.Session, Plugin: plugin, Owner: owner, Size: size, Params: decoded, Input: input, Deferred: deferred, Started: !deferred})
		o.ports.Emit("info", "workbench.session.open", map[string]any{"session": answered.Session, "plugin": plugin, "owner": owner, "size": size.body()})
		o.ports.Changed()
		answer(answered.Session, nil)
	})
}

// CardFrame sizes each session that the tab tab shows to the frame of its card, card being the width and height of the card in points
// and the scale of the window. The request is sent with the tab as the caller, which may resize the session it shows
// (docs/spec/plugins.md#owned-sessions).
func (o *OwnedSessions) CardFrame(tab string, card Size, answer func(error)) {
	if !card.positive() {
		answer(errors.New("size width, height and scale must be positive numbers"))
		return
	}
	var targets []string
	for _, session := range o.order {
		if current := o.sessions[session]; current.ShownBy == tab && current.Size != card && o.pending[session] != card {
			targets = append(targets, session)
		}
	}
	var next func(index int)
	next = func(index int) {
		if index == len(targets) {
			answer(nil)
			return
		}
		o.Resize(tab, targets[index], card, func(err error) {
			if err != nil {
				answer(err)
				return
			}
			next(index + 1)
		})
	}
	next(0)
}

// Resize sets the size of session. While no tab shows the session, only its owner may resize it.
func (o *OwnedSessions) Resize(caller, session string, size Size, answer func(error)) {
	current, err := o.authorized(caller, session, false)
	if err != nil {
		answer(err)
		return
	}
	if !size.positive() {
		answer(errors.New("size width, height and scale must be positive numbers"))
		return
	}
	body := map[string]any{"operation": "resize", "session": session, "size": size.body()}
	o.pending[session] = size
	o.request(o.ports.Port(o.sidecarOf(current.Plugin)), current.Owner, body, func(reply json.RawMessage, err error) {
		delete(o.pending, session)
		if err == nil {
			err = ownedReplyError(reply)
		}
		if err != nil {
			answer(err)
			return
		}
		if latest := o.sessions[session]; latest != nil {
			latest.Size = size
		}
		answer(nil)
	})
}

// Input types text into session as given. Only its owner may call it (docs/spec/plugins.md#owned-sessions).
func (o *OwnedSessions) Input(caller, session, text string, answer func(error)) {
	current, err := o.ownedBy(caller, session)
	if err != nil {
		answer(err)
		return
	}
	o.named(current, map[string]any{"operation": "input", "session": session, "text": text}, answer)
}

// Send pastes text into session and then types the steer input of the session as a separate input. Only its owner may call it.
func (o *OwnedSessions) Send(caller, session, text string, answer func(error)) {
	o.pasteAndType("core.session.send", caller, session, text, false, answer)
}

// SendNow pastes text into session and then types the sendNow input that the open of the session declared as a separate input. A
// session without sendNow is refused before any request. Only its owner may call it.
func (o *OwnedSessions) SendNow(caller, session, text string, answer func(error)) {
	o.pasteAndType("core.session.sendnow", caller, session, text, true, answer)
}

// pasteAndType pastes text into session and then types its steer input, or its sendNow input when now is set. A text with CR or LF is
// refused before any request, so that the typed input is the only line end (docs/spec/plugins.md#owned-sessions).
func (o *OwnedSessions) pasteAndType(command, caller, session, text string, now bool, answer func(error)) {
	current, err := o.ownedBy(caller, session)
	if err != nil {
		answer(err)
		return
	}
	typed := current.Input.Steer
	if now {
		if current.Input.SendNow == "" {
			answer(fmt.Errorf("session %s declares no sendNow input", session))
			return
		}
		typed = current.Input.SendNow
	}
	if strings.ContainsAny(text, "\r\n") {
		answer(fmt.Errorf("%s text must not contain CR or LF", command))
		return
	}
	o.named(current, map[string]any{"operation": "paste", "session": session, "text": text}, func(err error) {
		if err != nil {
			answer(err)
			return
		}
		o.named(current, map[string]any{"operation": "input", "session": session, "text": typed}, answer)
	})
}

// Read answers the screen of session as the sidecar replies it, unchanged when the reply states no error, states the absolute
// line number from of its first row and holds one array of cells for each row of rows. With from and count, the
// raw members of core.session.read, it asks for those retained rows of the session; nil stands for an absent member. Only its owner
// may call it (docs/spec/plugins.md#owned-sessions).
func (o *OwnedSessions) Read(caller, session string, from, count json.RawMessage, answer func(json.RawMessage, error)) {
	current, err := o.ownedBy(caller, session)
	if err != nil {
		answer(nil, err)
		return
	}
	body := map[string]any{"operation": "read", "session": session}
	if from != nil || count != nil {
		if from == nil || count == nil {
			answer(nil, errors.New("core.session.read from and count are required together"))
			return
		}
		first, ok := integerOf(from)
		if !ok || first < 0 {
			answer(nil, errors.New("core.session.read from must be an integer of 0 or more"))
			return
		}
		rows, ok := integerOf(count)
		if !ok || rows < 1 || rows > 200 {
			answer(nil, errors.New("core.session.read count must be an integer from 1 to 200"))
			return
		}
		body["from"], body["count"] = first, rows
	}
	o.request(o.ports.Port(o.sidecarOf(current.Plugin)), current.Owner, body, func(reply json.RawMessage, err error) {
		if err == nil {
			err = ownedReplyError(reply)
		}
		if err == nil && from == nil {
			err = screenReplyError(reply)
		}
		if err != nil {
			answer(nil, err)
			return
		}
		answer(reply, nil)
	})
}

// screenReplyError refuses a screen reply of the sidecar whose from, the absolute line number of its first row, is absent or not an
// integer of 0 or more, or whose cells do not hold one array of cells for each row of rows, with the text of the page.
func screenReplyError(reply json.RawMessage) error {
	var screen struct {
		From  json.RawMessage `json:"from"`
		Rows  json.RawMessage `json:"rows"`
		Cells json.RawMessage `json:"cells"`
	}
	if err := json.Unmarshal(reply, &screen); err != nil {
		return fmt.Errorf("the reply of a sidecar: %w", err)
	}
	if first, ok := integerOf(screen.From); screen.From == nil || !ok || first < 0 {
		return errors.New("core.session.read: the sidecar reply from must be an integer of 0 or more")
	}
	var rows []json.RawMessage
	var cells []json.RawMessage
	cellsError := errors.New("core.session.read: the sidecar reply cells must hold an array of cells for each row of rows")
	if json.Unmarshal(screen.Rows, &rows) != nil || json.Unmarshal(screen.Cells, &cells) != nil || rows == nil || cells == nil ||
		len(cells) != len(rows) {
		return cellsError
	}
	for _, row := range cells {
		var line []json.RawMessage
		if json.Unmarshal(row, &line) != nil || line == nil {
			return cellsError
		}
	}
	return nil
}

// integerOf reads raw as a JSON number that is a safe integer, as Number.isSafeInteger of the page judges it; any other value is
// refused.
func integerOf(raw json.RawMessage) (int64, bool) {
	var decoded any
	if err := json.Unmarshal(raw, &decoded); err != nil {
		return 0, false
	}
	value, ok := decoded.(float64)
	if !ok || value != math.Trunc(value) || math.Abs(value) > 1<<53-1 {
		return 0, false
	}
	return int64(value), true
}

// ownedBy returns the open session of session when caller is its owner; any other caller is refused before a sidecar request.
func (o *OwnedSessions) ownedBy(caller, session string) (*OwnedSession, error) {
	current := o.sessions[session]
	if current == nil {
		return nil, fmt.Errorf("session %s is not open", session)
	}
	if caller != current.Owner {
		return nil, fmt.Errorf("session %s is owned by %s", session, current.Owner)
	}
	return current, nil
}

// named sends body to the owner of current and answers with its failure. The reply must name the session of current, and a reply that
// states an error fails with that error.
func (o *OwnedSessions) named(current *OwnedSession, body map[string]any, answer func(error)) {
	o.request(o.ports.Port(o.sidecarOf(current.Plugin)), current.Owner, body, func(reply json.RawMessage, err error) {
		var named struct {
			Session string `json:"session"`
		}
		if err == nil {
			err = ownedReplyOf(reply, &named)
		}
		if err == nil && named.Session != current.Session {
			err = fmt.Errorf("the sidecar reply names no session %s", current.Session)
		}
		answer(err)
	})
}

// Start asks the sidecar to start the process of session, which its owner opened deferred. Only the owner may start it, and once: a second
// start, or a start of a session that was not opened deferred, is refused before any request (docs/spec/plugins.md#owned-sessions).
func (o *OwnedSessions) Start(caller, session string, answer func(error)) {
	current, err := o.authorized(caller, session, true)
	if err != nil {
		answer(err)
		return
	}
	if !current.Deferred {
		answer(errors.New("session is not deferred"))
		return
	}
	if current.Started {
		answer(errors.New("session already started"))
		return
	}
	// The start is marked before its request, so a second start while this one waits is refused as already started.
	current.Started = true
	o.named(current, map[string]any{"operation": "start", "session": session}, func(err error) {
		if err != nil {
			current.Started = false
		}
		answer(err)
	})
}

// sessionSecret is an item of core.session.secrets: the variable Name of the session environment and the secret setting Plugin.Key whose
// stored value it takes, or, when Account is not empty, the key of the account Account of a custom provider of Plugin
// (docs/spec/plugins.md#custom-providers).
type sessionSecret struct {
	Name, Plugin, Key, Account string
}

// sessionSecrets checks the secrets of core.session.secrets before any request: a non-empty array of {name, plugin, key}, each name a
// variable name of the session environment that no earlier item gives, and plugin and key non-empty texts. A refusal names the variable
// and never a value. The checks are those of checkSecrets in packages/workbench/owned-sessions.js, in the same order and with the same
// texts (docs/spec/plugins.md#owned-sessions).
func sessionSecrets(raw json.RawMessage) ([]sessionSecret, error) {
	var items []any
	if len(raw) == 0 || json.Unmarshal(raw, &items) != nil || len(items) == 0 {
		return nil, errors.New("core.session.secrets secrets must be a non-empty array of {name, plugin, key}")
	}
	secrets := make([]sessionSecret, 0, len(items))
	names := map[string]bool{}
	for index, item := range items {
		object, isObject := item.(map[string]any)
		name, named := object["name"].(string)
		if !isObject || !named || name == "" || strings.ContainsAny(name, "=\x00") {
			return nil, fmt.Errorf("core.session.secrets secrets[%d] name must be a non-empty text without = or NUL", index)
		}
		var unknown []string
		for key := range object {
			if key != "name" && key != "plugin" && key != "key" && key != "account" {
				unknown = append(unknown, key)
			}
		}
		if len(unknown) > 0 {
			sort.Strings(unknown)
			return nil, fmt.Errorf("core.session.secrets secrets[%d] has unknown member %s", index, unknown[0])
		}
		// An item names a secret setting by key or the key of an account of a custom provider by account, never both
		// (docs/spec/plugins.md#owned-sessions).
		_, keyed := object["key"]
		_, accounted := object["account"]
		if keyed == accounted {
			return nil, fmt.Errorf("core.session.secrets secrets[%d] must name a key or an account", index)
		}
		plugin, _ := object["plugin"].(string)   // silent: a plugin that is not a text is the empty text, which the next check refuses.
		key, _ := object["key"].(string)         // silent: a key that is not a text is the empty text, which the next check refuses.
		account, _ := object["account"].(string) // silent: an account that is not a text is the empty text, which the next check refuses.
		if accounted && (plugin == "" || account == "") {
			return nil, fmt.Errorf("core.session.secrets secrets[%d] plugin and account must be non-empty texts", index)
		}
		if keyed && (plugin == "" || key == "") {
			return nil, fmt.Errorf("core.session.secrets secrets[%d] plugin and key must be non-empty texts", index)
		}
		if names[name] {
			return nil, fmt.Errorf("core.session.secrets secret %s is given twice", name)
		}
		names[name] = true
		secrets = append(secrets, sessionSecret{Name: name, Plugin: plugin, Key: key, Account: account})
	}
	return secrets, nil
}

// unstarted returns the open session of session while it may still take variables: opened deferred and not started.
func (o *OwnedSessions) unstarted(session string) (*OwnedSession, error) {
	current := o.sessions[session]
	if current == nil {
		return nil, fmt.Errorf("session %s is not open", session)
	}
	if !current.Deferred {
		return nil, fmt.Errorf("session %s is not deferred", session)
	}
	if current.Started {
		return nil, fmt.Errorf("session %s has started", session)
	}
	return current, nil
}

// addEnv sends env, the variables that core.session.secrets read, to the sidecar of session in one env message under its owner, whatever
// surface asked (docs/spec/persistent-services.md#owned-session-messages). The session is judged again, because the reads waited for the
// keychain: a start or an end during the reads sends nothing.
func (o *OwnedSessions) addEnv(session string, env []map[string]string, answer func(error)) {
	current, err := o.unstarted(session)
	if err != nil {
		answer(err)
		return
	}
	o.named(current, map[string]any{"operation": "env", "session": session, "env": env}, answer)
}

// End ends session. Only its owner may end it.
func (o *OwnedSessions) End(caller, session string, answer func(error)) {
	current, err := o.authorized(caller, session, true)
	if err != nil {
		answer(err)
		return
	}
	body := map[string]any{"operation": "end", "session": session}
	o.request(o.ports.Port(o.sidecarOf(current.Plugin)), current.Owner, body, func(reply json.RawMessage, err error) {
		if err == nil {
			err = ownedReplyError(reply)
		}
		if err != nil {
			answer(err)
			return
		}
		o.finish(session, "ended")
		answer(nil)
	})
}

// Show makes tab show session, which takes the tab that shows it. The tab that showed the session before no longer shows it.
// Show makes tab show session. When the size of the card of tab is known, the session takes it at once; a card whose size is not known
// yet sends no size, and its first frame sends it (docs/spec/plugins.md#owned-sessions).
func (o *OwnedSessions) Show(tab, session string, card Size, answer func(error)) {
	current := o.sessions[session]
	if current == nil {
		answer(fmt.Errorf("session %s is not open", session))
		return
	}
	current.ShownBy = tab
	o.ports.Changed()
	if !card.positive() {
		answer(nil)
		return
	}
	o.CardFrame(tab, card, answer)
}

// ShownTabs returns the tabs that show an open session, each once, in the order of the sessions.
func (o *OwnedSessions) ShownTabs() []string {
	var tabs []string
	for _, session := range o.order {
		if tab := o.sessions[session].ShownBy; tab != "" && !slices.Contains(tabs, tab) {
			tabs = append(tabs, tab)
		}
	}
	return tabs
}

// IsOpen tells whether session is open.
func (o *OwnedSessions) IsOpen(session string) bool {
	return o.sessions[session] != nil
}

// Status returns each open session as {session, plugin, owner, shownBy, program, params, input}, where shownBy is the tab that shows it
// or nil, params are the parameters of its open and input is its input (docs/spec/plugins.md#owned-sessions).
func (o *OwnedSessions) Status() []map[string]any {
	list := []map[string]any{}
	for _, id := range o.order {
		current := o.sessions[id]
		var shown any
		if current.ShownBy != "" {
			shown = current.ShownBy
		}
		var program any
		if current.Program != "" {
			program = map[string]any{"state": current.Program}
		}
		list = append(list, map[string]any{"session": current.Session, "plugin": current.Plugin, "owner": current.Owner, "shownBy": shown, "program": program, "params": current.Params, "input": current.Input.body()})
	}
	return list
}

// Retire ends the sessions whose owner surface is not live with the reason owner-closed, and it clears the tab of each session that
// a tab which is not live shows. It runs after the retain that closed the sessions of surfaces no layout holds.
func (o *OwnedSessions) Retire(live func(surface string) bool) {
	for _, id := range append([]string(nil), o.order...) {
		if current := o.sessions[id]; current != nil && !live(current.Owner) {
			o.finish(id, "owner-closed")
		}
	}
	for _, current := range o.sessions {
		if current.ShownBy != "" && !live(current.ShownBy) {
			current.ShownBy = ""
		}
	}
	// A listener stays while its owner surface is live, so that a repeated session.ended of it is refused and logged; a dead owner has none.
	for owner := range o.listens {
		if !live(owner) {
			o.unlisten(owner)
		}
	}
	o.ports.Changed()
}

// Adopt takes the sessions that the persistent services hold after a restart: a session whose owner surface is live is adopted, a session
// of the service of another window is left to that window, and each other session is ended with the reason owner-absent. It answers when every service answered (docs/spec/persistent-services.md#owned-sessions).
func (o *OwnedSessions) Adopt(live func(surface string) bool, answer func(error)) {
	names := o.ports.Sidecars()
	var next func(index int)
	next = func(index int) {
		if index == len(names) {
			o.showRestored(live)
			answer(nil)
			return
		}
		port := o.ports.Port(names[index])
		port.Sessions(func(list json.RawMessage, err error) {
			if err != nil {
				answer(err)
				return
			}
			var listed []ownedEntry
			if err := json.Unmarshal(list, &listed); err != nil {
				answer(fmt.Errorf("sessions of %s: %w", names[index], err))
				return
			}
			if err := checkRestoredFlags(listed); err != nil {
				answer(err)
				return
			}
			o.endAbsent(names[index], port, listed, 0, func(err error) {
				if err != nil {
					answer(err)
					return
				}
				next(index + 1)
			}, live)
		})
	}
	next(0)
}

// request sends body for the owner surface with a new correlation identifier. A surface that a view mounts sends through the view with its
// source generation, and any other surface through the window; a surface whose view may still mount waits for its mount
// (docs/spec/persistent-services.md#owned-session-messages).
func (o *OwnedSessions) request(port OwnedSidecar, owner string, body any, answer func(json.RawMessage, error)) {
	cid := o.ports.Random()
	o.ports.Mounted(owner, func(view MountedView, mounted bool, err error) {
		switch {
		case err != nil:
			answer(nil, err)
		case mounted:
			port.RequestMounted(view, owner, body, cid, answer)
		default:
			port.Request(owner, body, cid, answer)
		}
	})
}

// showRestored makes each restored tab that is live show the open session that its params name, and states the error of each such
// tab of a plugin that declares sessions whose session did not return, such as a session of a service that ended
// (docs/spec/plugins.md#owned-sessions). The tabs are judged in the order of their identifiers.
func (o *OwnedSessions) showRestored(live func(surface string) bool) {
	shown := o.ports.Shown()
	tabs := make([]string, 0, len(shown))
	for tab := range shown {
		tabs = append(tabs, tab)
	}
	sort.Strings(tabs)
	changed := false
	for _, tab := range tabs {
		session := shown[tab].Session
		if !live(tab) {
			continue
		}
		current := o.sessions[session]
		if current == nil {
			if _, declares := o.ports.Sidecar(o.ports.Plugin(tab)); declares {
				o.ports.Fail("restored tab "+tab, fmt.Sprintf("the session %s of tab %q ended before the restart", session, shown[tab].Title))
			}
			continue
		}
		current.ShownBy = tab
		changed = true
	}
	if changed {
		o.ports.Changed()
	}
}

// ownedEntry is an entry of the sessions answer of a sidecar; the host checked its members (docs/spec/persistent-services.md#owned-sessions).
type ownedEntry struct {
	Session string `json:"session"`
	Surface string `json:"surface"`
	Size    Size   `json:"size"`
	Plugin  string `json:"plugin"`
	// Program is the last program state that the program of the session reported, or nil while it reported none.
	Program *string `json:"program"`
	// Params are the parameters of the open request that the sidecar stored with the session; the host refused an entry without them.
	Params any `json:"params"`
	// Deferred and Started are the flags of the entry, which the host refuses unless they are booleans.
	Deferred any `json:"deferred"`
	Started  any `json:"started"`
	// Input is the input of the session, which the service lists for a session whose open declared it; nil when the entry has none.
	Input json.RawMessage `json:"input"`
}

// input returns the input of the entry. The checkRestoredFlags check refused an entry whose input is not {steer, sendNow?}.
func (e ownedEntry) input() SessionInput {
	// default: the service lists input only for a session whose open declared it, so an entry without it has the default input.
	if len(e.Input) == 0 {
		return defaultInput
	}
	// silent: checkRestoredFlags refused every listed input that inputOf does not read.
	input, _ := inputOf(e.Input)
	return input
}

// checkRestoredFlags refuses the first entry whose deferred or started flag is not a boolean, before any entry is adopted or ended, as the
// sessions answer is checked as a whole (docs/spec/persistent-services.md#owned-sessions).
func checkRestoredFlags(listed []ownedEntry) error {
	for _, item := range listed {
		if _, ok := item.Deferred.(bool); !ok {
			return errors.New("invalid message: sessions deferred is not a boolean")
		}
		if _, ok := item.Started.(bool); !ok {
			return errors.New("invalid message: sessions started is not a boolean")
		}
		if _, ok := inputOf(item.Input); len(item.Input) > 0 && !ok {
			return errors.New("invalid message: sessions input is not {steer, sendNow?} with non-empty texts")
		}
	}
	return nil
}

// endAbsent adopts or ends listed[index:] of the sidecar name in order and answers when all of them are done. An entry whose opening plugin
// is not loaded or declares no sessions of the sidecar ends with reason plugin-absent, an entry whose owner surface is not live ends with
// reason owner-absent, and every other entry is adopted as a session of its opening plugin. An entry whose owner is the service of another
// window is neither adopted nor ended.
func (o *OwnedSessions) endAbsent(name string, port OwnedSidecar, listed []ownedEntry, index int, answer func(error), live func(surface string) bool) {
	if index == len(listed) {
		o.ports.Changed()
		answer(nil)
		return
	}
	item := listed[index]
	if o.ports.Elsewhere != nil && o.ports.Elsewhere(item.Surface) {
		o.endAbsent(name, port, listed, index+1, answer, live)
		return
	}
	sidecar, declared := o.ports.Sidecar(item.Plugin)
	reason := "owner-absent"
	if !declared || sidecar != name {
		reason = "plugin-absent"
	} else if live(item.Surface) {
		// A held session that its open deferred keeps the held state until its start; a started session refuses another start.
		adopted := &OwnedSession{Session: item.Session, Plugin: item.Plugin, Owner: item.Surface, Size: item.Size, Params: item.Params, Input: item.input(),
			Deferred: item.Deferred.(bool), Started: item.Started.(bool)}
		// A program reports its state only when it changes, so the adopted session takes the state that the sidecar kept.
		if item.Program != nil {
			adopted.Program = *item.Program
		}
		o.add(adopted)
		o.endAbsent(name, port, listed, index+1, answer, live)
		return
	}
	body := map[string]any{"operation": "end", "session": item.Session}
	o.request(port, item.Surface, body, func(reply json.RawMessage, err error) {
		if err == nil {
			err = ownedReplyError(reply)
		}
		if err != nil {
			answer(err)
			return
		}
		o.ports.Emit("info", "workbench.session.end", map[string]any{"session": item.Session, "reason": reason})
		o.endAbsent(name, port, listed, index+1, answer, live)
	})
}

// authorized returns the open session of session when caller may act on it: its owner always may, and another surface only while a tab
// shows the session, unless ownerOnly is set, which allows the owner alone.
func (o *OwnedSessions) authorized(caller, session string, ownerOnly bool) (*OwnedSession, error) {
	current := o.sessions[session]
	if current == nil {
		return nil, fmt.Errorf("session %s is not open", session)
	}
	if caller == current.Owner || (!ownerOnly && current.ShownBy != "") {
		return current, nil
	}
	return nil, fmt.Errorf("surface %s does not own session %s", caller, session)
}

// sidecarOf returns the sidecar name of plugin for a request of an open session.
func (o *OwnedSessions) sidecarOf(plugin string) string {
	// silent: the port returns the empty name for a plugin without exactly one sidecar, and an open session always names its sidecar.
	name, _ := o.ports.Sidecar(plugin)
	return name
}

func (o *OwnedSessions) add(session *OwnedSession) {
	o.sessions[session.Session] = session
	o.order = append(o.order, session.Session)
	o.listen(session.Owner, session.Plugin)
}

// listen registers the window for the messages of owner, when no session of owner was listened to yet, so that the session.ended event
// of the owner reaches SurfaceMessage (docs/spec/persistent-services.md#owned-sessions).
func (o *OwnedSessions) listen(owner, plugin string) {
	if o.listens[owner] != nil {
		return
	}
	// silent: only a plugin that declares sessions gets an owned session, and the port names the sidecar of such a plugin.
	name, _ := o.ports.Sidecar(plugin)
	listen := &ownedListen{}
	o.listens[owner] = listen
	o.ports.Listen(name, owner, func(body json.RawMessage) {
		// A listener of a surface that no session holds any more receives no message.
		if o.listens[owner] == listen {
			o.SurfaceMessage(owner, body)
		}
	}, func(stop func(), err error) {
		if err != nil {
			if o.listens[owner] == listen {
				delete(o.listens, owner)
			}
			o.ports.Fail("core.session.ended", fmt.Sprintf("listen %s: %s", owner, err))
			return
		}
		listen.stop = stop
		if listen.dropped {
			stop()
		}
	})
}

// unlisten removes the listener of owner, which has no open session left. A registration that the host has not answered stops when it is answered.
func (o *OwnedSessions) unlisten(owner string) {
	listen := o.listens[owner]
	if listen == nil {
		return
	}
	delete(o.listens, owner)
	listen.dropped = true
	if listen.stop != nil {
		listen.stop()
	}
}

// SurfaceMessage handles a message of the owner surface. A body whose event is session.ended ends the session it names with reason
// ended; any other body is a reply or an event of the plugin and is not a session end (docs/spec/persistent-services.md#owned-sessions).
func (o *OwnedSessions) SurfaceMessage(owner string, body json.RawMessage) {
	var members map[string]json.RawMessage
	if err := json.Unmarshal(body, &members); err != nil {
		return // A body that is not an object is not a session.ended event.
	}
	var event string
	if err := json.Unmarshal(members["event"], &event); err != nil {
		return
	}
	if event == "session.program" {
		o.program(owner, members)
		return
	}
	if event == "session.screen" {
		o.screen(owner, members)
		return
	}
	if event == "connection" {
		var connected bool
		// silent: a connection notice without a boolean connected is no reconnection.
		if json.Unmarshal(members["connected"], &connected) == nil && connected {
			o.rewatch(owner)
		}
		return
	}
	if event != "session.ended" {
		return
	}
	var session string
	if err := json.Unmarshal(members["session"], &session); err != nil || session == "" {
		o.ports.Fail("core.session.ended", "invalid session.ended body: session")
		return
	}
	var reason string
	if err := json.Unmarshal(members["reason"], &reason); err != nil || reason != "ended" {
		o.ports.Fail("core.session.ended", "invalid session.ended body: reason")
		return
	}
	entry := o.sessions[session]
	if entry == nil {
		o.ports.Fail("core.session.ended "+session, fmt.Sprintf("session %s is not open", session))
		return
	}
	if entry.Owner != owner {
		o.ports.Fail("core.session.ended "+session, fmt.Sprintf("surface %s does not own session %s", owner, session))
		return
	}
	o.finish(session, "ended")
}

// program sets the program state of the session that the event session.program of owner names. An invalid, unknown or foreign event is
// failed and changes nothing (docs/spec/plugins.md#owned-sessions).
func (o *OwnedSessions) program(owner string, members map[string]json.RawMessage) {
	var session string
	if err := json.Unmarshal(members["session"], &session); err != nil || session == "" {
		o.ports.Fail("core.session.program", "invalid session.program body: session")
		return
	}
	// The state null is the value of records without a state (docs/spec/terminal-state.md#program-state-value), which the empty
	// state of a session stands for.
	var state *string
	if err := json.Unmarshal(members["state"], &state); err != nil || (state != nil && !slices.Contains([]string{"idle", "working", "blocked"}, *state)) {
		o.ports.Fail("core.session.program", "invalid session.program body: state")
		return
	}
	entry := o.sessions[session]
	if entry == nil {
		o.ports.Fail("core.session.program "+session, fmt.Sprintf("session %s is not open", session))
		return
	}
	if entry.Owner != owner {
		o.ports.Fail("core.session.program "+session, fmt.Sprintf("surface %s does not own session %s", owner, session))
		return
	}
	// A report of the state that the session already has changes nothing and publishes nothing. The event carries the state as a text,
	// or nil for the state null (docs/spec/plugins.md#owned-sessions).
	value, published := "", any(nil)
	if state != nil {
		value, published = *state, *state
	}
	if entry.Program == value {
		return
	}
	entry.Program = value
	o.ports.Emit("info", "workbench.session.program", map[string]any{"session": session, "state": published})
	o.ports.Changed()
}

// WatchScreen starts a screen watch of a view of caller on session: notify runs for each session.screen of the session, and ended once
// at its end. answer receives the stop function after the sidecar holds the registration; a session that the window does not hold, a
// session of another owner and an error reply of the sidecar fail it, and the watch is then not held. The stop function ends the watch
// and calls done, which may be nil, when the release that it sends is answered (docs/spec/plugins.md#owned-sessions).
func (o *OwnedSessions) WatchScreen(caller, session string, notify, ended func(), answer func(stop func(done func()), err error)) {
	entry, err := o.ownedBy(caller, session)
	if err != nil {
		answer(nil, err)
		return
	}
	listener := &screenListener{notify: notify, ended: ended}
	entry.screen.listeners = append(entry.screen.listeners, listener)
	o.syncScreen(entry, func(err error) {
		if err == nil && o.sessions[session] != entry {
			err = fmt.Errorf("session %s is not open", session)
		}
		if err != nil {
			entry.screen.listeners = slices.DeleteFunc(entry.screen.listeners, func(held *screenListener) bool { return held == listener })
			answer(nil, err)
			return
		}
		answer(func(done func()) {
			held := len(entry.screen.listeners)
			entry.screen.listeners = slices.DeleteFunc(entry.screen.listeners, func(held *screenListener) bool { return held == listener })
			if len(entry.screen.listeners) == held {
				if done != nil {
					done()
				}
				return
			}
			o.syncScreen(entry, func(err error) {
				if err != nil {
					o.ports.Fail("runtime.session.watch "+session, err.Error())
				}
				if done != nil {
					done()
				}
			})
		}, nil)
	})
}

// syncScreen brings the registration of the screen notifications of the session at the sidecar to whether a view watches it: one watch
// request at a time, and none when the registration already is as wanted or the session ended. answer runs when the registration is
// as it was wanted when the request started, with the error of the sidecar reply.
func (o *OwnedSessions) syncScreen(entry *OwnedSession, answer func(error)) {
	entry.screen.waiters = append(entry.screen.waiters, answer)
	if !entry.screen.busy {
		o.runScreen(entry)
	}
}

// runScreen sends the watch request that the waiting answers need, and runs again for the answers that arrived while it waited.
func (o *OwnedSessions) runScreen(entry *OwnedSession) {
	waiters := entry.screen.waiters
	entry.screen.waiters = nil
	enabled := len(entry.screen.listeners) > 0
	if o.sessions[entry.Session] != entry || entry.screen.registered == enabled {
		for _, waiter := range waiters {
			waiter(nil)
		}
		return
	}
	entry.screen.busy = true
	body := map[string]any{"operation": "watch", "session": entry.Session, "enabled": enabled}
	o.request(o.ports.Port(o.sidecarOf(entry.Plugin)), entry.Owner, body, func(reply json.RawMessage, err error) {
		var watched struct {
			Session  string `json:"session"`
			Watching *bool  `json:"watching"`
		}
		if err == nil {
			err = ownedReplyOf(reply, &watched)
		}
		if err == nil && watched.Session != entry.Session {
			err = fmt.Errorf("the sidecar reply names no session %s", entry.Session)
		}
		if err == nil && (watched.Watching == nil || *watched.Watching != enabled) {
			err = fmt.Errorf("the sidecar reply names another watching for session %s", entry.Session)
		}
		if err != nil {
			err = fmt.Errorf("runtime.session.watch: %w", err)
		} else {
			entry.screen.registered = enabled
		}
		entry.screen.busy = false
		for _, waiter := range waiters {
			waiter(err)
		}
		if len(entry.screen.waiters) > 0 {
			o.runScreen(entry)
		}
	})
}

// rewatch registers again each watched session of owner after the connection notice of its sidecar: the new connection holds no
// registration (docs/spec/persistent-services.md#owned-session-messages).
func (o *OwnedSessions) rewatch(owner string) {
	for _, id := range o.order {
		entry := o.sessions[id]
		if entry == nil || entry.Owner != owner {
			continue
		}
		entry.screen.registered = false
		if len(entry.screen.listeners) == 0 {
			continue
		}
		o.syncScreen(entry, func(err error) {
			if err != nil {
				o.ports.Fail("runtime.session.watch "+entry.Session, err.Error())
			}
		})
	}
}

// screen notifies the watches of the session that the event session.screen of owner names. An invalid, unknown or foreign event is
// failed and notifies nothing (docs/spec/persistent-services.md#owned-session-messages).
func (o *OwnedSessions) screen(owner string, members map[string]json.RawMessage) {
	var session string
	if err := json.Unmarshal(members["session"], &session); err != nil || session == "" {
		o.ports.Fail("core.session.screen", "invalid session.screen body: session")
		return
	}
	entry := o.sessions[session]
	if entry == nil {
		o.ports.Fail("core.session.screen "+session, fmt.Sprintf("session %s is not open", session))
		return
	}
	if entry.Owner != owner {
		o.ports.Fail("core.session.screen "+session, fmt.Sprintf("surface %s does not own session %s", owner, session))
		return
	}
	for _, listener := range slices.Clone(entry.screen.listeners) {
		listener.notify()
	}
}

// finish removes session from the open sessions and records its end with reason. Its screen watches end without a watch request.
func (o *OwnedSessions) finish(session, reason string) {
	entry := o.sessions[session]
	if entry == nil {
		return
	}
	delete(o.sessions, session)
	listeners := entry.screen.listeners
	entry.screen.listeners = nil
	for _, listener := range listeners {
		listener.ended()
	}
	for index, id := range o.order {
		if id == session {
			o.order = append(o.order[:index:index], o.order[index+1:]...)
			break
		}
	}
	o.ports.Emit("info", "workbench.session.end", map[string]any{"session": session, "reason": reason})
	o.ports.Changed()
}

// ownedReplyError returns the failure that a reply body states in its member error, or nil.
func ownedReplyError(reply json.RawMessage) error {
	var failed struct {
		Error  json.RawMessage `json:"error"`
		Rule   string          `json:"rule"`
		Reason string          `json:"reason"`
	}
	if err := json.Unmarshal(reply, &failed); err != nil {
		return fmt.Errorf("the reply of a sidecar: %w", err)
	}
	if len(failed.Error) == 0 || string(failed.Error) == "null" {
		return nil
	}
	var text string
	if err := json.Unmarshal(failed.Error, &text); err != nil {
		return errors.New(string(failed.Error))
	}
	// A refusal that states its rule and reason, as the input guard of the sidecar does, keeps them in the text of the failure.
	for _, part := range []string{failed.Rule, failed.Reason} {
		if part != "" {
			text += ": " + part
		}
	}
	return errors.New(text)
}

// ownedReplyOf decodes the reply body into value and returns its failure when the body states one.
func ownedReplyOf(reply json.RawMessage, value any) error {
	if err := ownedReplyError(reply); err != nil {
		return err
	}
	if err := json.Unmarshal(reply, value); err != nil {
		return fmt.Errorf("the reply of a sidecar: %w", err)
	}
	return nil
}

// ownedHostSidecar is the port of a sidecar over the host calls of the window.
type ownedHostSidecar struct {
	sidecars *HostSidecars
	name     string
}

// OwnedPort returns the owned-session port of the sidecar name.
func (s *HostSidecars) OwnedPort(name string) OwnedSidecar { return ownedHostSidecar{s, name} }

// RequestMounted implements OwnedSidecar: it sends body through the mounted view with its source generation.
func (p ownedHostSidecar) RequestMounted(view MountedView, surface string, body any, cid string, answer func(json.RawMessage, error)) {
	p.sidecars.calls.withContext(view.Context).CallInOrder("sidecar "+p.name, "viewSidecarSend", map[string]any{"source": surface, "generation": view.Generation, "sidecar": p.name, "surface": surface, "body": body, "cids": []string{cid}, "answer": true},
		func(result any, err error) {
			if err != nil {
				p.sidecars.report(fmt.Sprintf("sidecar %s: request failed: %s", p.name, err))
				answer(nil, err)
				return
			}
			reply, merr := json.Marshal(result)
			if merr != nil {
				answer(nil, merr)
				return
			}
			answer(reply, nil)
		})
}

// Request implements OwnedSidecar: it sends body with the correlation identifier cid and answers with the body of the reply.
func (p ownedHostSidecar) Request(surface string, body any, cid string, answer func(json.RawMessage, error)) {
	p.sidecars.calls.CallInOrder("sidecar "+p.name, "sidecarSend", map[string]any{"sidecar": p.name, "surface": surface, "body": body, "cids": []string{cid}, "answer": true},
		func(result any, err error) {
			if err != nil {
				p.sidecars.report(fmt.Sprintf("sidecar %s: request failed: %s", p.name, err))
				answer(nil, err)
				return
			}
			reply, merr := json.Marshal(result)
			if merr != nil {
				answer(nil, merr)
				return
			}
			answer(reply, nil)
		})
}

// Sessions implements OwnedSidecar.
func (p ownedHostSidecar) Sessions(answer func(json.RawMessage, error)) {
	p.sidecars.calls.CallInOrder("sidecar "+p.name, "sidecarSessions", map[string]any{"sidecar": p.name}, func(result any, err error) {
		if err != nil {
			answer(nil, err)
			return
		}
		var listed struct {
			Sessions json.RawMessage `json:"sessions"`
		}
		raw, merr := json.Marshal(result)
		if merr == nil {
			merr = json.Unmarshal(raw, &listed)
		}
		if merr != nil {
			answer(nil, merr)
			return
		}
		answer(listed.Sessions, nil)
	})
}

package workbench

import (
	"encoding/json"
	"errors"
	"fmt"
	"math"
	"regexp"
	"slices"
	"sort"
	"strings"
	"sync"
	"time"

	"github.com/egoist/mygo/ui"
	host "github.com/soksak-app/core/packages/host/go/src"
)

// Command is the handler of a declared command. params is the JSON of its parameters, which is empty when it has none.
type Command func(params json.RawMessage) (any, error)

// LaterSurfaceCommand is the handler of a command that answers in a later step and runs on the surface of its caller: surface
// is the surface member of the request, which a command that names no tab of its own takes as its tab
// (docs/spec/agent-roles.md#change-of-a-running-agent).
type LaterSurfaceCommand func(params json.RawMessage, surface string, answer func(any, error))

// LaterCommand is the handler of a declared command whose answer depends on a host call, which answers in a later step of the
// main thread, so a step cannot wait for it. params is as for Command, and the handler calls answer once.
type LaterCommand func(params json.RawMessage, answer func(value any, err error))

// Status reads the current value of a declared status.
type Status func() any

// SurfaceStatus reads a status of the surface of its request, which a status of a tab takes as its tab
// (docs/spec/agent-roles.md#tab-role-state).
type SurfaceStatus func(surface string) any

// The codes of the failures of a request (docs/spec/exposure.md#errors).
const (
	Failed        = -32000
	UnknownMethod = -32601
	InvalidParams = -32602
	UnknownName   = 1001
	Unregistered  = 1002
	Gone          = 1003
	Inert         = 1010
)

// inertRefusal refuses an action on an element that an open dialog makes inert (docs/spec/exposure.md).
func inertRefusal(name string) *Refusal {
	return Refuse(Inert, "element %s is behind the open dialog and takes no action", name)
}

// Refusal is the failure of a request with its code. A command returns one to choose the code of its failure; any other error of
// a command answers with the code Failed.
type Refusal struct {
	Code    int    `json:"code"`
	Message string `json:"message"`
}

func (r *Refusal) Error() string { return r.Message }

// Refuse returns the refusal with code and the formatted message.
func Refuse(code int, format string, values ...any) *Refusal {
	return &Refusal{Code: code, Message: fmt.Sprintf(format, values...)}
}

// Elements are the elements of a window: its element tree and the actions on it. Both run on the main thread, outside a frame.
type Elements interface {
	ElementTree() ([]ui.ElementNode, error)
	ActElement(id uint64, action ui.Actions, text string) error
}

// Changed receives the value of a watched status.
type Changed func(name string, value any)

// watch is one watched status: its receiver and the JSON of the value that it last received.
type watch struct {
	changed Changed
	text    []byte
	value   any
}

// Registry holds the commands and the statuses of the workbench. Registering a name that is not declared is a programming error,
// which make check-exposure also finds in the sources, so it panics.
type Registry struct {
	declared       *Declarations
	mu             sync.Mutex
	commands       map[string]Command
	later          map[string]LaterCommand
	laterSurface   map[string]LaterSurfaceCommand
	methods        map[string]LaterCommand
	statuses       map[string]Status
	statusSurface  map[string]SurfaceStatus
	surfaceWatches map[string]*watch
	// surfaceObservers are the observers of a status that reads the surface of its request, each of one surface, which a view of
	// that surface follows (ObserveOnSurface).
	surfaceObservers []*surfaceStatusObserver
	watches          map[string]*watch
	elements         Elements
	// params holds the params of the command of each element that the binder keyed in the last frame, by its key.
	params   map[Exposed]any
	surfaces surfaceTable
	// parts gives a window snapshot the layout, the plugins and the surfaces of the window.
	parts func() (SnapshotParts, error)
	// recorder receives every command request that ended.
	recorder func(name string, elapsed time.Duration, failure error)
	// surfaceRecorder receives each status read that names a surface and is answered by the workbench.
	surfaceRecorder func(name, surface string, elapsed time.Duration)
	// watcher observes each command from its start to its answer (Watch).
	watcher func(name string, params json.RawMessage) func(value any, err error)
	// follow returns the answer of one command name that starts now, which waits until the window shows what the command changed.
	follow func(name string, answer func(value any, err error)) func(value any, err error)
	// awaitDrawn runs a step once the window drew the frame that is due, at once when none is due (AwaitDrawn).
	awaitDrawn func(run func())
	// specInert refuses an action on an element of an inert spec surface (SpecInert).
	specInert func(name string) error
	// specGroup gives the element names of a mounted spec surface and whether it is inert, and false for any other surface
	// (SpecGroup).
	specGroup func(surface string) (names []string, inert bool, ok bool)
	// specDeclares tells whether a mounted spec surface registered an element name (SpecDeclares).
	specDeclares func(name string) bool
	// caller is the caller of the later command whose handler runs now, which Caller gives it
	// (docs/spec/exposure.md#the-caller-of-a-command), and nil outside such a run.
	caller json.RawMessage
}

// Caller returns the caller of the later command whose handler runs now: the caller of a request of the endpoint, the surface of a
// view call, or core for a run of the workbench (docs/spec/exposure.md#the-caller-of-a-command). A handler reads it before it answers.
func (r *Registry) Caller() json.RawMessage {
	if r.caller == nil {
		return coreCaller
	}
	return r.caller
}

// withCaller runs the handler with caller as the caller that Caller gives.
func (r *Registry) withCaller(caller json.RawMessage, run func()) {
	before := r.caller
	r.caller = caller
	defer func() { r.caller = before }()
	run()
}

// NewRegistry returns an empty registry of the names of declared.
func NewRegistry(declared *Declarations) *Registry {
	return &Registry{declared: declared, commands: map[string]Command{}, later: map[string]LaterCommand{}, methods: map[string]LaterCommand{}, statuses: map[string]Status{},
		laterSurface: map[string]LaterSurfaceCommand{}, statusSurface: map[string]SurfaceStatus{}, surfaceWatches: map[string]*watch{}, watches: map[string]*watch{}, params: map[Exposed]any{}, surfaces: newSurfaceTable()}
}

// Command registers the handler of the declared command name.
func (r *Registry) Command(name string, run Command) {
	if !r.declared.Commands[name] {
		panic(fmt.Sprintf("command %s is not declared", name))
	}
	r.mu.Lock()
	defer r.mu.Unlock()
	if r.commands[name] != nil || r.later[name] != nil {
		panic(fmt.Sprintf("command %s is already registered", name))
	}
	r.commands[name] = run
}

// CommandLater registers the handler of the declared command name that answers in a later step.
// CommandLaterOnSurface registers the later handler of the declared command name that runs on the surface of its caller.
func (r *Registry) CommandLaterOnSurface(name string, run LaterSurfaceCommand) {
	if !r.declared.Commands[name] {
		panic(fmt.Sprintf("command %s is not declared", name))
	}
	r.mu.Lock()
	defer r.mu.Unlock()
	if r.commands[name] != nil || r.later[name] != nil || r.laterSurface[name] != nil {
		panic(fmt.Sprintf("command %s is already registered", name))
	}
	r.laterSurface[name] = run
}

func (r *Registry) CommandLater(name string, run LaterCommand) {
	if !r.declared.Commands[name] {
		panic(fmt.Sprintf("command %s is not declared", name))
	}
	r.mu.Lock()
	defer r.mu.Unlock()
	if r.commands[name] != nil || r.later[name] != nil {
		panic(fmt.Sprintf("command %s is already registered", name))
	}
	r.later[name] = run
}

// Method registers the handler of a request method that names no status, command or element.
func (r *Registry) Method(method string, run LaterCommand) {
	r.mu.Lock()
	defer r.mu.Unlock()
	if r.methods[method] != nil {
		panic(fmt.Sprintf("method %s is already registered", method))
	}
	r.methods[method] = run
}

// ReadsSurface tells whether the status name reads the surface of its request, as StatusOnSurface registers it.
func (r *Registry) ReadsSurface(name string) bool {
	r.mu.Lock()
	defer r.mu.Unlock()
	return r.statusSurface[name] != nil
}

// StatusOnSurface registers the read of the declared status name that answers the surface of its request.
func (r *Registry) StatusOnSurface(name string, read SurfaceStatus) {
	if !r.declared.Statuses[name] {
		panic(fmt.Sprintf("status %s is not declared", name))
	}
	r.mu.Lock()
	defer r.mu.Unlock()
	if r.statuses[name] != nil || r.statusSurface[name] != nil {
		panic(fmt.Sprintf("status %s is already registered", name))
	}
	r.statusSurface[name] = read
}

// Status registers the reader of the declared status name.
func (r *Registry) Status(name string, read Status) {
	if !r.declared.Statuses[name] {
		panic(fmt.Sprintf("status %s is not declared", name))
	}
	r.mu.Lock()
	defer r.mu.Unlock()
	if r.statuses[name] != nil {
		panic(fmt.Sprintf("status %s is already registered", name))
	}
	r.statuses[name] = read
}

// Run runs the command name with params and records the run, as the page records every run of a command
// (docs/spec/logging.md#entrances).
func (r *Registry) Run(name string, params json.RawMessage) (any, error) {
	started := time.Now()
	if err := r.checkParams(name, params); err != nil {
		r.record(name, started, err)
		return nil, err
	}
	result, err := r.run(name, params)
	r.record(name, started, err)
	return result, err
}

// record gives the recorder the run of the command name that started at started and ended with failure.
func (r *Registry) record(name string, started time.Time, failure error) {
	if r.recorder != nil {
		r.recorder(name, time.Since(started), failure)
	}
}

// run runs the command name with params without a record; the request that runs it records it.
func (r *Registry) run(name string, params json.RawMessage) (any, error) {
	r.mu.Lock()
	run, later := r.commands[name], r.later[name]
	r.mu.Unlock()
	if later != nil {
		return nil, fmt.Errorf("command %s answers in a later step", name)
	}
	if run == nil {
		return nil, Refuse(Unregistered, "command %s is not registered", name)
	}
	ended := r.watched(name, params)
	result, err := run(params)
	ended(result, err)
	return result, err
}

// RunLater runs the command name with params and gives answer its result: at once for a command that returns, and in a later
// step for a command that answers later. The run is recorded when it ended.
func (r *Registry) RunLater(name string, params json.RawMessage, answer func(value any, err error)) {
	r.RunLaterOn(name, params, "", answer)
}

// RunLaterOn runs the command name as RunLater does, and a command that runs on the surface of its caller on surface: a view call
// names the surface of its view (docs/spec/plugins.md#owned-sessions). An empty surface refuses such a command.
func (r *Registry) RunLaterOn(name string, params json.RawMessage, surface string, answer func(value any, err error)) {
	started, answered := time.Now(), answer
	answer = r.followed(name, func(value any, err error) {
		r.record(name, started, err)
		answered(value, err)
	})
	if err := r.checkParams(name, params); err != nil {
		answer(nil, err)
		return
	}
	r.mu.Lock()
	later, onSurface := r.later[name], r.laterSurface[name]
	r.mu.Unlock()
	if onSurface != nil {
		// A command that runs on the surface of its caller has no tab of its own, so a run without a surface is refused.
		if surface == "" {
			answer(nil, Refuse(InvalidParams, "%s requires the surface of its caller", name))
			return
		}
		onSurface(params, surface, answer)
		return
	}
	if later != nil {
		ended := r.watched(name, params)
		caller := coreCaller
		if surface != "" {
			caller = surfaceCaller(surface)
		}
		r.withCaller(caller, func() {
			later(params, func(value any, err error) {
				ended(value, err)
				answer(value, err)
			})
		})
		return
	}
	answer(r.run(name, params))
}

// Read returns the current value of the status name.
func (r *Registry) Read(name string) (any, error) {
	r.mu.Lock()
	read := r.statuses[name]
	r.mu.Unlock()
	if read == nil {
		return nil, Refuse(Unregistered, "status %s is not registered", name)
	}
	return read(), nil
}

// Names returns the registered commands and statuses, each sorted.
func (r *Registry) Names() (commands, statuses []string) {
	r.mu.Lock()
	defer r.mu.Unlock()
	for name := range r.commands {
		commands = append(commands, name)
	}
	for name := range r.later {
		commands = append(commands, name)
	}
	for name := range r.laterSurface {
		commands = append(commands, name)
	}
	for name := range r.statuses {
		statuses = append(statuses, name)
	}
	for name := range r.statusSurface {
		statuses = append(statuses, name)
	}
	sort.Strings(commands)
	sort.Strings(statuses)
	return commands, statuses
}

// methodKinds gives the entry kind that each request method handles.
var methodKinds = map[string]string{
	"status.get": "status", "status.watch": "status", "status.unwatch": "status",
	"command.run": "command", "element.rect": "element", "element.act": "element",
}

// causeID is the form of a correlation identifier of the cause of a request (docs/spec/logging.md#correlation-identifier).
var causeID = regexp.MustCompile(`^[^"\\\x00-\x1f\x7f]+$`)

// Reply is Answer for a request that may answer in a later step: a command that answers later and a request that a surface answers.
// It calls answer once, and a command request is recorded when it ended. It is ReplyFor of a request that the workbench starts itself.
func (r *Registry) Reply(method string, params json.RawMessage, changed Changed, answer func(result any, err error)) {
	r.ReplyFor(0, method, params, changed, answer)
}

// ReplyFor is Reply for the request origin of the host, the id of its exposure-request: each forward to a surface that serves the
// request names it, so the end of the request ends the forward (docs/spec/exposure.md#relay). origin 0 names no request.
func (r *Registry) ReplyFor(origin uint64, method string, params json.RawMessage, changed Changed, answer func(result any, err error)) {
	if err := callerRefusal(method, params); err != nil {
		answer(nil, err)
		return
	}
	if name, command := commandOf(method, params); command && r.recorder != nil {
		started, answered := time.Now(), answer
		answer = func(result any, err error) {
			r.recorder(name, time.Since(started), err)
			answered(result, err)
		}
	}
	if name, command := commandOf(method, params); command {
		answer = r.followed(name, answer)
	}
	if r.replySurface(origin, method, params, answer) {
		return
	}
	if method == "exposure.snapshot" {
		r.snapshot(origin, params, answer)
		return
	}
	r.mu.Lock()
	run := r.methods[method]
	r.mu.Unlock()
	if run != nil {
		run(params, answer)
		return
	}
	var fields map[string]json.RawMessage
	var name string
	if method == "command.run" && json.Unmarshal(params, &fields) == nil && json.Unmarshal(fields["name"], &name) == nil {
		r.mu.Lock()
		later, onSurface := r.later[name], r.laterSurface[name]
		r.mu.Unlock()
		if onSurface != nil {
			if err := r.checkRequest(name, fields); err != nil {
				answer(nil, err)
				return
			}
			surface := ""
			if held, has := fields["surface"]; !has || json.Unmarshal(held, &surface) != nil || surface == "" {
				answer(nil, Refuse(InvalidParams, "%s requires the surface of its caller", name))
				return
			}
			onSurface(fields["params"], surface, answer)
			return
		}
		if later != nil {
			if err := r.checkRequest(name, fields); err != nil {
				answer(nil, err)
				return
			}
			r.withCaller(fields["caller"], func() { later(fields["params"], answer) })
			return
		}
	}
	if (method == "element.rect" || method == "element.act") && r.awaitDrawn != nil {
		r.awaitDrawn(func() { answer(r.dispatch(method, params, changed)) })
		return
	}
	answer(r.dispatch(method, params, changed))
}

// Answer answers one request of the relay (docs/spec/exposure.md#relay) with its result, or with a Refusal in the words of the page.
// A status that the request starts to watch sends its values to changed.
func (r *Registry) Answer(method string, params json.RawMessage, changed Changed) (any, error) {
	if err := callerRefusal(method, params); err != nil {
		return nil, err
	}
	name, command := commandOf(method, params)
	if !command || r.recorder == nil {
		return r.dispatch(method, params, changed)
	}
	started := time.Now()
	result, err := r.dispatch(method, params, changed)
	r.recorder(name, time.Since(started), err)
	return result, err
}

// Record installs what receives every request command.run that names a command, when it ended
// (docs/spec/logging.md#entrances).
func (r *Registry) Record(recorder func(name string, elapsed time.Duration, failure error)) {
	r.recorder = recorder
}

// RecordSurface installs what receives each status read that names a surface and that the workbench answers, with its name, its
// surface and the time it took.
func (r *Registry) RecordSurface(recorder func(name, surface string, elapsed time.Duration)) {
	r.surfaceRecorder = recorder
}

// Watch installs what observes each command that runs: it is called with the name and the parameters when the command starts and
// returns what is called with its answer when the command ends, for a command that answers at once and for one that answers later.
func (r *Registry) Watch(watch func(name string, params json.RawMessage) func(value any, err error)) {
	r.watcher = watch
}

// watched is what the watcher calls when the command name that starts now with params ends.
func (r *Registry) watched(name string, params json.RawMessage) func(value any, err error) {
	if r.watcher == nil {
		return func(any, error) {}
	}
	// The watcher and the records of the run take the parameters with their secret members marked (docs/spec/exposure.md#command-parameters).
	return r.watcher(name, host.SecretParamsShown(r.declared.params[name], params))
}

// Follow installs what holds the answer of each command that runs through RunLater or Reply until the window shows what the
// command changed (docs/spec/exposure.md#registration).
func (r *Registry) Follow(follow func(name string, answer func(value any, err error)) func(value any, err error)) {
	r.follow = follow
}

// AwaitDrawn installs what runs an element request once the window drew the frame that is due, so the request reads the elements of
// the state that the statuses report (docs/spec/exposure.md#registration).
func (r *Registry) AwaitDrawn(drawn func(run func())) {
	r.awaitDrawn = drawn
}

// SpecInert installs what refuses an action on an element of a spec surface whose service is not running
// (docs/spec/plugin-ui.md#service-end).
func (r *Registry) SpecInert(refuse func(name string) error) {
	r.specInert = refuse
}

// SpecDeclares installs what tells whether a mounted spec surface registered the element name, which core registers from the drawn
// tree of the surface (docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface).
func (r *Registry) SpecDeclares(declares func(name string) bool) {
	r.specDeclares = declares
}

// SpecGroup installs what gives the element names of a mounted spec surface, which core registered from its drawn tree, and whether
// it is inert (docs/spec/exposure.md#window-snapshot).
func (r *Registry) SpecGroup(group func(surface string) (names []string, inert bool, ok bool)) {
	r.specGroup = group
}

// followed is answer of the command name that starts now.
func (r *Registry) followed(name string, answer func(value any, err error)) func(value any, err error) {
	if r.follow == nil {
		return answer
	}
	return r.follow(name, answer)
}

// commandOf returns the name of the command of a request command.run.
func commandOf(method string, params json.RawMessage) (string, bool) {
	if method != "command.run" {
		return "", false
	}
	var request struct {
		Name *string `json:"name"`
	}
	if json.Unmarshal(params, &request) != nil || request.Name == nil {
		return "", false
	}
	return *request.Name, true
}

// coreCaller is the caller of a run that the workbench makes itself, such as a press, a key, a menu item or a step of the workbench
// (docs/spec/exposure.md#the-caller-of-a-command).
var coreCaller = json.RawMessage(`{"kind":"core"}`)

// surfaceCaller is the caller of a run that surface made, through a call of its view.
func surfaceCaller(surface string) json.RawMessage {
	caller, _ := json.Marshal(map[string]string{"kind": "surface", "surface": surface}) // silent: a map of strings always encodes.
	return caller
}

// callerRefusal refuses a request command.run whose caller is missing or is no caller, as the registry of the page refuses it: every run
// names its caller, which core sets from the channel of the request (docs/spec/exposure.md#the-caller-of-a-command).
func callerRefusal(method string, params json.RawMessage) error {
	name, command := commandOf(method, params)
	if !command {
		return nil
	}
	var fields struct {
		Caller json.RawMessage `json:"caller"`
	}
	if json.Unmarshal(params, &fields) != nil || !host.ValidCommandCaller(fields.Caller) {
		return Refuse(InvalidParams, "command.run for %s requires a caller", name)
	}
	return nil
}

// dispatch answers a request of the method.
func (r *Registry) dispatch(method string, params json.RawMessage, changed Changed) (any, error) {
	if method == "exposure.list" {
		return r.list()
	}
	kind, known := methodKinds[method]
	if !known {
		return nil, Refuse(UnknownMethod, "unknown method %s", method)
	}
	var fields map[string]json.RawMessage
	var name *string
	if json.Unmarshal(params, &fields) != nil || json.Unmarshal(fields["name"], &name) != nil || name == nil {
		return nil, Refuse(InvalidParams, "%s requires name", method)
	}
	if !r.isDeclared(kind, *name) {
		return nil, Refuse(UnknownName, "unknown %s %s", kind, *name)
	}
	surface := ""
	if held, has := fields["surface"]; has {
		// A surface that is not a string names no surface, so the request is refused with the value that it sent.
		if err := json.Unmarshal(held, &surface); err != nil {
			return nil, Refuse(InvalidParams, "surface must be a string: got %s", held)
		}
	}
	r.mu.Lock()
	onSurface := r.statusSurface[*name]
	r.mu.Unlock()
	if onSurface != nil && surface == "" && (method == "status.get" || method == "status.watch") {
		return nil, Refuse(InvalidParams, "%s for %s requires a surface", method, *name)
	}
	switch method {
	case "status.get":
		if onSurface != nil {
			started := time.Now()
			value := onSurface(surface)
			if r.surfaceRecorder != nil {
				r.surfaceRecorder(*name, surface, time.Since(started))
			}
			return value, nil
		}
		return r.Read(*name)
	case "status.watch":
		if onSurface != nil {
			return nil, r.watchSurface(*name, surface, onSurface, changed)
		}
		return nil, r.watch(*name, changed)
	case "status.unwatch":
		r.mu.Lock()
		if onSurface != nil {
			delete(r.surfaceWatches, surfaceWatchKey(*name, surface))
		} else {
			delete(r.watches, *name)
		}
		r.mu.Unlock()
		return nil, nil
	case "command.run":
		return r.runRequest(*name, fields)
	}
	if fields["address"] != nil {
		if fields["index"] != nil {
			return nil, Refuse(InvalidParams, "a request gives index or address, not both")
		}
		return nil, Refuse(InvalidParams, "element %s takes no address", *name)
	}
	element, err := r.element(*name, fields["index"])
	if err != nil {
		return nil, err
	}
	if method == "element.rect" {
		if element.Bounds.W == 0 && element.Bounds.H == 0 {
			element.Bounds = ui.Rect{} // An element that the window does not show has no place, as the rectangle of a page element under display:none.
		}
		return map[string]any{"x": element.Bounds.X, "y": element.Bounds.Y, "width": element.Bounds.W, "height": element.Bounds.H,
			"zoom": 1, "role": ElementRole(element.Role), "document": map[string]any{"x": 0, "y": 0}}, nil
	}
	return nil, r.act(*name, element, fields)
}

// Elements gives the registry the elements of its window. Without them a declared element name has no element.
func (r *Registry) Elements(elements Elements) { r.elements = elements }

// drawn returns the elements of the last frame by their element names, each name in tree order.
func (r *Registry) drawn() (map[string][]ui.ElementNode, error) {
	named := map[string][]ui.ElementNode{}
	if r.elements == nil {
		return named, nil
	}
	tree, err := r.elements.ElementTree()
	if err != nil {
		return nil, Refuse(Failed, "%v", err)
	}
	var walk func(nodes []ui.ElementNode)
	walk = func(nodes []ui.ElementNode) {
		for _, node := range nodes {
			if name := elementName(node.Key); name != "" {
				named[name] = append(named[name], node)
			}
			walk(node.Children)
		}
	}
	walk(tree)
	return named, nil
}

// element returns the element that a request names.
func (r *Registry) element(name string, index json.RawMessage) (ui.ElementNode, error) {
	var none ui.ElementNode
	drawn, err := r.drawn()
	if err != nil {
		return none, err
	}
	list := drawn[name]
	if len(list) == 0 {
		return none, Refuse(Unregistered, "element %s has no element", name)
	}
	if !r.declared.many[name] && len(list) > 1 {
		return none, Refuse(Unregistered, "element %s has %d elements", name, len(list))
	}
	position := 0
	if index != nil {
		var number any
		if json.Unmarshal(index, &number) != nil {
			return none, Refuse(InvalidParams, "index must be a non-negative integer")
		}
		value, ok := number.(float64)
		if !ok || value < 0 || value != math.Trunc(value) {
			return none, Refuse(InvalidParams, "index must be a non-negative integer")
		}
		if value >= float64(len(list)) {
			return none, Refuse(Unregistered, "element %s has no element at index %v", name, value)
		}
		position = int(value)
	}
	return list[position], nil
}

// act performs the action of a request on element. The action works as assistive technology performs it, in the next frame. An
// element behind an open dialog takes no action.
func (r *Registry) act(name string, element ui.ElementNode, fields map[string]json.RawMessage) error {
	if r.specInert != nil {
		if err := r.specInert(name); err != nil {
			return err
		}
	}
	if element.Inert {
		return inertRefusal(name)
	}
	action := "undefined"
	if raw, present := fields["action"]; present && json.Unmarshal(raw, &action) != nil {
		return Refuse(InvalidParams, "unknown action %s", raw)
	}
	switch action {
	case "click":
		if element.Actions&ui.ActionPress == 0 {
			return Refuse(Failed, "element %s takes no click", name)
		}
		return r.perform(name, element, ui.ActionPress, "")
	case "input":
		var value *string
		if json.Unmarshal(fields["value"], &value) != nil || value == nil {
			return Refuse(InvalidParams, "input requires a string value")
		}
		if element.Actions&ui.ActionSetValue == 0 {
			return Refuse(Failed, "element %s takes no input", name)
		}
		return r.perform(name, element, ui.ActionSetValue, *value)
	case "dispatch":
		return Refuse(Failed, "the mygo workbench has no DOM events")
	}
	return Refuse(InvalidParams, "unknown action %s", action)
}

func (r *Registry) perform(name string, element ui.ElementNode, action ui.Actions, text string) error {
	if err := r.elements.ActElement(element.ID, action, text); err != nil {
		return Refuse(Failed, "element %s: %v", name, err)
	}
	return nil
}

// runRequest runs the command of a request after the checks of the page, in their order.
func (r *Registry) runRequest(name string, fields map[string]json.RawMessage) (any, error) {
	r.mu.Lock()
	registered := r.commands[name] != nil
	r.mu.Unlock()
	if !registered {
		return nil, Refuse(Unregistered, "command %s is not registered", name)
	}
	if err := r.checkRequest(name, fields); err != nil {
		return nil, err
	}
	return r.run(name, fields["params"])
}

// checkRequest makes the checks of the page on the parameters of a command request, in their order.
func (r *Registry) checkRequest(name string, fields map[string]json.RawMessage) error {
	var input map[string]any
	if json.Unmarshal(fields["params"], &input) != nil || input == nil {
		return Refuse(InvalidParams, "command.run for %s requires params", name)
	}
	if refusal := host.CommandParamsRefusal(name, r.declared.params[name], fields["params"]); refusal != "" {
		return Refuse(InvalidParams, "%s", refusal)
	}
	// The handlers of the workbench take no cause, and an invalid list is refused also for a handler that ignores it.
	if cids, present := fields["cids"]; present && !validCauses(cids) {
		return Refuse(InvalidParams, "command.run for %s: command cids must be an array of non-empty strings without a quote, a backslash or a control character", name)
	}
	return r.dialogCommandRefusal(name)
}

// dialogCommandRefusal refuses a run of the command name whose declaration carries inert while the window shows a dialog or a modal,
// after the checks of its parameters and before its handler, with the refusal of the dialog (docs/spec/plugins.md#dialogs).
func (r *Registry) dialogCommandRefusal(name string) error {
	if !r.declared.Inert(name) || r.surfaces.links.DialogRefusal == nil {
		return nil
	}
	return r.surfaces.links.DialogRefusal()
}

// checkParams refuses the params of a run of the workbench by the params schema of the command, as a request is refused
// (docs/spec/exposure.md#command-parameters); a run without params runs with an empty object, as a run of the page does. A command
// that is not registered is refused by the run, as the page refuses it before its params.
func (r *Registry) checkParams(name string, params json.RawMessage) error {
	r.mu.Lock()
	registered := r.commands[name] != nil || r.later[name] != nil || r.laterSurface[name] != nil
	r.mu.Unlock()
	if !registered {
		return nil
	}
	if len(params) == 0 || string(params) == "null" {
		params = json.RawMessage(`{}`)
	}
	if refusal := host.CommandParamsRefusal(name, r.declared.params[name], params); refusal != "" {
		return Refuse(InvalidParams, "%s", refusal)
	}
	return r.dialogCommandRefusal(name)
}

// validCauses reports whether cids is a list of correlation identifiers.
func validCauses(cids json.RawMessage) bool {
	var list []any
	if json.Unmarshal(cids, &list) != nil || list == nil {
		return false
	}
	for _, cid := range list {
		if text, ok := cid.(string); !ok || !causeID.MatchString(text) {
			return false
		}
	}
	return true
}

// list gives the declarations in the format of the declaration file, each with its registration.
func (r *Registry) list() (map[string][]map[string]any, error) {
	drawn, err := r.drawn()
	if err != nil {
		return nil, err
	}
	declared, err := readExposures()
	if err != nil {
		return nil, err
	}
	r.mu.Lock()
	defer r.mu.Unlock()
	registered := map[string]func(name string) bool{
		"status":   func(name string) bool { return r.statuses[name] != nil },
		"commands": func(name string) bool { return r.commands[name] != nil || r.later[name] != nil },
		"element":  func(name string) bool { return len(drawn[name]) > 0 },
	}
	out := map[string][]map[string]any{}
	for key := range exposeKinds {
		listed := declared[key]
		for _, raw := range r.surfaces.exposes[key] {
			fields, err := exposureFields(raw)
			if err != nil {
				return nil, fmt.Errorf("%s declaration: %w", exposeKinds[key], err)
			}
			listed = append(listed, fields)
		}
		for _, row := range listed {
			name := row["name"].(string)
			if registeredBySurface(exposeKinds[key], name) {
				row["registered"] = len(r.surfaces.owners[declarationKey(exposeKinds[key], name)]) > 0
			} else {
				row["registered"] = registered[key](name)
			}
		}
		out[key] = listed
	}
	return out, nil
}

// watch starts to send the values of the status name to changed, beginning with the current value. A status that is already
// watched takes the new receiver and sends it the last value.
func (r *Registry) watch(name string, changed Changed) error {
	r.mu.Lock()
	read := r.statuses[name]
	current := r.watches[name]
	if read != nil && current != nil {
		current.changed = changed
	}
	r.mu.Unlock()
	if read == nil {
		return Refuse(Unregistered, "status %s is not registered", name)
	}
	if current != nil {
		changed(name, current.value)
		return nil
	}
	current = &watch{changed: changed}
	r.mu.Lock()
	r.watches[name] = current
	r.mu.Unlock()
	return r.send(name, current, read())
}

// surfaceWatchKey is the key of a watch of a status of one surface: the name and the surface.
func surfaceWatchKey(name, surface string) string {
	return name + "\x00" + surface
}

// watchSurface watches a status of one surface: the first read answers at once, and Changed re-reads it.
func (r *Registry) watchSurface(name, surface string, read SurfaceStatus, changed Changed) error {
	key := surfaceWatchKey(name, surface)
	r.mu.Lock()
	current := r.surfaceWatches[key]
	if current != nil {
		current.changed = changed
	}
	r.mu.Unlock()
	if current != nil {
		changed(name, current.value)
		return nil
	}
	current = &watch{changed: changed}
	r.mu.Lock()
	r.surfaceWatches[key] = current
	r.mu.Unlock()
	return r.send(name, current, read(surface))
}

// WatchedSurfaces names the surfaces whose watch of the status name is open.
func (r *Registry) WatchedSurfaces(name string) []string {
	r.mu.Lock()
	defer r.mu.Unlock()
	var surfaces []string
	for key := range r.surfaceWatches {
		if held, surface, found := strings.Cut(key, "\x00"); found && held == name {
			surfaces = append(surfaces, surface)
		}
	}
	sort.Strings(surfaces)
	return surfaces
}

// Watched tells whether a receiver watches the status name.
func (r *Registry) Watched(name string) bool {
	r.mu.Lock()
	defer r.mu.Unlock()
	return r.watches[name] != nil
}

// send gives the receiver of a watch the value when it differs from the last value.
func (r *Registry) send(name string, watched *watch, value any) error {
	text, err := json.Marshal(value)
	if err != nil {
		return Refuse(Failed, "status %s value: %v", name, err)
	}
	if watched.text != nil && string(text) == string(watched.text) {
		return nil
	}
	watched.text, watched.value = text, value
	watched.changed(name, value)
	return nil
}

// Changed sends the watched statuses whose value changed. The workbench calls it in a step, after a change of its state.
func (r *Registry) Changed() error {
	type entry struct {
		name     string
		watched  *watch
		read     Status
		onSource SurfaceStatus
		surface  string
	}
	r.mu.Lock()
	entries := make([]entry, 0, len(r.watches)+len(r.surfaceWatches))
	for name, watched := range r.watches {
		entries = append(entries, entry{name: name, watched: watched, read: r.statuses[name]})
	}
	for key, watched := range r.surfaceWatches {
		// default: a key of the table always holds the separator of surfaceWatchKey, so the absent case cannot occur.
		name, surface, _ := strings.Cut(key, "\x00")
		entries = append(entries, entry{name: name, watched: watched, onSource: r.statusSurface[name], surface: surface})
	}
	for _, observer := range r.surfaceObservers {
		entries = append(entries, entry{name: observer.name, watched: observer.watch, onSource: r.statusSurface[observer.name], surface: observer.surface})
	}
	r.mu.Unlock()
	var failures []error
	for _, each := range entries {
		if each.onSource != nil {
			failures = append(failures, r.send(each.name, each.watched, each.onSource(each.surface)))
			continue
		}
		failures = append(failures, r.send(each.name, each.watched, each.read()))
	}
	return errors.Join(failures...)
}

// surfaceStatusObserver is one observer of a status that reads the surface of its request, for one surface.
type surfaceStatusObserver struct {
	name, surface string
	watch         *watch
}

// ObserveOnSurface follows the status name, which the workbench reads with the surface of its request (StatusOnSurface), for surface:
// fn receives its value now and each changed value, until stop. A view of a tab follows a core status of its own tab this way, which the
// surface of the view does not serve (docs/spec/native-surfaces.md#view-surfaces).
func (r *Registry) ObserveOnSurface(name, surface string, fn func(value any)) (stop func(), err error) {
	r.mu.Lock()
	read := r.statusSurface[name]
	r.mu.Unlock()
	if read == nil {
		return nil, fmt.Errorf("status %s does not read a surface", name)
	}
	observer := &surfaceStatusObserver{name: name, surface: surface, watch: &watch{changed: func(_ string, value any) { fn(value) }}}
	r.mu.Lock()
	r.surfaceObservers = append(r.surfaceObservers, observer)
	r.mu.Unlock()
	stop = func() {
		r.mu.Lock()
		r.surfaceObservers = slices.DeleteFunc(r.surfaceObservers, func(other *surfaceStatusObserver) bool { return other == observer })
		r.mu.Unlock()
	}
	return stop, r.send(name, observer.watch, read(surface))
}

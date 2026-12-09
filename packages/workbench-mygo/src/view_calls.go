package workbench

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"math"
	"regexp"
	"slices"
	"strings"

	host "github.com/soksak-app/core/packages/host/go/src"
	sok "github.com/soksak-app/core/packages/sok/go/src"
	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// The calls of the views of a window (docs/spec/native-surfaces.md#view-surfaces). The host forwards each call request of a view
// as the event view-call, which packages/plugin-api/view-answer.js answers on the main page. A window of the native workbench has no
// main page, so this file answers it with the same refusals, and every reply goes through the host call viewReply.

// viewCallFailed is the code of a failed view call.
const viewCallFailed = -32000

// viewCallEvent is the value of the event view-call.
type viewCallEvent struct {
	Surface    string          `json:"surface"`
	Plugin     string          `json:"plugin"`
	ID         uint64          `json:"id"`
	Command    string          `json:"command"`
	Params     json.RawMessage `json:"params"`
	Cids       json.RawMessage `json:"cids"`
	Generation uint64          `json:"generation"`
	Cancel     bool            `json:"cancel"`
	// ctx is the lifetime of the view that made the call; the end of that view cancels it.
	ctx context.Context
}

// viewPending is a call of a view that has not replied.
type viewPending struct {
	done bool
	// program tells that the call runs a declared program, whose cancel the workbench passes to programCancel.
	program bool
	// abort runs at every end of the call other than its reply: an open dialog is removed (docs/spec/plugins.md#dialogs).
	abort func()
}

// viewState is what the workbench holds for the document of a view.
type viewState struct {
	ctx        context.Context
	cancel     context.CancelFunc
	generation uint64
	pending    map[uint64]*viewPending
	// events holds the native events that the view subscribed to. failures holds the sessions that it follows.
	events   map[string]bool
	failures map[string]bool
	// settings tells that the view follows the settings of its plugin, and settingValues is the text of the last values that it holds.
	settings      bool
	settingValues string
	// textSize tells that the view follows its text scale, and scale is the last scale that it received.
	textSize bool
	scale    float64
	// levels tells that the view follows the log levels.
	levels bool
	// data tells that the view follows the project data of its plugin, and dependencyData holds the dependencies whose project data it follows.
	data           bool
	dependencyData map[string]bool
	// commands holds the commands that the view registered, and requests the answer of each request that it has not replied.
	commands map[string]bool
	requests map[uint64]viewAnswer
	// plugin is the plugin of the view, and ended holds the last commands that ended, whose replies are late.
	plugin string
	ended  []uint64
	// statuses holds the text of the last value of each core status that the view watches, and observed the end of each watch of a
	// status of a surface.
	statuses map[string]string
	observed map[string]func()
	// screens holds the screen watch of each owned session that the view watches (docs/spec/plugins.md#owned-sessions).
	screens map[string]*viewScreen
}

// viewScreen is the screen watch of a view on an owned session: the stop function, nil until the sidecar holds the registration, the
// answers of the watch calls that wait for it, and the delivery state of its events. At most one session.screen of the session waits
// for its delivery: a change while one is delivered marks it dirty, and the end of that delivery delivers one more.
type viewScreen struct {
	stop       func(done func())
	waiting    []viewAnswer
	delivering bool
	dirty      bool
}

// end ends the calls of the page to a view whose document ended.
func (v *viewState) end() {
	// A call that crossed the end gets no reply: the document that made it ended, and the canceled host call that it waits for is
	// no answer of the call.
	for id, pending := range v.pending {
		pending.done = true
		delete(v.pending, id)
		if pending.abort != nil {
			pending.abort()
		}
	}
	if v.cancel != nil {
		v.cancel()
	}
	for key, stop := range v.observed {
		delete(v.observed, key)
		stop()
	}
	for session, screen := range v.screens {
		delete(v.screens, session)
		if screen.stop != nil {
			screen.stop(nil)
		}
	}
	for id, answer := range v.requests {
		delete(v.requests, id)
		answer(nil, errors.New("surface-closed"))
	}
}

// tabReport holds what a view reported of its tab.
type tabReport struct {
	Title, Footer, Directory, Error string
	// errorDetail is the part of a refused save's cause that Error does not show; the error display writes it to the log with Error.
	errorDetail string
	Modified    bool
	Keeps       map[string]bool
}

// viewAnswer receives the result of a view call.
type viewAnswer func(result any, err error)

// viewEvents are the native events that a view subscribes to (PLUGIN_NATIVE_EVENTS of view-answer.js).
var viewEvents = map[string]bool{"document-capture": true, "document-stream": true, "document-state": true, "document-message": true, "image-event": true, "exposure-request": true,
	"group-choice": true}

// regionCalls are the host calls of the composition and the regions (REGION_HOST_CALLS of view-answer.js).
var regionCalls = map[string]bool{"compositionDeclare": true, "compositionPlace": true, "documentAttach": true, "documentLoad": true,
	"documentZoom": true, "documentGo": true, "documentDetach": true, "documentSubscribe": true, "documentUnsubscribe": true,
	"documentPost": true, "documentCapture": true, "documentQuery": true, "documentBoxes": true, "documentInteractionState": true, "imageAttach": true, "imageFocus": true,
	"imageCaret": true, "imageText": true, "imageDetach": true}

// binaryID is a binary id of the binary store of a view.
var binaryID = regexp.MustCompile(`^[0-9a-f]{32}$`)

// coreRoot is the core root of a view, from which it imports the module of a contribution item.
const coreRoot = "soksak://core"

// errorPlace is the rule of the place of an error line: the record splits a line at its first ": ".
var errorPlace = regexp.MustCompile(`^[^\x00-\x1f\x7f]+$`)

func (s *Shell) view(surface string) *viewState {
	view := s.surfaces.views[surface]
	if view == nil {
		view = &viewState{pending: map[uint64]*viewPending{}, events: map[string]bool{}, failures: map[string]bool{}, commands: map[string]bool{},
			requests: map[uint64]viewAnswer{}, statuses: map[string]string{}, observed: map[string]func(){}, screens: map[string]*viewScreen{}}
		s.surfaces.views[surface] = view
		// The surface became ready, and no frame needs to follow.
		s.pushStatuses()
	}
	return view
}

func (s *Shell) report(surface string) *tabReport {
	report := s.surfaces.reports[surface]
	if report == nil {
		report = &tabReport{Keeps: map[string]bool{}}
		s.surfaces.reports[surface] = report
	}
	return report
}

// viewCall answers one event view-call.
func (s *Shell) viewCall(data []any) {
	if len(data) != 1 {
		s.fail(fmt.Errorf("view call: the event carries %d values, want one", len(data)))
		return
	}
	call, err := decode[viewCallEvent](data[0])
	if err != nil {
		s.fail(fmt.Errorf("view call: %w", err))
		return
	}
	// Closing a surface ends its in-flight calls: the host closes the view at the next placement, so a call that crossed the close gets
	// no reply and no state (docs/spec/native-surfaces.md).
	if s.surfaces.held[call.Surface] == nil {
		if !call.Cancel {
			s.recordViewCall("workbench.view.call.cancel", call, map[string]any{"command": call.Command})
		}
		return
	}
	view := s.view(call.Surface)
	// The first call of a page that started anew can arrive before the end of the page before it.
	if view.generation != 0 && call.Generation > view.generation {
		s.forgetView(call.Surface, view)
		view = s.view(call.Surface)
	}
	view.plugin = call.Plugin
	if call.Cancel {
		// default: a cancel of a call that has no pending call ends nothing, because that call has already replied.
		if pending := view.pending[call.ID]; pending != nil {
			pending.done = true
			delete(view.pending, call.ID)
			if pending.abort != nil {
				pending.abort()
			}
			// The cancel of an open program run ends the run in the host (docs/spec/native-surfaces.md#program-runs).
			if pending.program {
				s.calls.Call("programCancel", map[string]any{"surface": call.Surface, "id": call.ID}, func(_ any, err error) { s.failed(err) })
			}
			s.viewReply(call, nil, errors.New("cancelled"))
		}
		return
	}
	if view.pending[call.ID] != nil {
		s.viewReply(call, nil, fmt.Errorf("view call %d is already pending", call.ID))
		return
	}
	view.generation = call.Generation
	s.recordViewCall("workbench.view.call", call, map[string]any{"command": call.Command})
	if view.cancel == nil {
		view.ctx, view.cancel = context.WithCancel(host.WithViewSource(s.calls.ctx, call.Surface, call.Generation))
	}
	call.ctx = view.ctx
	pending := &viewPending{}
	view.pending[call.ID] = pending
	answer := func(result any, err error) {
		if pending.done {
			return
		}
		pending.done = true
		delete(view.pending, call.ID)
		s.viewReply(call, result, err)
	}
	if err := s.runViewCall(call, view, answer); err != nil {
		answer(nil, err)
	}
}

// viewReply sends the reply of a call. The reply names the start of the workbench as its page, as the main page names its page
// identity, and the workbench records it once the host took it; a reply that the host refused because the view ended is recorded as
// cancelled (docs/spec/native-surfaces.md, call records).
func (s *Shell) viewReply(call viewCallEvent, result any, err error) {
	reply := map[string]any{"page": s.events.Start(), "surface": call.Surface, "generation": call.Generation, "id": call.ID}
	outcome := "result"
	if err != nil {
		reply["error"] = map[string]any{"code": viewCallFailed, "message": err.Error()}
		outcome = "error"
	} else {
		reply["result"] = result
	}
	s.calls.CallInOrder("reply:"+call.Surface, "viewReply", reply, func(_ any, err error) {
		switch {
		case err == nil:
			s.recordViewCall("workbench.view.reply", call, map[string]any{"outcome": outcome})
		case s.surfaces.held[call.Surface] == nil:
			// A reply to a view that ended is refused, and the end of the view is its own event.
			s.recordViewCall("workbench.view.call.cancel", call, map[string]any{"command": call.Command})
		default:
			s.options.Report(fmt.Sprintf("view call %s reply: %v", call.Command, err))
		}
	})
}

// recordViewCall writes the record event of a view call with the plugin, surface, generation and id of the call and fields.
func (s *Shell) recordViewCall(event string, call viewCallEvent, fields map[string]any) {
	fields["plugin"], fields["surface"], fields["id"] = call.Plugin, call.Surface, call.ID
	if call.Generation > 0 {
		fields["generation"] = call.Generation
	}
	// events: workbench.view.call, workbench.view.call.cancel, workbench.view.reply
	s.events.Emit(sok.LevelDebug, event, func() map[string]any { return fields }, nil)
}

// viewFields reads the params of a call that takes named fields.
func viewFields[T any](call viewCallEvent) (T, error) {
	var fields T
	if len(call.Params) == 0 || call.Params[0] != '{' {
		return fields, fmt.Errorf("view call %s requires an object", call.Command)
	}
	if err := json.Unmarshal(call.Params, &fields); err != nil {
		return fields, fmt.Errorf("view call %s: %w", call.Command, err)
	}
	return fields, nil
}

// fileWatchRequest checks the params of a file watch call and returns the argument of its host call: {surface, generation, paths,
// recursive} for runtime.files.watch, whose absent recursive is false, and {surface, generation, watch} for runtime.files.unwatch.
func fileWatchRequest(call viewCallEvent) (map[string]any, error) {
	request := map[string]any{"surface": call.Surface, "generation": call.Generation}
	if call.Command == "runtime.files.unwatch" {
		fields, err := viewFields[struct {
			Watch json.RawMessage `json:"watch"`
		}](call)
		if err != nil {
			return nil, err
		}
		var watch float64
		if json.Unmarshal(fields.Watch, &watch) != nil || watch < 1 || watch != math.Trunc(watch) || watch > 1<<53-1 {
			return nil, fmt.Errorf("view call %s requires watch as a positive integer", call.Command)
		}
		request["watch"] = uint64(watch)
		return request, nil
	}
	fields, err := viewFields[struct {
		Paths     json.RawMessage `json:"paths"`
		Recursive json.RawMessage `json:"recursive"`
	}](call)
	if err != nil {
		return nil, err
	}
	var paths []string
	if json.Unmarshal(fields.Paths, &paths) != nil || len(paths) == 0 {
		return nil, fmt.Errorf("view call %s requires paths as a non-empty array of texts", call.Command)
	}
	recursive := false
	if fields.Recursive != nil && json.Unmarshal(fields.Recursive, &recursive) != nil {
		return nil, fmt.Errorf("view call %s requires recursive as a boolean", call.Command)
	}
	request["paths"] = paths
	request["recursive"] = recursive
	return request, nil
}

// surfaceCall runs a host call of the surface of the view, after the host calls that the view made before it. The host call runs in the
// lifetime of the view that made call, not of the view that the surface holds when the call runs: a call that waited past the end of
// its view (a document attach that waits for the stored session of its tab) makes no host call and gets no answer, and it never
// reaches a later page of the surface.
func (s *Shell) surfaceCall(call viewCallEvent, name string, fields map[string]any, answer viewAnswer) {
	fields["surface"] = call.Surface
	s.calls.withContext(call.ctx).CallInOrder("view:"+call.Surface, name, fields, answer)
}

// region is the named fields of a region call.
type region struct {
	Name       string          `json:"name"`
	Sidecar    string          `json:"sidecar"`
	URL        string          `json:"url"`
	Zoom       json.RawMessage `json:"zoom"`
	Action     string          `json:"action"`
	Offset     json.RawMessage `json:"offset"`
	Message    json.RawMessage `json:"message"`
	Options    json.RawMessage `json:"options"`
	Stream     json.RawMessage `json:"stream"`
	Selector   json.RawMessage `json:"selector"`
	Properties json.RawMessage `json:"properties"`
	Handle     json.RawMessage `json:"handle"`
	X          float64         `json:"x"`
	Y          float64         `json:"y"`
	Width      float64         `json:"width"`
	Height     float64         `json:"height"`
	Text       json.RawMessage `json:"text"`
}

// viewCallContext is a call of a view with what the handler of its call reads: the view that made it, the installed unit of its plugin,
// the answer of the call and whether the surface of the view is a service.
type viewCallContext struct {
	call    viewCallEvent
	view    *viewState
	unit    *installedUnit
	answer  viewAnswer
	service bool
}

// done answers the call with null.
func (c *viewCallContext) done() { c.answer(nil, nil) }

// text reads the params of the call as a string.
func (c *viewCallContext) text() (string, error) {
	var value string
	if err := json.Unmarshal(c.call.Params, &value); err != nil {
		return "", fmt.Errorf("view call %s requires a string", c.call.Command)
	}
	return value, nil
}

// regionCall reads the named fields of a region call. A region of a view is only reached through its composition, with the named
// fields of the call.
func regionCall(call viewCallEvent) (region, error) {
	fields, err := viewFields[region](call)
	if err != nil {
		return region{}, err
	}
	if fields.Name == "" {
		return region{}, fmt.Errorf("view call %s requires a non-empty region name", call.Command)
	}
	return fields, nil
}

// documentCall runs the host call name on the document region of a region call, with extra and the name of the region.
func (s *Shell) documentCall(c *viewCallContext, fields region, name string, extra map[string]any) {
	extra["document"] = fields.Name
	s.surfaceCall(c.call, name, extra, c.answer)
}

// imageCall runs the host call name on the image region of a region call, with extra and the name of the region.
func (s *Shell) imageCall(c *viewCallContext, fields region, name string, extra map[string]any) {
	extra["name"] = fields.Name
	s.surfaceCall(c.call, name, extra, c.answer)
}

// runViewCall runs the call and gives answer its result. A returned error is a refusal of the call.
func (s *Shell) runViewCall(call viewCallEvent, view *viewState, answer viewAnswer) error {
	unit := s.units[call.Plugin]
	if unit == nil {
		return fmt.Errorf("view call %s: plugin %s is not installed", call.Command, call.Plugin)
	}
	// A service presents nothing, so the calls that present are refused to it (docs/spec/plugins.md#services).
	service := s.isService(call.Surface)
	if service {
		if err := serviceRefusal(call.Command); err != nil {
			return err
		}
	}
	// A tab overlay covers a tab and is not one, so the calls that present a tab are refused to it (docs/spec/plugins.md#tab-overlays).
	if held := s.surfaces.held[call.Surface]; held != nil && held.overlay != nil {
		if err := overlayRefusal(call.Command); err != nil {
			return err
		}
	}
	// The view of a modal is served the calls of a tab view, which keep what a modal shows (docs/spec/plugins.md#presentations).
	if entry := s.shownModal(call.Surface); entry != nil && strings.HasPrefix(call.Command, "tab.") {
		if err := s.runModalTabCall(call, unit, entry, answer); !errors.Is(err, errModalTabState) {
			return err
		}
	}
	c := &viewCallContext{call: call, view: view, unit: unit, answer: answer, service: service}
	// generated:begin viewCalls by scripts/generate-contract.mjs from docs/spec/native-surfaces.md; edit the spec, not this block

	switch call.Command {
	case "tab.state.read":
		return s.answerTabStateRead(c)
	case "tab.state.write":
		return s.answerTabStateWrite(c)
	case "overlay.state.read":
		return s.answerOverlayStateRead(c)
	case "overlay.state.write":
		return s.answerOverlayStateWrite(c)
	case "runtime.native.call":
		return s.answerRuntimeNativeCall(c)
	case "runtime.sidecar.send":
		return s.answerRuntimeSidecarSend(c)
	case "runtime.clipboard.read":
		return s.answerRuntimeClipboardRead(c)
	case "runtime.clipboard.persistPNG":
		return s.answerRuntimeClipboardPersistPNG(c)
	case "runtime.clipboard.writeText":
		return s.answerRuntimeClipboardWriteText(c)
	case "runtime.native.on":
		return s.answerRuntimeNativeOn(c)
	case "runtime.sidecar.on":
		return s.answerRuntimeSidecarOn(c)
	case "runtime.sidecar.onFailure":
		return s.answerRuntimeSidecarOnFailure(c)
	case "runtime.command.register":
		return s.answerRuntimeCommandRegister(c)
	case "runtime.status.watch":
		return s.answerRuntimeStatusWatch(c)
	case "runtime.status.unwatch":
		return s.answerRuntimeStatusUnwatch(c)
	case "runtime.session.watch":
		return s.answerRuntimeSessionWatch(c)
	case "runtime.session.unwatch":
		return s.answerRuntimeSessionUnwatch(c)
	case "runtime.files.watch":
		return s.answerRuntimeFilesWatch(c)
	case "runtime.files.unwatch":
		return s.answerRuntimeFilesUnwatch(c)
	case "runtime.command.run":
		return s.answerRuntimeCommandRun(c)
	case "runtime.data.get":
		return s.answerRuntimeDataGet(c)
	case "runtime.data.set":
		return s.answerRuntimeDataSet(c)
	case "runtime.data.replace":
		return s.answerRuntimeDataReplace(c)
	case "runtime.data.on":
		return s.answerRuntimeDataOn(c)
	case "runtime.links.open":
		return s.answerRuntimeLinksOpen(c)
	case "runtime.program.run":
		return s.answerRuntimeProgramRun(c)
	case "runtime.dialog.open":
		return s.answerRuntimeDialogOpen(c)
	case "runtime.dialog.close":
		return s.answerRuntimeDialogClose(c)
	case "tab.title":
		return s.answerTabTitle(c)
	case "tab.focus":
		return s.answerTabFocus(c)
	case "tab.params":
		return s.answerTabParams(c)
	case "tab.footer":
		return s.answerTabFooter(c)
	case "surface.menu":
		return s.answerSurfaceMenu(c)
	case "tab.directory":
		return s.answerTabDirectory(c)
	case "tab.modified":
		return s.answerTabModified(c)
	case "tab.error":
		return s.answerTabError(c)
	case "tab.notify":
		return s.answerTabNotify(c)
	case "tab.progress":
		return s.answerTabProgress(c)
	case "tab.done":
		return s.answerTabDone(c)
	case "page.notify":
		return s.answerPageNotify(c)
	case "page.progress":
		return s.answerPageProgress(c)
	case "page.done":
		return s.answerPageDone(c)
	case "tab.keep":
		return s.answerTabKeep(c)
	case "runtime.error":
		return s.answerRuntimeError(c)
	case "runtime.shortcuts.read":
		return s.answerRuntimeShortcutsRead(c)
	case "runtime.contributions":
		return s.answerRuntimeContributions(c)
	case "runtime.contributions.fail":
		return s.answerRuntimeContributionsFail(c)
	case "runtime.textSize.read":
		return s.answerRuntimeTextSizeRead(c)
	case "runtime.textSize.on":
		return s.answerRuntimeTextSizeOn(c)
	case "runtime.log.levels.on":
		return s.answerRuntimeLogLevelsOn(c)
	case "runtime.settings.read":
		return s.answerRuntimeSettingsRead(c)
	case "runtime.settings.on":
		return s.answerRuntimeSettingsOn(c)
	case "composition.declaration":
		return s.answerCompositionDeclaration(c)
	case "composition.place":
		return s.answerCompositionPlace(c)
	case "composition.report":
		return s.answerCompositionReport(c)
	case "document.attach":
		return s.answerDocumentAttach(c)
	case "document.load":
		return s.answerDocumentLoad(c)
	case "document.zoom":
		return s.answerDocumentZoom(c)
	case "document.go":
		return s.answerDocumentGo(c)
	case "document.capture":
		return s.answerDocumentCapture(c)
	case "document.boxes":
		return s.answerDocumentBoxes(c)
	case "document.post":
		return s.answerDocumentPost(c)
	case "document.subscribe":
		return s.answerDocumentSubscribe(c)
	case "document.unsubscribe":
		return s.answerDocumentUnsubscribe(c)
	case "document.detach":
		return s.answerDocumentDetach(c)
	case "image.attach":
		return s.answerImageAttach(c)
	case "image.focus":
		return s.answerImageFocus(c)
	case "image.caret":
		return s.answerImageCaret(c)
	case "image.text":
		return s.answerImageText(c)
	case "image.detach":
		return s.answerImageDetach(c)
	case "runtime.theme", "runtime.log.levels":
		return fmt.Errorf("view call %s is not served", call.Command)
	}

	// generated:end viewCalls
	return s.runCommandCall(call, answer)
}

// answerCompositionDeclaration answers the view call composition.declaration (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerCompositionDeclaration(c *viewCallContext) error {
	call := c.call
	unit := c.unit
	answer := c.answer
	service := c.service
	// The view of a service has the composition of the service, a view without regions and overlays.
	if service {
		answer(map[string]any{"kind": "view", "regions": []json.RawMessage{}, "overlays": []string{}}, nil)
		return nil
	}
	// The view of a dialog has the composition of its dialog, with the regions that the dialog declares and no overlays, not the one
	// of the tab surface of its plugin (docs/spec/plugins.md#dialogs).
	if s.dialog != nil && s.dialog.id() == call.Surface && s.dialog.modal == nil {
		var declaration surfaceDeclaration
		if err := json.Unmarshal(s.dialog.surface.composition, &declaration); err != nil {
			return fmt.Errorf("dialog %s of %s: composition: %w", s.dialog.name, s.dialog.plugin, err)
		}
		answer(map[string]any{"kind": declaration.Kind, "regions": nonNil(declaration.Regions), "overlays": []string{}}, nil)
		return nil
	}
	answer(map[string]any{"kind": unit.Declaration.Kind, "regions": nonNil(unit.Declaration.Regions), "overlays": nonNil(unit.Declaration.Overlays)}, nil)
	return nil
}

// answerCompositionPlace answers the view call composition.place (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerCompositionPlace(c *viewCallContext) error {
	call := c.call
	answer := c.answer
	fields, err := viewFields[struct {
		Regions  []json.RawMessage `json:"regions"`
		Overlays []json.RawMessage `json:"overlays"`
	}](call)
	if err != nil {
		return err
	}
	if fields.Regions == nil || fields.Overlays == nil {
		return fmt.Errorf("view call %s requires the arrays regions and overlays", call.Command)
	}
	// The host keeps the last revision of a surface while the surface lives, so a view created again after its process ended
	// places above the revisions of the view before it: the workbench numbers every placement with one increasing number, as the
	// main page of its document does (docs/spec/surface-composition.md#revisions-and-atomicity).
	s.surfaces.compositionRevision++
	s.surfaceCall(call, "compositionPlace", map[string]any{"revision": s.surfaces.compositionRevision, "regions": fields.Regions, "overlays": fields.Overlays}, answer)
	return nil
}

// answerCompositionReport answers the view call composition.report (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerCompositionReport(c *viewCallContext) error {
	call := c.call
	done := c.done
	// A report is the error record of its place, as the report host call of the page records a line, and shows nothing
	// (docs/spec/native-surfaces.md#view-surfaces, regions).
	var line string
	if err := json.Unmarshal(call.Params, &line); err != nil || line == "" {
		return fmt.Errorf("view call %s requires a non-empty text", call.Command)
	}
	s.events.Error(line)
	done()
	return nil
}

// answerRuntimeNativeCall answers the view call runtime.native.call (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerRuntimeNativeCall(c *viewCallContext) error {
	call := c.call
	view := c.view
	unit := c.unit
	answer := c.answer
	return s.runNativeCall(call, view, unit, answer)
}

// answerRuntimeDialogOpen answers the view call runtime.dialog.open (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerRuntimeDialogOpen(c *viewCallContext) error {
	call := c.call
	view := c.view
	unit := c.unit
	answer := c.answer
	return s.openDialog(call, view, unit, answer)
}

// answerRuntimeDialogClose answers the view call runtime.dialog.close (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerRuntimeDialogClose(c *viewCallContext) error {
	call := c.call
	answer := c.answer
	return s.closeDialog(call, answer)
}

// answerRuntimeNativeOn answers the view call runtime.native.on (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerRuntimeNativeOn(c *viewCallContext) error {
	call := c.call
	view := c.view
	done := c.done
	fields, err := viewFields[struct {
		Name string `json:"name"`
	}](call)
	if err != nil {
		return err
	}
	if !viewEvents[fields.Name] {
		return fmt.Errorf("native event %s is not served: the view bridge is internal", fields.Name)
	}
	view.events[fields.Name] = true
	done()
	return nil
}

// answerRuntimeSidecarSend answers the view call runtime.sidecar.send (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerRuntimeSidecarSend(c *viewCallContext) error {
	call := c.call
	view := c.view
	unit := c.unit
	answer := c.answer
	fields, err := viewFields[struct {
		Sidecar string          `json:"sidecar"`
		ID      string          `json:"id"`
		Body    json.RawMessage `json:"body"`
		Cids    json.RawMessage `json:"cids"`
		Grant   *string         `json:"grant"`
	}](call)
	if err != nil {
		return err
	}
	if !declares(unit.Sidecars, fields.Sidecar) {
		return fmt.Errorf("surface %s cannot send to sidecar %s", call.Surface, fields.Sidecar)
	}
	if fields.ID != call.Surface {
		return fmt.Errorf("surface %s cannot send to sidecar surface %s", call.Surface, fields.ID)
	}
	request := map[string]any{"source": call.Surface, "generation": call.Generation, "sidecar": fields.Sidecar, "surface": call.Surface, "body": fields.Body, "cids": []string{}}
	if len(fields.Cids) > 0 {
		request["cids"] = fields.Cids
	}
	// A grant names the folder setting that the request reads through (docs/spec/sidecars.md#folder-grant); none is a project request.
	if fields.Grant != nil {
		if *fields.Grant == "" {
			return fmt.Errorf("surface %s sends an empty grant to sidecar %s", call.Surface, fields.Sidecar)
		}
		request["grant"] = *fields.Grant
	}
	s.calls.withContext(view.ctx).CallInOrder("sidecar:"+fields.Sidecar, "viewSidecarSend", request, answer)
	return nil
}

// answerRuntimeSidecarOn answers the view call runtime.sidecar.on (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerRuntimeSidecarOn(c *viewCallContext) error {
	call := c.call
	view := c.view
	unit := c.unit
	answer := c.answer
	fields, err := viewFields[struct {
		ID      string `json:"id"`
		Sidecar string `json:"sidecar"`
	}](call)
	if err != nil {
		return err
	}
	if fields.ID == "" {
		return fmt.Errorf("view call %s requires a non-empty id", call.Command)
	}
	if !declares(unit.Sidecars, fields.Sidecar) {
		return fmt.Errorf("view call %s: %s declares no sidecar %s", call.Command, call.Plugin, fields.Sidecar)
	}
	s.surfaceCall(call, "viewSidecarRoute", map[string]any{"generation": view.generation, "sidecar": fields.Sidecar, "id": fields.ID, "on": true},
		func(_ any, err error) { answer(nil, err) })
	return nil
}

// answerRuntimeSidecarOnFailure answers the view call runtime.sidecar.onFailure (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerRuntimeSidecarOnFailure(c *viewCallContext) error {
	call := c.call
	view := c.view
	done := c.done
	fields, err := viewFields[struct {
		ID string `json:"id"`
	}](call)
	if err != nil {
		return err
	}
	if fields.ID == "" {
		return fmt.Errorf("view call %s requires a non-empty id", call.Command)
	}
	view.failures[fields.ID] = true
	done()
	return nil
}

// answerRuntimeSettingsRead answers the view call runtime.settings.read (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerRuntimeSettingsRead(c *viewCallContext) error {
	unit := c.unit
	answer := c.answer
	answer(s.viewSettings(unit), nil)
	return nil
}

// answerRuntimeSettingsOn answers the view call runtime.settings.on (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerRuntimeSettingsOn(c *viewCallContext) error {
	call := c.call
	view := c.view
	unit := c.unit
	done := c.done
	text, err := jsonText(s.viewSettings(unit))
	if err != nil {
		return fmt.Errorf("view call %s: %w", call.Command, err)
	}
	view.settings, view.settingValues = true, text
	done()
	return nil
}

// answerRuntimeDataGet answers the view calls runtime.data.get, runtime.data.set, runtime.data.replace, runtime.data.on (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerRuntimeDataGet(c *viewCallContext) error {
	call := c.call
	view := c.view
	unit := c.unit
	answer := c.answer
	return s.runDataCall(call, unit, view, answer)
}

// answerRuntimeDataSet answers the view call runtime.data.set as answerRuntimeDataGet does.
func (s *Shell) answerRuntimeDataSet(c *viewCallContext) error {
	return s.answerRuntimeDataGet(c)
}

// answerRuntimeDataReplace answers the view call runtime.data.replace as answerRuntimeDataGet does.
func (s *Shell) answerRuntimeDataReplace(c *viewCallContext) error {
	return s.answerRuntimeDataGet(c)
}

// answerRuntimeDataOn answers the view call runtime.data.on as answerRuntimeDataGet does.
func (s *Shell) answerRuntimeDataOn(c *viewCallContext) error {
	return s.answerRuntimeDataGet(c)
}

// answerRuntimeTextSizeRead answers the view call runtime.textSize.read (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerRuntimeTextSizeRead(c *viewCallContext) error {
	call := c.call
	view := c.view
	answer := c.answer
	size, err := s.viewTextSize(call.Surface, view)
	if err != nil {
		return err
	}
	view.scale = size
	answer(size, nil)
	return nil
}

// answerRuntimeTextSizeOn answers the view call runtime.textSize.on (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerRuntimeTextSizeOn(c *viewCallContext) error {
	call := c.call
	view := c.view
	done := c.done
	size, err := s.viewTextSize(call.Surface, view)
	if err != nil {
		return err
	}
	view.scale, view.textSize = size, true
	done()
	return nil
}

// answerRuntimeLogLevelsOn answers the view call runtime.log.levels.on (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerRuntimeLogLevelsOn(c *viewCallContext) error {
	view := c.view
	done := c.done
	view.levels = true
	done()
	return nil
}

// answerTabStateRead answers the view call tab.state.read (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerTabStateRead(c *viewCallContext) error {
	call := c.call
	unit := c.unit
	answer := c.answer
	unload := s.unloadOf(call.Surface, unit)
	if unload == nil || s.tabs == nil || s.tabs.states == nil {
		return fmt.Errorf("view call %s: the tab state is not declared", call.Command)
	}
	value, err := readTabState(call.Surface, unload, s.tabs.states)
	if err != nil {
		return err
	}
	answer(value, nil)
	return nil
}

// answerTabStateWrite answers the view call tab.state.write (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerTabStateWrite(c *viewCallContext) error {
	call := c.call
	unit := c.unit
	done := c.done
	unload := s.unloadOf(call.Surface, unit)
	if unload == nil || s.tabs == nil || s.tabs.states == nil {
		return fmt.Errorf("view call %s: the tab state is not declared", call.Command)
	}
	if len(call.Params) > unload.MaxBytes {
		return fmt.Errorf("tab %s state of %d bytes exceeds %d", call.Surface, len(call.Params), unload.MaxBytes)
	}
	state, err := json.Marshal(map[string]json.RawMessage{"format": unload.Format, "value": call.Params})
	if err != nil {
		return err
	}
	s.tabs.states.Write(call.Surface, state)
	done()
	return nil
}

// answerOverlayStateRead answers the view calls overlay.state.read, overlay.state.write (docs/spec/native-surfaces.md#view-call-names).
//
// The overlay state of a tab overlay, which keeps its own entry beside the tab state of its tab (docs/spec/plugins.md#overlay-state).
func (s *Shell) answerOverlayStateRead(c *viewCallContext) error {
	call := c.call
	answer := c.answer
	done := c.done
	return s.runOverlayState(call, done, answer)
}

// answerOverlayStateWrite answers the view call overlay.state.write as answerOverlayStateRead does.
func (s *Shell) answerOverlayStateWrite(c *viewCallContext) error {
	return s.answerOverlayStateRead(c)
}

// answerTabFocus answers the view call tab.focus (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerTabFocus(c *viewCallContext) error {
	call := c.call
	done := c.done
	if err := s.exposedFocus.SetViewFocus(call.Surface, call.Params); err != nil {
		return err
	}
	done()
	return nil
}

// answerTabNotify answers the view call tab.notify (docs/spec/native-surfaces.md#view-call-names).
//
// The notice calls of a tab run the path of core.notices.add, core.notices.progress and core.notices.done
// (docs/spec/notifications.md#plugin-notices).
func (s *Shell) answerTabNotify(c *viewCallContext) error {
	call := c.call
	answer := c.answer
	id, err := s.tabNotify(call.Surface, call.Plugin, call.Params)
	if err != nil {
		return err
	}
	answer(id, nil)
	return nil
}

// answerTabProgress answers the view call tab.progress (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerTabProgress(c *viewCallContext) error {
	call := c.call
	done := c.done
	if _, err := s.noticeProgress(call.Params); err != nil {
		return err
	}
	done()
	return nil
}

// answerTabDone answers the view call tab.done (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerTabDone(c *viewCallContext) error {
	call := c.call
	done := c.done
	if _, err := s.noticeDone(call.Params); err != nil {
		return err
	}
	done()
	return nil
}

// answerPageNotify answers the view call page.notify (docs/spec/native-surfaces.md#view-call-names).
//
// The notice calls of a page give its plugin a notice and run the path of core.notices.add {plugin}
// (docs/spec/notifications.md#plugin-notices).
func (s *Shell) answerPageNotify(c *viewCallContext) error {
	call := c.call
	answer := c.answer
	id, err := s.pageNotify(call.Plugin, call.Params)
	if err != nil {
		return err
	}
	answer(id, nil)
	return nil
}

// answerPageProgress answers the view call page.progress as answerTabProgress does.
func (s *Shell) answerPageProgress(c *viewCallContext) error {
	return s.answerTabProgress(c)
}

// answerPageDone answers the view call page.done as answerTabDone does.
func (s *Shell) answerPageDone(c *viewCallContext) error {
	return s.answerTabDone(c)
}

// answerRuntimeLinksOpen answers the view call runtime.links.open (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerRuntimeLinksOpen(c *viewCallContext) error {
	call := c.call
	answer := c.answer
	text := c.text
	url, err := text()
	if err != nil {
		return err
	}
	if url == "" {
		return fmt.Errorf("view call %s requires a non-empty URL", call.Command)
	}
	s.calls.Call("linkOpen", map[string]string{"url": url}, func(_ any, err error) { answer(nil, err) })
	return nil
}

// answerRuntimeProgramRun answers the view call runtime.program.run (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerRuntimeProgramRun(c *viewCallContext) error {
	call := c.call
	view := c.view
	answer := c.answer
	// A declared program runs with the argument texts; an absent args is an empty list (docs/spec/native-surfaces.md#program-runs).
	fields, err := viewFields[struct {
		Name string          `json:"name"`
		Args json.RawMessage `json:"args"`
	}](call)
	if err != nil {
		return err
	}
	if fields.Name == "" {
		return fmt.Errorf("view call %s requires a non-empty name", call.Command)
	}
	args := []string{}
	if fields.Args != nil {
		if err := json.Unmarshal(fields.Args, &args); err != nil || args == nil {
			return fmt.Errorf("view call %s args must be an array of texts", call.Command)
		}
	}
	if pending := view.pending[call.ID]; pending != nil {
		pending.program = true
	}
	s.calls.Call("programRun", map[string]any{"surface": call.Surface, "id": call.ID, "name": fields.Name, "args": args}, func(value any, err error) { answer(value, err) })
	return nil
}

// answerRuntimeFilesWatch answers the view calls runtime.files.watch, runtime.files.unwatch (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerRuntimeFilesWatch(c *viewCallContext) error {
	call := c.call
	answer := c.answer
	// The file watches of the view document of the call (docs/spec/native-surfaces.md#file-watches): the workbench checks the form of
	// the call, and the host checks the paths, watches them for the source generation of the call and posts each change itself.
	request, err := fileWatchRequest(call)
	if err != nil {
		return err
	}
	host := "filesWatch"
	if call.Command == "runtime.files.unwatch" {
		host = "filesUnwatch"
	}
	s.calls.Call(host, request, func(value any, err error) { answer(value, err) })
	return nil
}

// answerRuntimeFilesUnwatch answers the view call runtime.files.unwatch as answerRuntimeFilesWatch does.
func (s *Shell) answerRuntimeFilesUnwatch(c *viewCallContext) error {
	return s.answerRuntimeFilesWatch(c)
}

// answerRuntimeClipboardRead answers the view call runtime.clipboard.read (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerRuntimeClipboardRead(c *viewCallContext) error {
	call := c.call
	answer := c.answer
	text := c.text
	return s.readClipboard(call, text, answer)
}

// answerRuntimeClipboardWriteText answers the view call runtime.clipboard.writeText (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerRuntimeClipboardWriteText(c *viewCallContext) error {
	answer := c.answer
	text := c.text
	value, err := text()
	if err != nil {
		return err
	}
	s.calls.Call("clipboardWriteText", value, func(_ any, err error) { answer(nil, err) })
	return nil
}

// answerRuntimeClipboardPersistPNG answers the view call runtime.clipboard.persistPNG (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerRuntimeClipboardPersistPNG(c *viewCallContext) error {
	call := c.call
	answer := c.answer
	fields, err := viewFields[struct {
		Binary string `json:"binary"`
	}](call)
	if err != nil {
		return err
	}
	if !binaryID.MatchString(fields.Binary) {
		return fmt.Errorf("view call %s requires binary, the id of an upload to the binary path of the view", call.Command)
	}
	s.surfaceCall(call, "clipboardPersistViewPNG", map[string]any{"binary": fields.Binary}, func(value any, err error) {
		if err != nil {
			answer(nil, err)
			return
		}
		persisted, err := decode[struct {
			Path string `json:"path"`
		}](value)
		if err == nil && persisted.Path == "" {
			err = fmt.Errorf("view call %s: the clipboard PNG persistence reply of the host is invalid", call.Command)
		}
		if err != nil {
			answer(nil, err)
			return
		}
		answer(map[string]string{"path": persisted.Path, "shellQuotedPath": "'" + strings.ReplaceAll(persisted.Path, "'", `'\''`) + "'"}, nil)
	})
	return nil
}

// answerRuntimeCommandRegister answers the view call runtime.command.register (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerRuntimeCommandRegister(c *viewCallContext) error {
	call := c.call
	view := c.view
	answer := c.answer
	fields, err := viewFields[struct {
		Name string `json:"name"`
	}](call)
	if err != nil {
		return err
	}
	if fields.Name == "" {
		return fmt.Errorf("view call %s requires a non-empty name", call.Command)
	}
	if view.commands[fields.Name] {
		return fmt.Errorf("command %s is already registered", fields.Name)
	}
	// The registry checks the declaration and the owner, then the host records the registration.
	if err := s.registry.Registered(SurfaceRegistered{Surface: call.Surface, Kind: "command", Name: fields.Name}); err != nil {
		return err
	}
	view.commands[fields.Name] = true
	s.surfaceCall(call, "exposureRegister", map[string]any{"kind": "command", "name": fields.Name}, func(_ any, err error) {
		if err != nil {
			delete(view.commands, fields.Name)
		}
		answer(nil, err)
	})
	return nil
}

// answerRuntimeCommandRun answers the view call runtime.command.run (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerRuntimeCommandRun(c *viewCallContext) error {
	call := c.call
	answer := c.answer
	fields, err := viewFields[struct {
		Name    string          `json:"name"`
		Surface string          `json:"surface"`
		Params  json.RawMessage `json:"params"`
	}](call)
	if err != nil {
		return err
	}
	// A command of the plugin, or a declared command of a dependency or of the plugin that a category setting names, runs on a
	// named surface of its owner (docs/spec/native-surfaces.md#view-surfaces).
	owner := firstPart(fields.Name, ".")
	other := owner != call.Plugin && owner != "" && s.reaches(call.Plugin, owner)
	if owner != call.Plugin && !other {
		return fmt.Errorf("view call %s %s is not a command of %s", call.Command, fields.Name, call.Plugin)
	}
	if other {
		declared, err := s.declaresCommand(owner, fields.Name)
		if err != nil {
			return err
		}
		if !declared {
			return fmt.Errorf("view call %s %s is not a declared command", call.Command, fields.Name)
		}
	}
	if held := s.surfaces.held[fields.Surface]; held == nil || held.tab.Plugin != owner {
		return fmt.Errorf("view call %s surface %s is not a surface of %s", call.Command, fields.Surface, owner)
	}
	s.registry.RunOwned(fields.Name, fields.Params, call.Cids, owner, fields.Surface, "", surfaceCaller(call.Surface), answer)
	return nil
}

// answerRuntimeStatusWatch answers the view calls runtime.status.watch, runtime.status.unwatch (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerRuntimeStatusWatch(c *viewCallContext) error {
	call := c.call
	view := c.view
	answer := c.answer
	done := c.done
	fields, err := viewFields[struct {
		Name    string  `json:"name"`
		Surface *string `json:"surface"`
	}](call)
	if err != nil {
		return err
	}
	if fields.Name == "" {
		return fmt.Errorf("view call %s requires a non-empty name", call.Command)
	}
	if owner := ownerOf(fields.Name); owner != "core" && owner != call.Plugin && !s.reaches(call.Plugin, owner) {
		return fmt.Errorf("view call %s %s is neither a core status nor a status of %s or of its dependencies", call.Command, fields.Name, call.Plugin)
	}
	// A status that reads the surface of its request has no value without one, so the watch is refused as the page refuses it.
	if fields.Surface == nil && call.Command == "runtime.status.watch" && s.registry.ReadsSurface(fields.Name) {
		return fmt.Errorf("status.watch for %s requires a surface", fields.Name)
	}
	if fields.Surface != nil || registeredBySurface("status", fields.Name) {
		return s.observeForView(call, view, fields.Name, fields.Surface, answer)
	}
	if call.Command == "runtime.status.unwatch" {
		delete(view.statuses, fields.Name)
		done()
		return nil
	}
	if !s.options.Declared.Statuses[fields.Name] {
		return fmt.Errorf("view call %s %s is not a declared status", call.Command, fields.Name)
	}
	view.statuses[fields.Name] = ""
	done()
	s.pushStatuses()
	return nil
}

// answerRuntimeStatusUnwatch answers the view call runtime.status.unwatch as answerRuntimeStatusWatch does.
func (s *Shell) answerRuntimeStatusUnwatch(c *viewCallContext) error {
	return s.answerRuntimeStatusWatch(c)
}

// answerRuntimeSessionWatch answers the view calls runtime.session.watch, runtime.session.unwatch (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerRuntimeSessionWatch(c *viewCallContext) error {
	call := c.call
	view := c.view
	answer := c.answer
	fields, err := viewFields[struct {
		Session string `json:"session"`
	}](call)
	if err != nil {
		return err
	}
	if fields.Session == "" {
		return fmt.Errorf("view call %s requires a non-empty session", call.Command)
	}
	if call.Command == "runtime.session.unwatch" {
		s.unwatchScreen(view, fields.Session, answer)
	} else {
		s.watchScreen(call.Surface, view, fields.Session, answer)
	}
	return nil
}

// answerRuntimeSessionUnwatch answers the view call runtime.session.unwatch as answerRuntimeSessionWatch does.
func (s *Shell) answerRuntimeSessionUnwatch(c *viewCallContext) error {
	return s.answerRuntimeSessionWatch(c)
}

// answerRuntimeContributions answers the view call runtime.contributions (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerRuntimeContributions(c *viewCallContext) error {
	call := c.call
	answer := c.answer
	fields, err := viewFields[struct {
		Point string `json:"point"`
	}](call)
	if err != nil {
		return err
	}
	items, err := s.contributions.Of(call.Plugin, fields.Point)
	if err != nil {
		return err
	}
	answer(viewContributions(items), nil)
	return nil
}

// answerRuntimeContributionsFail answers the view call runtime.contributions.fail (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerRuntimeContributionsFail(c *viewCallContext) error {
	call := c.call
	done := c.done
	fields, err := viewFields[struct {
		Point  string `json:"point"`
		Plugin string `json:"plugin"`
		Index  int    `json:"index"`
		Reason string `json:"reason"`
	}](call)
	if err != nil {
		return err
	}
	if fields.Reason == "" {
		return fmt.Errorf("view call %s requires a non-empty reason", call.Command)
	}
	items, err := s.contributions.Of(call.Plugin, fields.Point)
	if err != nil {
		return err
	}
	for _, item := range items {
		if item.Plugin == fields.Plugin && item.Index == fields.Index {
			item.Fail(errors.New(fields.Reason))
			done()
			return nil
		}
	}
	return fmt.Errorf("view call %s: %s has no connected item %d of %s", call.Command, fields.Point, fields.Index, fields.Plugin)
}

// answerSurfaceMenu answers the view call surface.menu (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerSurfaceMenu(c *viewCallContext) error {
	call := c.call
	unit := c.unit
	answer := c.answer
	fields, err := viewFields[struct {
		X *float64 `json:"x"`
		Y *float64 `json:"y"`
	}](call)
	if err != nil {
		return err
	}
	if fields.X == nil || fields.Y == nil {
		return fmt.Errorf("view call %s requires x and y as finite numbers", call.Command)
	}
	held := s.surfaces.held[call.Surface]
	if !unit.Menu || held == nil {
		answer(false, nil)
		return nil
	}
	params, err := json.Marshal(map[string]any{"surface": call.Surface, "x": held.box.X + *fields.X, "y": held.box.Y + *fields.Y})
	if err != nil {
		return err
	}
	s.registry.RunLater("core.surface.menu", params, func(_ any, err error) { answer(true, err) })
	return nil
}

// answerRuntimeShortcutsRead answers the view call runtime.shortcuts.read (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerRuntimeShortcutsRead(c *viewCallContext) error {
	answer := c.answer
	rows := []map[string]string{}
	for _, row := range s.options.Declared.Shortcuts {
		if row.Owner == "workbench" || row.Owner == "view" {
			rows = append(rows, map[string]string{"key": row.Key, "owner": row.Owner, "command": row.Command})
		}
	}
	answer(rows, nil)
	return nil
}

// answerRuntimeError answers the view call runtime.error (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerRuntimeError(c *viewCallContext) error {
	call := c.call
	done := c.done
	fields, err := viewFields[struct {
		Where string `json:"where"`
		Text  string `json:"text"`
	}](call)
	if err != nil {
		return err
	}
	if !errorPlace.MatchString(fields.Where) || strings.Contains(fields.Where, ": ") {
		return fmt.Errorf(`view call %s requires a non-empty where without a control character or ": "`, call.Command)
	}
	if fields.Text == "" {
		return fmt.Errorf("view call %s requires a non-empty text", call.Command)
	}
	s.options.Report(fmt.Sprintf("surface %s %s: %s", call.Surface, fields.Where, fields.Text))
	done()
	return nil
}

// answerTabParams answers the view call tab.params (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerTabParams(c *viewCallContext) error {
	call := c.call
	done := c.done
	// A view of a tab replaces the params of its own tab (docs/spec/plugins.md#pluginjson).
	var fields map[string]json.RawMessage
	err := json.Unmarshal(call.Params, &fields)
	if _, named := fields["params"]; err != nil || len(fields) != 1 || !named {
		return fmt.Errorf("view call %s takes only params", call.Command)
	}
	// The kind of the surface comes from the surface that the window holds, not from the form of its id: a section or a dialog has
	// no tab.
	if held := s.surfaces.held[call.Surface]; held != nil && (held.section != nil || held.dialog != nil) {
		return fmt.Errorf("view call %s is served to a tab only", call.Command)
	}
	if err := s.replaceTabParams(call.Surface, fields["params"]); err != nil {
		return err
	}
	done()
	return nil
}

// answerTabTitle answers the view calls tab.title, tab.footer, tab.directory, tab.error (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerTabTitle(c *viewCallContext) error {
	call := c.call
	done := c.done
	text := c.text
	value, err := text()
	if err != nil {
		return err
	}
	// null removes the report; a text is checked against the limit of its report (docs/spec/plugins.md#tab-reports).
	if call.Command != "tab.directory" && strings.TrimSpace(string(call.Params)) != "null" {
		if err := checkTabReport(call.Command, value); err != nil {
			return err
		}
	}
	report := s.report(call.Surface)
	if call.Command == "tab.title" && s.tabs != nil {
		s.tabs.states.CacheLabel(call.Surface, call.Plugin, &value)
	}
	field := map[string]*string{"tab.title": &report.Title, "tab.footer": &report.Footer, "tab.directory": &report.Directory,
		"tab.error": &report.Error}[call.Command]
	if call.Command == "tab.error" {
		report.errorDetail = ""
	}
	if *field != value {
		*field = value
		s.options.Invalidate()
	}
	done()
	return nil
}

// answerTabFooter answers the view call tab.footer as answerTabTitle does.
func (s *Shell) answerTabFooter(c *viewCallContext) error {
	return s.answerTabTitle(c)
}

// answerTabDirectory answers the view call tab.directory as answerTabTitle does.
func (s *Shell) answerTabDirectory(c *viewCallContext) error {
	return s.answerTabTitle(c)
}

// answerTabError answers the view call tab.error as answerTabTitle does.
func (s *Shell) answerTabError(c *viewCallContext) error {
	return s.answerTabTitle(c)
}

// answerTabModified answers the view call tab.modified (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerTabModified(c *viewCallContext) error {
	call := c.call
	done := c.done
	var modified bool
	if err := json.Unmarshal(call.Params, &modified); err != nil {
		return fmt.Errorf("view call %s requires a boolean", call.Command)
	}
	if report := s.report(call.Surface); report.Modified != modified {
		report.Modified = modified
		s.options.Invalidate()
	}
	done()
	return nil
}

// answerTabKeep answers the view call tab.keep (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerTabKeep(c *viewCallContext) error {
	call := c.call
	done := c.done
	fields, err := viewFields[struct {
		Reason string `json:"reason"`
		On     bool   `json:"on"`
	}](call)
	if err != nil {
		return err
	}
	// busy is the only reason that a view reports; a modified tab keeps itself through tab.modified (docs/spec/plugins.md#memory-saver).
	if fields.Reason != "busy" {
		return fmt.Errorf("unknown keep reason: %s", fields.Reason)
	}
	if fields.On {
		s.report(call.Surface).Keeps[fields.Reason] = true
	} else {
		delete(s.report(call.Surface).Keeps, fields.Reason)
	}
	done()
	return nil
}

// answerDocumentAttach answers the view call document.attach (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerDocumentAttach(c *viewCallContext) error {
	fields, err := regionCall(c.call)
	if err != nil {
		return err
	}
	call := c.call
	answer := c.answer
	s.attachDocument(call, fields.Name, answer)
	return nil
}

// answerDocumentLoad answers the view call document.load (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerDocumentLoad(c *viewCallContext) error {
	fields, err := regionCall(c.call)
	if err != nil {
		return err
	}
	s.documentCall(c, fields, "documentLoad", map[string]any{"url": fields.URL})
	return nil
}

// answerDocumentZoom answers the view call document.zoom (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerDocumentZoom(c *viewCallContext) error {
	fields, err := regionCall(c.call)
	if err != nil {
		return err
	}
	s.documentCall(c, fields, "documentZoom", map[string]any{"zoom": fields.Zoom})
	return nil
}

// answerDocumentGo answers the view call document.go (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerDocumentGo(c *viewCallContext) error {
	fields, err := regionCall(c.call)
	if err != nil {
		return err
	}
	extra := map[string]any{"action": fields.Action}
	if len(fields.Offset) > 0 {
		extra["offset"] = fields.Offset
	}
	s.documentCall(c, fields, "documentGo", extra)
	return nil
}

// answerDocumentBoxes answers the view call document.boxes (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerDocumentBoxes(c *viewCallContext) error {
	fields, err := regionCall(c.call)
	if err != nil {
		return err
	}
	s.documentCall(c, fields, "documentBoxes", map[string]any{"selector": fields.Selector, "properties": fields.Properties})
	return nil
}

// answerDocumentCapture answers the view call document.capture (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerDocumentCapture(c *viewCallContext) error {
	fields, err := regionCall(c.call)
	if err != nil {
		return err
	}
	s.documentCall(c, fields, "documentCapture", map[string]any{"options": fields.Options})
	return nil
}

// answerDocumentPost answers the view call document.post (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerDocumentPost(c *viewCallContext) error {
	fields, err := regionCall(c.call)
	if err != nil {
		return err
	}
	s.documentCall(c, fields, "documentPost", map[string]any{"message": fields.Message})
	return nil
}

// answerDocumentSubscribe answers the view call document.subscribe (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerDocumentSubscribe(c *viewCallContext) error {
	fields, err := regionCall(c.call)
	if err != nil {
		return err
	}
	call := c.call
	answer := c.answer
	extra := map[string]any{"document": fields.Name, "stream": fields.Stream}
	s.surfaceCall(call, "documentSubscribe", extra, func(value any, err error) {
		if err != nil {
			answer(nil, err)
			return
		}
		reply, err := decode[struct {
			Handle *uint64 `json:"handle"`
		}](value)
		if err == nil && reply.Handle == nil {
			err = fmt.Errorf("document.subscribe %s: the host reply has no handle", fields.Name)
		}
		if err != nil {
			answer(nil, err)
			return
		}
		answer(*reply.Handle, nil)
	})
	return nil
}

// answerDocumentUnsubscribe answers the view call document.unsubscribe (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerDocumentUnsubscribe(c *viewCallContext) error {
	fields, err := regionCall(c.call)
	if err != nil {
		return err
	}
	s.documentCall(c, fields, "documentUnsubscribe", map[string]any{"handle": fields.Handle})
	return nil
}

// answerDocumentDetach answers the view call document.detach (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerDocumentDetach(c *viewCallContext) error {
	fields, err := regionCall(c.call)
	if err != nil {
		return err
	}
	call := c.call
	// The region leaves the region record when the host answers its detach; a refused detach keeps it, because the host still
	// holds the region (docs/spec/native-surfaces.md#view-surfaces, regions).
	s.surfaceCall(call, "documentDetach", map[string]any{"document": fields.Name}, func(value any, err error) {
		if err == nil {
			delete(s.surfaces.documents[call.Surface], fields.Name)
		}
		c.answer(value, err)
	})
	return nil
}

// answerImageAttach answers the view call image.attach (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerImageAttach(c *viewCallContext) error {
	fields, err := regionCall(c.call)
	if err != nil {
		return err
	}
	s.imageCall(c, fields, "imageAttach", map[string]any{"sidecar": fields.Sidecar})
	return nil
}

// answerImageFocus answers the view call image.focus (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerImageFocus(c *viewCallContext) error {
	fields, err := regionCall(c.call)
	if err != nil {
		return err
	}
	s.imageCall(c, fields, "imageFocus", map[string]any{})
	return nil
}

// answerImageCaret answers the view call image.caret (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerImageCaret(c *viewCallContext) error {
	fields, err := regionCall(c.call)
	if err != nil {
		return err
	}
	s.imageCall(c, fields, "imageCaret", map[string]any{"x": fields.X, "y": fields.Y, "width": fields.Width, "height": fields.Height})
	return nil
}

// answerImageText answers the view call image.text (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerImageText(c *viewCallContext) error {
	fields, err := regionCall(c.call)
	if err != nil {
		return err
	}
	s.imageCall(c, fields, "imageText", map[string]any{"text": fields.Text})
	return nil
}

// answerImageDetach answers the view call image.detach (docs/spec/native-surfaces.md#view-call-names).
func (s *Shell) answerImageDetach(c *viewCallContext) error {
	fields, err := regionCall(c.call)
	if err != nil {
		return err
	}
	// A detach that a view asks keeps the seat of its surface: the surface stands while the detach runs, and only the detaches
	// that the start of the workbench names hold a surface out of the placement (docs/spec/native-surfaces.md#view-surfaces).
	s.imageCall(c, fields, "imageDetach", map[string]any{})
	return nil
}

// runCommandCall runs the command that names a call: a core command, a command that the view registered, or a command that a plugin
// in the dependencies of the plugin or the plugin that a category setting of the plugin names declares, under that plugin. Any other
// name is refused as not routed, as runCommandCall of packages/plugin-api/command-route.js refuses it.
func (s *Shell) runCommandCall(call viewCallEvent, answer viewAnswer) error {
	owner, _, dotted := strings.Cut(call.Command, ".")
	switch {
	case !dotted, owner == "tab", owner == "runtime":
		// A call that no row of the view call names table names is not routed (docs/spec/native-surfaces.md#view-call-names).
		return fmt.Errorf("view call %s is not routed", call.Command)
	case owner == "core":
		s.registry.RunLaterOn(call.Command, call.Params, call.Surface, answer)
		return nil
	case owner == call.Plugin:
		s.registry.RunOwned(call.Command, call.Params, call.Cids, call.Plugin, "", call.Surface, surfaceCaller(call.Surface), answer)
		return nil
	case s.reaches(call.Plugin, owner):
		// A dependency, and the plugin that a category setting of the plugin names, give the views of the plugin only the commands that
		// they declare (docs/spec/plugins.md#pluginjson, docs/spec/plugins.md#plugin-categories).
		declared, err := s.declaresCommand(owner, call.Command)
		if err != nil {
			return err
		}
		if !declared {
			return fmt.Errorf("view call %s is not a declared command", call.Command)
		}
		s.registry.RunOwned(call.Command, call.Params, call.Cids, owner, "", call.Surface, surfaceCaller(call.Surface), answer)
		return nil
	}
	return fmt.Errorf("view call %s is not routed", call.Command)
}

// runViewCommand sends a command that the view of surface registered to that view. The reply arrives as the event view-reply, and
// the post may instead settle the command, for a view whose source was replaced. The command has no time limit: the reply, the
// post that settles it or the end of the view ends it (docs/spec/exposure.md, command timeout).
func (s *Shell) runViewCommand(surface string, view *viewState, name string, params, cids, caller json.RawMessage, answer viewAnswer) {
	s.surfaces.command++
	id := s.surfaces.command
	ended := false
	settle := func(result any, err error) {
		if ended {
			return
		}
		ended = true
		delete(view.requests, id)
		view.ended = append(view.ended, id)
		if len(view.ended) > endedCallsKept {
			view.ended = view.ended[1:]
		}
		s.processes.closeCall(id)
		s.options.Invalidate()
		answer(result, err)
	}
	view.requests[id] = settle
	s.processes.openCall(id, view.plugin)
	s.options.Invalidate()
	request := map[string]any{"surface": surface, "generation": view.generation, "id": id, "command": name, "params": rawOrNull(params), "caller": caller}
	if len(cids) > 0 {
		request["cids"] = cids
	}
	s.calls.CallInOrder("view:"+surface, "viewRequest", request, func(value any, err error) {
		if err != nil {
			settle(nil, err)
			return
		}
		disposition, err := decode[*struct {
			Cancelled        bool     `json:"cancelled"`
			SourceGeneration *float64 `json:"sourceGeneration"`
		}](value)
		switch {
		case err == nil && disposition == nil:
		case err == nil && disposition.Cancelled && disposition.SourceGeneration != nil && *disposition.SourceGeneration >= 1:
			settle(value, nil)
		default:
			settle(nil, errors.New("native command post returned an invalid disposition"))
		}
	})
}

// viewReplied receives the reply of a view to a command, the event view-reply.
func (s *Shell) viewReplied(data []any) {
	if len(data) != 1 {
		return
	}
	reply, err := decode[struct {
		Surface string          `json:"surface"`
		ID      uint64          `json:"id"`
		Result  json.RawMessage `json:"result"`
		Error   *Refusal        `json:"error"`
	}](data[0])
	if err != nil {
		s.fail(fmt.Errorf("view reply: %w", err))
		return
	}
	view := s.surfaces.views[reply.Surface]
	if view == nil {
		return
	}
	if view.requests[reply.ID] == nil {
		if !slices.Contains(view.ended, reply.ID) {
			s.fail(fmt.Errorf("call reply %d has no matching request", reply.ID))
			return
		}
		s.processes.loss(view.plugin).LateReplies++
		s.options.Invalidate()
		return
	}
	if reply.Error != nil {
		view.requests[reply.ID](nil, reply.Error)
		return
	}
	view.requests[reply.ID](reply.Result, nil)
}

// viewExposure answers a request that the host forwarded to a surface, and tells whether the request is one. A command that the view
// registered runs in the view, and any other request goes to the view that subscribed to the requests.
func (s *Shell) viewExposure(data []any) bool {
	if len(data) != 1 {
		return false
	}
	request, err := decode[struct {
		ID      uint64 `json:"id"`
		Method  string `json:"method"`
		Surface string `json:"surface"`
		Params  struct {
			Name   string          `json:"name"`
			Params json.RawMessage `json:"params"`
			Cids   json.RawMessage `json:"cids"`
			Caller json.RawMessage `json:"caller"`
		} `json:"params"`
	}](data[0])
	if err != nil || request.Surface == "" {
		return false
	}
	answer := func(result any, err error) { s.requests.ReplyFor(request.Surface, request.ID, result, err) }
	if view := s.surfaces.views[request.Surface]; view != nil && request.Method == "command.run" && view.commands[request.Params.Name] {
		s.runViewCommand(request.Surface, view, request.Params.Name, request.Params.Params, request.Params.Cids, request.Params.Caller, answer)
		return true
	}
	if !s.viewEvent("exposure-request", data) {
		answer(nil, Refuse(Gone, "surface %s does not answer %s", request.Surface, request.Method))
	}
	return true
}

// viewSettings returns the values of the settings of a plugin.
func (s *Shell) viewSettings(unit *installedUnit) map[string]any {
	values := make(map[string]any, len(unit.Settings))
	for _, local := range unit.Settings {
		values[local] = s.settings.Value(unit.ID + "." + local)
	}
	return values
}

// surfaceTextSize returns the text scale of the surface: the frame factor multiplied by the factor of its card, the card of the covered
// tab for a tab overlay, the frame factor for the tab of a layer without a home and its overlays, and false for a tab of a space off the
// screen, which has no card.
func (s *Shell) surfaceTextSize(surface string) (float64, bool) {
	// A section and the open dialog surface, a shown modal included, are in no card and read the frame factor (docs/spec/text-size.md).
	if held := s.surfaces.held[surface]; held != nil && (held.section != nil || held.dialog != nil) {
		return s.text.Frame(), true
	}
	// A tab overlay has the text scale of the tab that it covers (docs/spec/plugins.md#tab-overlays), and the tab of a layer without a
	// home is in no card and reads the frame factor (docs/spec/text-size.md).
	tab := s.tabOfSurface(surface)
	if slices.ContainsFunc(s.looseLayers, func(layer layout.Tab) bool { return layer.ID == tab }) {
		return s.text.Frame(), true
	}
	card := s.cardOfTab(tab)
	if card == "" {
		return 0, false
	}
	return s.text.Effective(card), true
}

// viewTextSize returns the text scale that view reads: a view of a space off the screen keeps the scale it last had, and one that has read
// none yet starts with the frame factor of now and the factor of its card (docs/spec/text-size.md).
func (s *Shell) viewTextSize(surface string, view *viewState) (float64, error) {
	if size, shown := s.surfaceTextSize(surface); shown {
		return size, nil
	}
	if view.scale != 0 {
		return view.scale, nil
	}
	if size, stored := s.storedTextSize(surface); stored {
		return size, nil
	}
	return 0, fmt.Errorf("surface %s is not in the layout", surface)
}

// storedTextSize returns the text scale of a tab of a space off the screen, which reads the factor of its stored card, and of a tab
// overlay of such a tab; the tab of a stored layer without a home and its overlays read the frame factor (docs/spec/text-size.md).
func (s *Shell) storedTextSize(surface string) (float64, bool) {
	surface = s.tabOfSurface(surface)
	for _, project := range s.projects {
		if !s.windowProjects[project.ID] {
			continue
		}
		for _, space := range project.Spaces {
			var stored storedLayout
			if (project.ID == s.active && space.ID == project.ActiveSpaceID) || json.Unmarshal(space.Layout, &stored) != nil {
				continue // silent: the memory saver reports a stored layout that does not read.
			}
			if slices.ContainsFunc(stored.Layers, func(layer layout.Tab) bool { return layer.ID == surface }) {
				return s.text.Frame(), true
			}
			cards, err := stored.State.Cards()
			if err != nil {
				continue // silent: the memory saver reports a stored layout that does not read.
			}
			for _, card := range cards {
				data, err := layout.DecodeCardData(card.Data)
				if err != nil || data == nil {
					continue // silent: a place card has no tabs, and the shell refuses a stored card that does not read when it loads the space.
				}
				for _, tab := range data.TabList() {
					if tab.ID == surface {
						return s.text.Frame() * data.CardTextSize(), true
					}
				}
			}
		}
	}
	return 0, false
}

// unloadOf returns the declaration of unload of the surface: a section surface has the declaration of its section, and a tab that of its plugin.
func (s *Shell) unloadOf(surface string, unit *installedUnit) *surfaceUnload {
	if held := s.surfaces.held[surface]; held != nil && held.section != nil {
		return held.unload
	}
	return unit.Unload
}

// readTabState returns the value of the state of the tab: null without one, and a state of another format is refused.
func readTabState(tab string, unload *surfaceUnload, states *TabStates) (any, error) {
	return readStoredState(tab, "tab "+tab, unload, states)
}

// readStoredState returns the value of the state of the entry id of the tab state store: null without one, and a state of another format
// is refused. owner names the surface in the errors.
func readStoredState(id, owner string, declaration *surfaceUnload, states *TabStates) (any, error) {
	entry, _ := states.Entry(id) // silent: a surface without an entry reads null, as a surface without a state.
	if len(entry.State) == 0 {
		return nil, nil
	}
	var stored struct {
		Format json.RawMessage `json:"format"`
		Value  json.RawMessage `json:"value"`
	}
	if err := json.Unmarshal(entry.State, &stored); err != nil {
		return nil, fmt.Errorf("%s state: %w", owner, err)
	}
	if string(stored.Format) != string(declaration.Format) {
		return nil, fmt.Errorf("%s state format %s is not %s", owner, stored.Format, declaration.Format)
	}
	return stored.Value, nil
}

// runOverlayState answers overlay.state.read and overlay.state.write of a tab overlay that declares state from the entry of its surface
// id in the tab state store (docs/spec/plugins.md#overlay-state). Another surface kind and an overlay without state are refused.
func (s *Shell) runOverlayState(call viewCallEvent, done func(), answer viewAnswer) error {
	held := s.surfaces.held[call.Surface]
	if held == nil || held.overlay == nil {
		return fmt.Errorf("view call %s is served to a tab overlay only", call.Command)
	}
	_, overlay := s.declaredOverlay(held.overlay.Overlay)
	if overlay == nil || overlay.State == nil || s.tabs == nil || s.tabs.states == nil {
		return fmt.Errorf("view call %s: the overlay state is not declared", call.Command)
	}
	owner := "tab overlay " + call.Surface
	if call.Command == "overlay.state.read" {
		value, err := readStoredState(call.Surface, owner, overlay.State, s.tabs.states)
		if err != nil {
			return err
		}
		answer(value, nil)
		return nil
	}
	if len(call.Params) > overlay.State.MaxBytes {
		return fmt.Errorf("%s state of %d bytes exceeds %d", owner, len(call.Params), overlay.State.MaxBytes)
	}
	state, err := json.Marshal(map[string]json.RawMessage{"format": overlay.State.Format, "value": call.Params})
	if err != nil {
		return err
	}
	s.tabs.states.Write(call.Surface, state)
	done()
	return nil
}

// readClipboard answers the call runtime.clipboard.read. A PNG travels through the binary store of the view.
func (s *Shell) readClipboard(call viewCallEvent, text func() (string, error), answer viewAnswer) error {
	kind, err := text()
	if err != nil {
		return err
	}
	switch kind {
	case "png":
		s.surfaceCall(call, "clipboardReadViewPNG", map[string]any{"userInitiated": true}, func(value any, err error) {
			if err != nil {
				answer(nil, err)
				return
			}
			png, err := decode[struct {
				Present bool   `json:"present"`
				Type    string `json:"type"`
				Binary  string `json:"binary"`
			}](value)
			switch {
			case err != nil:
				answer(nil, err)
			case png.Type == "png" && !png.Present:
				answer(nil, nil)
			case png.Type != "png" || !binaryID.MatchString(png.Binary):
				answer(nil, fmt.Errorf("view call %s png: the clipboard png reply of the host is invalid", call.Command))
			default:
				answer(png, nil)
			}
		})
	case "text", "fileURLs":
		s.calls.Call("clipboardRead", map[string]any{"type": kind, "userInitiated": true}, func(value any, err error) {
			if err != nil {
				answer(nil, err)
				return
			}
			read, err := decode[struct {
				Present bool            `json:"present"`
				Type    string          `json:"type"`
				Text    json.RawMessage `json:"text"`
				URLs    json.RawMessage `json:"urls"`
			}](value)
			switch {
			case err != nil:
				answer(nil, err)
			case read.Type != kind:
				answer(nil, fmt.Errorf("clipboard response type mismatch for %s", kind))
			case !read.Present:
				answer(nil, nil)
			case kind == "text":
				answer(read.Text, nil)
			default:
				answer(read.URLs, nil)
			}
		})
	default:
		return fmt.Errorf("view call %s %s is not served", call.Command, kind)
	}
	return nil
}

// viewContributions returns the connected items as a view reads them: the module of an item comes from the core root.
func viewContributions(items []ConnectedItem) []map[string]any {
	listed := make([]map[string]any, len(items))
	for i, item := range items {
		listed[i] = map[string]any{"plugin": item.Plugin, "index": item.Index, "item": item.Item, "module": coreRoot + item.Module, "folder": item.Folder}
	}
	return listed
}

// observeForView starts or ends the watch of a view on a status that surfaces hold. An unwatch ends only a watch of this view, so its
// surface is not checked: the surface can close before the view unwatches it. The status event carries the surface only when the
// watch names one.
func (s *Shell) observeForView(call viewCallEvent, view *viewState, name string, surface *string, answer viewAnswer) error {
	key := name
	if surface != nil {
		key = observeKey(name, *surface)
	}
	if call.Command == "runtime.status.unwatch" {
		if stop := view.observed[key]; stop != nil {
			delete(view.observed, key)
			stop()
		}
		answer(nil, nil)
		return nil
	}
	// A status of a dependency or of the plugin that a category setting names is followed on a surface of that plugin; every other
	// status on a surface of the plugin of the view.
	holder := call.Plugin
	if owner := ownerOf(name); owner != "core" && owner != call.Plugin {
		holder = owner
	}
	if surface != nil && (*surface == "" || s.surfacePlugin(*surface) != holder) {
		return fmt.Errorf("view call %s surface %s is not a surface of %s", call.Command, *surface, holder)
	}
	if !s.registry.isDeclared("status", name) {
		return fmt.Errorf("view call %s %s is not a declared status", call.Command, name)
	}
	if view.observed[key] == nil {
		push := func(value any) {
			data := map[string]any{"name": name, "value": value}
			if surface != nil {
				data["surface"] = *surface
			}
			s.pushView(call.Surface, view, "status", data)
		}
		// A core status that reads the surface of its request, such as core.tab.role, is served by core for that surface, not by the
		// surface (docs/spec/agent-roles.md#tab-role-state).
		// A watch without a surface of a status of another plugin, a dependency or the plugin that a category setting names, follows a
		// section surface of that plugin while no tab surface of it registered the status (docs/spec/exposure.md#choosing-a-surface).
		if surface != nil && s.registry.ReadsSurface(name) {
			stop, err := s.registry.ObserveOnSurface(name, *surface, push)
			if err != nil {
				return err
			}
			view.observed[key] = stop
		} else if owner := ownerOf(name); surface == nil && owner != call.Plugin {
			view.observed[key] = s.registry.ObserveOther(name, owner, push)
		} else {
			view.observed[key] = s.registry.Observe(name, surface, surface != nil, push)
		}
	}
	answer(nil, nil)
	return nil
}

// statusesAfterFrame gives the watchers the statuses of the frame that just ended in the step after it, where the element tree of
// that frame can be read: a status says what the frame showed, as the page reads its layout after it rendered. One step serves the
// frames that end before it runs, and it reads the last of them.
func (s *Shell) statusesAfterFrame() {
	if s.framed {
		return
	}
	s.framed = true
	s.options.Post(func() {
		s.framed = false
		s.pushStatuses()
		waiting := s.afterFramed
		s.afterFramed = nil
		for _, then := range waiting {
			then()
		}
	})
}

// afterStatuses runs then after the watchers received the statuses of the last frame: at once when they did, or after the step that
// gives them.
func (s *Shell) afterStatuses(then func()) {
	if !s.framed {
		then()
		return
	}
	s.afterFramed = append(s.afterFramed, then)
}

// pushStatuses sends each watched status of a view and of the endpoint whose value changed.
func (s *Shell) pushStatuses() {
	if err := s.registry.Changed(); err != nil {
		s.fail(err)
	}
	for surface, view := range s.surfaces.views {
		for name, last := range view.statuses {
			value, err := s.registry.Read(name)
			if err != nil {
				continue // A status that cannot be read now has no new value.
			}
			text, err := json.Marshal(value)
			if err != nil || string(text) == last {
				continue
			}
			view.statuses[name] = string(text)
			s.pushView(surface, view, "status", map[string]any{"name": name, "value": value})
		}
	}
}

// runNativeCall runs the call runtime.native.call: the registrations of the view and the one host call that reaches a plugin.
func (s *Shell) runNativeCall(call viewCallEvent, view *viewState, unit *installedUnit, answer viewAnswer) error {
	fields, err := viewFields[struct {
		Name    string          `json:"name"`
		Payload json.RawMessage `json:"payload"`
	}](call)
	if err != nil {
		return err
	}
	if fields.Name == "" {
		return fmt.Errorf("view call %s requires a non-empty name", call.Command)
	}
	if regionCalls[fields.Name] {
		return fmt.Errorf("view call %s %s is not served: a view operates its regions through its composition", call.Command, fields.Name)
	}
	var payload map[string]any
	if err := json.Unmarshal(fields.Payload, &payload); err != nil {
		return fmt.Errorf("view call %s %s: %w", call.Command, fields.Name, err)
	}
	switch fields.Name {
	case "registered":
		kind, _ := payload["kind"].(string) // silent: an absent kind is refused below as an empty one.
		name, _ := payload["name"].(string) // silent: an absent name is refused below as an empty one.
		if kind == "" || name == "" {
			return fmt.Errorf("view call %s requires a non-empty kind and name", fields.Name)
		}
		if kind == "command" && !surfaceNames[name] {
			return fmt.Errorf("view call %s: command %s is registered through runtime.command.register", fields.Name, name)
		}
		// A service presents nothing, so it has no element (docs/spec/plugins.md#services).
		if kind == "element" && s.isService(call.Surface) {
			return fmt.Errorf("view call %s element %s is not served to a service", fields.Name, name)
		}
		// The registry applies the registration, then the host records it, as the page does.
		if err := s.registry.Registered(SurfaceRegistered{Surface: call.Surface, Kind: kind, Name: name}); err != nil {
			return err
		}
		s.surfaceCall(call, "exposureRegister", map[string]any{"kind": kind, "name": name}, func(_ any, err error) { answer(nil, err) })
	case "changed":
		change, err := changeOf(call.Surface, fields.Payload)
		if err != nil {
			return err
		}
		s.registry.Deliver(change)
		answer(nil, nil)
	case "exposureReply":
		// A held reply goes out after the surface closed, when the context of its view has ended, so it is sent with the context of
		// the calls of the window, as the main page sends the reply that it held (diagnostics.surface.hold).
		s.replyHold.Gate(call.Surface, func(sent func()) {
			calls := s.calls.withContext(nil)
			if view := s.surfaces.views[call.Surface]; view != nil && view.ctx != nil && view.ctx.Err() == nil {
				calls = s.calls.withContext(view.ctx)
			}
			payload["surface"] = call.Surface
			calls.CallInOrder("view:"+call.Surface, "exposureReply", payload, func(_ any, err error) {
				answer(nil, err)
				sent()
			})
		})
	default:
		return fmt.Errorf("host call %s is not served to plugins", fields.Name)
	}
	return nil
}

// changeOf reads the value of a watched status of the view of surface (docs/spec/exposure.md#relay).
func changeOf(surface string, payload json.RawMessage) (SurfaceChange, error) {
	refused := errors.New("view call changed requires a non-empty name, a value and a positive integer version")
	var fields struct {
		Name    string          `json:"name"`
		Value   json.RawMessage `json:"value"`
		Version *float64        `json:"version"`
	}
	if err := json.Unmarshal(payload, &fields); err != nil {
		return SurfaceChange{}, fmt.Errorf("%w: %v", refused, err)
	}
	// The largest safe integer of the page, which a version does not pass.
	const maxVersion = 1<<53 - 1
	if fields.Name == "" || fields.Value == nil || fields.Version == nil || *fields.Version < 1 || *fields.Version > maxVersion ||
		*fields.Version != math.Trunc(*fields.Version) {
		return SurfaceChange{}, refused
	}
	return SurfaceChange{Surface: surface, Name: fields.Name, Value: fields.Value, Version: int64(*fields.Version)}, nil
}

// nonNil returns a list that encodes as an array when it is empty.
func nonNil[T any](list []T) []T {
	if list == nil {
		return []T{}
	}
	return list
}

func declares(list []string, name string) bool {
	for _, item := range list {
		if item == name {
			return true
		}
	}
	return false
}

// surfaceEvent is the part of a surface event that decides who receives it.
type surfaceEvent struct {
	Surface string `json:"surface"`
}

// viewEvent pushes the event to the view of its surface when the view subscribed to it, and tells whether it did.
func (s *Shell) viewEvent(name string, data []any) bool {
	if len(data) != 1 {
		return false
	}
	event, err := decode[surfaceEvent](data[0])
	if err != nil {
		s.fail(fmt.Errorf("event %s: %w", name, err))
		return false
	}
	view := s.surfaces.views[event.Surface]
	if view == nil || !view.events[name] {
		return false
	}
	s.pushView(event.Surface, view, name, data[0])
	return true
}

// pushView sends one event to a view. A refused delivery to the current view of a held surface is a shown error, and one to a view that
// ended or of a surface that left is dropped (docs/spec/native-surfaces.md#view-surfaces, regions).
func (s *Shell) pushView(surface string, view *viewState, name string, data any) {
	generation := view.generation
	s.calls.CallInOrder("event:"+surface, "viewEvent", map[string]any{"surface": surface, "generation": generation, "event": name, "data": data},
		func(_ any, err error) {
			if err != nil && s.surfaces.held[surface] != nil && s.surfaces.views[surface] == view && view.generation == generation {
				s.fail(fmt.Errorf("view event %s: %v", name, err))
			}
		})
}

// watchScreen starts the screen watch of the view on its owned session, or answers at once when the view already watches it; a watch
// whose registration has no reply yet answers with it (docs/spec/plugins.md#owned-sessions).
func (s *Shell) watchScreen(surface string, view *viewState, session string, answer viewAnswer) {
	if screen := view.screens[session]; screen != nil {
		if screen.stop == nil {
			screen.waiting = append(screen.waiting, answer)
		} else {
			answer(nil, nil)
		}
		return
	}
	screen := &viewScreen{waiting: []viewAnswer{answer}}
	view.screens[session] = screen
	s.owned.WatchScreen(surface, session, func() { s.deliverScreen(surface, view, session, screen) }, func() {
		if view.screens[session] == screen {
			delete(view.screens, session)
		}
	}, func(stop func(done func()), err error) {
		waiting := screen.waiting
		screen.waiting = nil
		if err != nil || view.screens[session] != screen {
			if view.screens[session] == screen {
				delete(view.screens, session)
			}
			if err == nil {
				// The view unwatched or ended while the sidecar registered the watch, so the watch ends at once.
				stop(nil)
			}
		} else {
			screen.stop = stop
		}
		for _, waiter := range waiting {
			waiter(nil, err)
		}
	})
}

// unwatchScreen ends the screen watch of the view on session and answers when its release is answered; an unwatch of a session that the
// view does not watch changes nothing.
func (s *Shell) unwatchScreen(view *viewState, session string, answer viewAnswer) {
	screen := view.screens[session]
	if screen == nil {
		answer(nil, nil)
		return
	}
	delete(view.screens, session)
	if screen.stop == nil {
		answer(nil, nil)
		return
	}
	screen.stop(func() { answer(nil, nil) })
}

// deliverScreen pushes session.screen with {session} to the view, one event at a time: a change during a delivery is delivered once
// after it, so the last read after the last event reads the last screen.
func (s *Shell) deliverScreen(surface string, view *viewState, session string, screen *viewScreen) {
	if view.screens[session] != screen {
		return
	}
	if screen.delivering {
		screen.dirty = true
		return
	}
	screen.delivering = true
	s.calls.CallInOrder("event:"+surface, "viewEvent", map[string]any{"surface": surface, "generation": view.generation, "event": "session.screen", "data": map[string]any{"session": session}},
		func(_ any, err error) {
			if err != nil && s.surfaces.held[surface] != nil {
				s.options.Report(fmt.Sprintf("view event session.screen: %v", err))
			}
			screen.delivering = false
			if screen.dirty {
				screen.dirty = false
				s.deliverScreen(surface, view, session, screen)
			}
		})
}

// viewEnded forgets the document of a view whose process ended: its calls and its subscriptions ended with it.
func (s *Shell) viewEnded(data []any) {
	if len(data) != 1 {
		return
	}
	event, err := decode[struct {
		Surface    string `json:"surface"`
		Generation uint64 `json:"generation"`
	}](data[0])
	if err != nil {
		s.fail(fmt.Errorf("view process ended: %w", err))
		return
	}
	view := s.surfaces.views[event.Surface]
	if view == nil || view.generation != event.Generation {
		return
	}
	s.forgetView(event.Surface, view)
}

// forgetView ends what the page of a view held, its registrations among them.
func (s *Shell) forgetView(surface string, view *viewState) {
	view.end()
	delete(s.surfaces.views, surface)
	s.closeRegistrations(surface)
	s.pushStatuses()
	s.exposedFocus.ForgetView(surface)
	delete(s.surfaces.documents, surface)
}

// viewStopped shows the reason of a view that stopped its restarts as the error of its surface.
func (s *Shell) viewStopped(data []any) {
	if len(data) != 1 {
		return
	}
	event, err := decode[struct {
		Surface string `json:"surface"`
		Reason  string `json:"reason"`
	}](data[0])
	if err != nil {
		s.fail(fmt.Errorf("view stopped: %w", err))
		return
	}
	// The host sends view-stopped for a view that stopped its restarts and for a page that failed before its first call; a page that
	// failed after a call keeps its surface (docs/spec/native-surfaces.md#view-surfaces).
	s.surfaces.failed[event.Surface] = event.Reason
	// A service has no seat that shows the reason, so the error display shows it at service <plugin> (docs/spec/plugins.md#services).
	if held := s.surfaces.held[event.Surface]; held != nil && held.service {
		s.errors.Show(serviceErrorPlace(held.tab.Plugin), event.Reason, "")
	}
	// A dialog whose view stopped its restarts is removed, and its open call fails (docs/spec/plugins.md#dialogs).
	if s.dialog != nil && s.dialog.id() == event.Surface {
		s.failDialog(event.Reason)
	}
	s.options.Invalidate()
}

// sidecarFailed gives a failure of a sidecar session to the view that follows it, or shows it.
func (s *Shell) sidecarFailed(data []any) {
	if len(data) != 1 {
		return
	}
	failure, err := decode[struct {
		Sidecar string `json:"sidecar"`
		Surface string `json:"surface"`
		Reason  string `json:"reason"`
	}](data[0])
	if err != nil {
		s.fail(fmt.Errorf("sidecar failure: %w", err))
		return
	}
	if view := s.surfaces.views[failure.Surface]; view != nil && view.failures[failure.Surface] {
		s.pushView(failure.Surface, view, "sidecar.failure", map[string]any{"id": failure.Surface, "reason": failure.Reason})
		return
	}
	s.fail(fmt.Errorf("sidecar %s failed for surface %s: %s", failure.Sidecar, failure.Surface, failure.Reason))
}

// surfacePressed is the press of a pointer on a surface. The workbench draws no part of a native view, so the press on it is a press
// outside an open picker layer: it closes the layer through core.picker.close, as a press outside the layer on the workbench does,
// before it moves the focus. The view receives the press itself.
func (s *Shell) surfacePressed(data []any) {
	if len(data) != 1 {
		return
	}
	surface, err := decode[string](data[0])
	if err != nil {
		s.fail(fmt.Errorf("surface pressed: %w", err))
		return
	}
	if s.picker.open {
		s.binder.run("core.picker.close", nil)
	}
	s.pressSurface(surface)
}

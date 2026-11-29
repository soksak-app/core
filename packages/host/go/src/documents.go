package host

// Document regions inside a surface page, as in the section Document regions of docs/spec/native-surfaces.md.
//
// A surface page attaches an external document to one of its elements. The host places a document web view inside that surface web view,
// lays it out with the margins that the page reported, and sends the document state only to that surface. The document web view is a subview of
// the surface web view, so it moves and hides together with the surface. It closes when the surface is removed or the surface page is read again.

import (
	"encoding/json"
	"errors"
	"fmt"
	"math"
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"strings"
	"sync"
	"time"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// documentData is the directory inside the configuration directory that holds the persistent site data of document regions. It differs from the
// storage of the app document (docs/spec/native-surfaces.md#document-regions).
const documentData = "document-data"

// pluginData is the folder of the configuration directory that holds the data folder of each plugin, which its views read from their
// start values (docs/spec/native-surfaces.md#view-surfaces).
const pluginData = "plugin-data"

var documentName = regexp.MustCompile(`^[a-z0-9][a-z0-9-]{0,63}$`)

// DocumentRequest is a document region call of a surface page. Each call uses only the fields it needs.
type DocumentRequest struct {
	Surface  string   `json:"surface"`
	Document string   `json:"document"`
	URL      string   `json:"url,omitempty"`
	Action   string   `json:"action,omitempty"`
	Zoom     *float64 `json:"zoom,omitempty"`
	Offset   *int32   `json:"offset,omitempty"`
	// Stream is the stream of a subscribe request: elements or requests.
	Stream string `json:"stream,omitempty"`
	// Handle is the subscription of an unsubscribe request.
	Handle *uint64 `json:"handle,omitempty"`
	// Message is the JSON value that documentPost sends to a plugin document.
	Message json.RawMessage `json:"message,omitempty"`
	// InteractionState is the base64 interactionState that documentAttach restores into the new region before its first load.
	InteractionState *string `json:"interactionState,omitempty"`
}

// RestoreState is the interactionState that documentAttach restores, or an empty string for none. An empty value is an error.
func (r DocumentRequest) RestoreState() (string, error) {
	if r.InteractionState == nil {
		return "", nil
	}
	if *r.InteractionState == "" {
		return "", fmt.Errorf("document interactionState must not be empty")
	}
	return *r.InteractionState, nil
}

// DocumentReport is the reply of documentQuery: whether the region plays audible media, whether capture is active and whether
// a frame holds a form flag (docs/spec/plugins.md#memory-saver).
type DocumentReport struct {
	Media   bool `json:"media"`
	Capture bool `json:"capture"`
	Form    bool `json:"form"`
}

// ParseDocumentReport turns the query reply of native, {media, capture, form} or {error}, into the report of the document, or
// into the error that names the document.
func ParseDocumentReport(document, reply string) (DocumentReport, error) {
	var received struct {
		Media   *bool   `json:"media"`
		Capture *bool   `json:"capture"`
		Form    *bool   `json:"form"`
		Error   *string `json:"error"`
	}
	invalid := fmt.Errorf("document %s answered an invalid query reply: %s", document, reply)
	if err := json.Unmarshal([]byte(reply), &received); err != nil {
		return DocumentReport{}, invalid
	}
	if received.Error != nil {
		return DocumentReport{}, fmt.Errorf("document %s: %s", document, *received.Error)
	}
	if received.Media == nil || received.Capture == nil || received.Form == nil {
		return DocumentReport{}, invalid
	}
	return DocumentReport{Media: *received.Media, Capture: *received.Capture, Form: *received.Form}, nil
}

// DocumentMessage turns a message of a plugin document, {"message": value} or {"error": reason}, into the payload of
// the document-message event of the owning surface, or into the reason that the host writes to the application log.
func DocumentMessage(surface, document, value string) (payload map[string]any, reason string, err error) {
	var received struct {
		Message json.RawMessage `json:"message"`
		Error   *string         `json:"error"`
	}
	if err := json.Unmarshal([]byte(value), &received); err != nil {
		return nil, "", fmt.Errorf("document message %s is not JSON: %w", document, err)
	}
	if received.Error != nil {
		return nil, *received.Error, nil
	}
	if received.Message == nil {
		return nil, "", fmt.Errorf("document message %s has neither message nor error", document)
	}
	return map[string]any{"surface": surface, "document": document, "message": received.Message}, "", nil
}

// ZoomFactor is the text scale of the document (docs/spec/text-size.md). It is an error when it is missing or not a finite positive number.
func (r DocumentRequest) ZoomFactor() (float64, error) {
	if r.Zoom == nil || math.IsNaN(*r.Zoom) || math.IsInf(*r.Zoom, 0) || *r.Zoom <= 0 {
		return 0, fmt.Errorf("document zoom must be a finite positive number")
	}
	return *r.Zoom, nil
}

// DocumentState is the value of the document-state event.
type DocumentState struct {
	Surface  string          `json:"surface"`
	Document string          `json:"document"`
	State    json.RawMessage `json:"state"`
}

// DocumentKey is the pair of a surface and a document name.
type DocumentKey struct {
	Surface, Name string
}

// CheckDocument checks the surface ownership of the surface caller and returns the key.
func CheckDocument(caller string, req DocumentRequest) (DocumentKey, error) {
	if caller == "" || caller != req.Surface {
		return DocumentKey{}, fmt.Errorf("this document is not surface %q", req.Surface)
	}
	if !documentName.MatchString(req.Document) {
		return DocumentKey{}, fmt.Errorf("invalid document name %q", req.Document)
	}
	return DocumentKey{req.Surface, req.Document}, nil
}

func (s *Surfaces) checkDocument(viewID uint64, req DocumentRequest) (DocumentKey, error) {
	if err := s.authorizeSurface(viewID, req.Surface); err != nil {
		return DocumentKey{}, err
	}
	caller := s.surfaceOf(viewID)
	if caller == "" {
		caller = req.Surface
	}
	return CheckDocument(caller, req)
}

// Documents are the document regions of a window. A value is a document web view, and a region that is being created is nil.
type Documents struct {
	mu      sync.Mutex
	handles map[DocumentKey]unsafe.Pointer
	// views is the view channel of each view surface. A record leaves with the view of its surface.
	views map[string]*viewChannel
}

func NewDocuments() *Documents {
	return &Documents{handles: map[DocumentKey]unsafe.Pointer{}, views: map[string]*viewChannel{}}
}

// Reserve takes a name. It is an error when the same name already exists.
func (d *Documents) Reserve(key DocumentKey) error {
	d.mu.Lock()
	defer d.mu.Unlock()
	if _, ok := d.handles[key]; ok {
		return fmt.Errorf("document %q is already attached", key.Name)
	}
	d.handles[key] = nil
	return nil
}

// Set writes the created document to the reserved name. It returns false when the name was removed in the meantime.
func (d *Documents) Set(key DocumentKey, handle unsafe.Pointer) bool {
	d.mu.Lock()
	defer d.mu.Unlock()
	if _, ok := d.handles[key]; !ok {
		return false
	}
	d.handles[key] = handle
	return true
}

// Get returns the created document.
func (d *Documents) Get(key DocumentKey) (unsafe.Pointer, error) {
	d.mu.Lock()
	defer d.mu.Unlock()
	if handle := d.handles[key]; handle != nil {
		return handle, nil
	}
	return nil, fmt.Errorf("document %q is not attached", key.Name)
}

// Remove removes the name and returns its document. It returns nil when the name was still being created.
func (d *Documents) Remove(key DocumentKey) (unsafe.Pointer, error) {
	d.mu.Lock()
	defer d.mu.Unlock()
	handle, ok := d.handles[key]
	if !ok {
		return nil, fmt.Errorf("document %q is not attached", key.Name)
	}
	delete(d.handles, key)
	if key.Name == viewRegionName {
		delete(d.views, key.Surface)
	}
	return handle, nil
}

// RemoveSurface removes all names of a surface and returns the created documents.
func (d *Documents) RemoveSurface(surface string) []unsafe.Pointer {
	d.mu.Lock()
	defer d.mu.Unlock()
	var removed []unsafe.Pointer
	delete(d.views, surface)
	for key, handle := range d.handles {
		if key.Surface != surface {
			continue
		}
		delete(d.handles, key)
		if handle != nil {
			removed = append(removed, handle)
		}
	}
	return removed
}

// Names are the keys of the created documents by address.
func (d *Documents) Names() map[uint64]DocumentKey {
	d.mu.Lock()
	defer d.mu.Unlock()
	names := map[uint64]DocumentKey{}
	for key, handle := range d.handles {
		if handle != nil {
			names[uint64(uintptr(handle))] = key
		}
	}
	return names
}

// Entries are the created documents by key.
func (d *Documents) Entries() map[DocumentKey]unsafe.Pointer {
	d.mu.Lock()
	defer d.mu.Unlock()
	entries := map[DocumentKey]unsafe.Pointer{}
	for key, handle := range d.handles {
		if handle != nil {
			entries[key] = handle
		}
	}
	return entries
}

// All are the created documents.
func (d *Documents) All() []unsafe.Pointer {
	d.mu.Lock()
	defer d.mu.Unlock()
	var all []unsafe.Pointer
	for _, handle := range d.handles {
		if handle != nil {
			all = append(all, handle)
		}
	}
	return all
}

var documentActions = map[string]int{"back": 0, "forward": 1, "reload": 2, "stop": 3, "entry": 4}

// DocumentGoAction returns the action number and the distance of a go request. entry needs a non-zero offset and
// the other actions do not accept an offset.
func DocumentGoAction(req DocumentRequest) (int, int, error) {
	action, ok := documentActions[req.Action]
	if !ok {
		return 0, 0, fmt.Errorf("unknown document action %q", req.Action)
	}
	if req.Action == "entry" {
		if req.Offset == nil || *req.Offset == 0 {
			return 0, 0, fmt.Errorf("document action entry requires a non-zero offset")
		}
		return action, int(*req.Offset), nil
	}
	if req.Offset != nil {
		return 0, 0, fmt.Errorf("document action %q does not take an offset", req.Action)
	}
	return action, 0, nil
}

// attachDocument creates a hidden document region inside a surface. It is an error when the same name already exists.
func (s *Surfaces) attachDocument(viewID uint64, req DocumentRequest) error {
	key, err := s.checkDocument(viewID, req)
	if err != nil {
		return err
	}
	return s.attachCheckedDocument(key, req)
}

// attachCheckedDocument takes the name, creates the region and registers it in one step of the main thread, where a close of
// the surface and a reload of its page also run, so neither finds a name of the attach or a region without a name
// (docs/spec/native-surfaces.md#region-lifetime).
func (s *Surfaces) attachCheckedDocument(key DocumentKey, req DocumentRequest) error {
	restore, err := req.RestoreState()
	if err != nil {
		return err
	}
	mainThreadStep(func() { err = s.attachDocumentOnMain(key, restore) })
	return err
}

// attachDocumentOnMain is the attach of a checked request. It runs on the UI thread.
func (s *Surfaces) attachDocumentOnMain(key DocumentKey, restore string) error {
	if _, err := s.requireRegion(key.Surface, key.Name, "document", ""); err != nil {
		return err
	}
	if err := s.documents.Reserve(key); err != nil {
		return err
	}
	// The request log exists before native can send an entry of the region.
	effects, err := s.streams.Attach(key)
	if err != nil {
		s.takeBackDocumentName(key)
		return err
	}
	handle, err := s.createDocument(key, restore, effects)
	if err != nil {
		s.takeBackDocumentName(key)
		s.streams.RemoveRegion(key)
		return err
	}
	if !s.documents.Set(key, handle) {
		s.streams.RemoveRegion(key)
		system.CloseDocument(handle)
		return fmt.Errorf("document %q lost its name while it was created", key.Name)
	}
	return nil
}

// takeBackDocumentName takes back the name of a document region whose creation failed. Everything that removes a name runs on
// the UI thread, as the attach does, so a failure is a defect that the record reports.
func (s *Surfaces) takeBackDocumentName(key DocumentKey) {
	if _, err := s.documents.Remove(key); err != nil {
		LogError(fmt.Sprintf("document %s", key.Name), fmt.Errorf("remove the reserved name: %w", err))
	}
}

// createDocument creates the document web view of a region and configures it. It runs on the UI thread.
func (s *Surfaces) createDocument(key DocumentKey, restore string, effects []StreamEffect) (unsafe.Pointer, error) {
	view := s.views[key.Surface]
	if view == nil || view.handle == nil {
		return nil, fmt.Errorf("surface %q has no view", key.Surface)
	}
	s.mu.Lock()
	plugin := s.surfacePlugins[key.Surface]
	dark := s.theme.Scheme == "dark"
	s.mu.Unlock()
	folder, err := PluginFolder(s.host.configDir, plugin)
	if err != nil {
		return nil, err
	}
	handle, err := system.CreateDocument(view.handle, platform.DocumentOptions{
		Directory: filepath.Join(s.host.configDir, documentData), Folder: folder, Plugin: plugin, Label: ProcessLabel(plugin, key.Name),
	}, func(state string) {
		s.documentChanged(key, state)
	})
	if err != nil {
		return nil, err
	}
	err = configureDocument(handle, documentSetup{
		name:    key.Name,
		restore: restore,
		dark:    dark,
		dialog:  s.backgroundOf(key.Surface),
		message: func(value string) { s.documentMessage(key, value) },
		stream:  func(value string) { s.documentStream(key, value) },
		effects: effects,
		event:   func(event string) { s.documentEvent(key, event) },
	})
	if err != nil {
		return nil, err
	}
	return handle, nil
}

// documentSetup is the configuration of a created document region.
type documentSetup struct {
	// name is the name of the region.
	name string
	// restore is the interaction state that the region restores before it loads anything, or empty.
	restore string
	// dark is whether the document shows the dark scheme.
	dark bool
	// dialog is whether a dialog of the window is open, which dims the document.
	dialog bool
	// message, stream and event receive the messages of a plugin document, the stream messages and the document events.
	message, stream, event func(value string)
	// effects are the stream effects of the attach of the region.
	effects []StreamEffect
}

// configureDocument configures a created document region: it restores the history, sets the appearance and the background, sets the
// receivers of the messages and the streams, applies the stream effects of the attach and sets the receiver of the events. When a step
// fails, the document is closed before the error returns. It runs on the UI thread.
func configureDocument(document unsafe.Pointer, setup documentSetup) error {
	err := configureSteps(document, setup)
	if err != nil {
		system.CloseDocument(document)
	}
	return err
}

// configureSteps runs the steps of configureDocument, in their order. Each step passes the diagnostics fault point of the document steps
// after its platform call.
func configureSteps(document unsafe.Pointer, setup documentSetup) error {
	// The history is restored before anything else uses the new region, so it loads the restored entry first.
	if setup.restore != "" {
		refusal := system.RestoreDocument(document, setup.restore)
		if refusal == nil {
			refusal = documentStepFault("restore")
		}
		if refusal != nil {
			return fmt.Errorf("document %s: %w", setup.name, refusal)
		}
	}
	system.SetDocumentAppearance(document, setup.dark)
	recordDocumentStep("appearance")
	system.SetDocumentBackground(document, setup.dialog)
	recordDocumentStep("background")
	err := system.SetDocumentMessage(document, setup.message)
	if err == nil {
		err = documentStepFault("message")
	}
	if err != nil {
		return err
	}
	err = system.SetDocumentStream(document, setup.stream)
	if err == nil {
		err = documentStepFault("stream")
	}
	if err != nil {
		return err
	}
	// The region collects its requests from the start of its first document: native applies the collection when the document script reports
	// that it is ready, which happens after this task.
	for _, effect := range setup.effects {
		accepted := system.SetDocumentStreamOn(document, effect.Stream, effect.On)
		if accepted && documentStepFault("stream on") != nil {
			accepted = false
		}
		if !accepted {
			return fmt.Errorf("document %q does not accept stream %q", setup.name, effect.Stream)
		}
	}
	err = system.SetDocumentEvent(document, setup.event)
	if err == nil {
		err = documentStepFault("event")
	}
	return err
}

// viewRegionName is the document name of the view web view of a view surface. No composition region has an empty name, so the view
// cannot collide with a region, and the view closes with the other documents of its surface.
const viewRegionName = ""

// ProcessLabel returns the display label of the WebContent process of the view (region viewRegionName) or the document region of
// plugin (docs/spec/plugin-processes.md#operating-system-display-labels).
func ProcessLabel(plugin, region string) string {
	if region == viewRegionName {
		return "soksak://plugin/" + plugin
	}
	return "soksak://plugin/" + plugin + "/" + region
}

// reserveView takes the name of the view of surface and opens the source origin of its generation. The generation is the one that the
// view carries until it ends. It runs on the UI thread.
func (s *Surfaces) reserveView(surfaceID string) (uint64, error) {
	key := DocumentKey{Surface: surfaceID, Name: viewRegionName}
	if err := s.documents.Reserve(key); err != nil {
		return 0, err
	}
	generation, err := s.sourceOriginState().create(surfaceID)
	if err != nil {
		s.takeBackDocumentName(key)
		return 0, fmt.Errorf("view of surface %q cannot start: %w", surfaceID, err)
	}
	return generation, nil
}

// mountView records the created view handle of surface under its generation: the channel of the view, the project of its mount and the
// name of the document, and tells the page that the source is registered. A failure leaves the registry without the view, and the
// caller closes the handle. It runs on the UI thread.
func (s *Surfaces) mountView(surfaceID, plugin string, generation uint64, handle unsafe.Pointer, start ViewStart) error {
	key := DocumentKey{Surface: surfaceID, Name: viewRegionName}
	s.documents.registerView(surfaceID, plugin, generation, handle)
	if !s.documents.bindViewProject(surfaceID, generation, start.Project) {
		s.documents.unregisterView(surfaceID, generation)
		s.sourceOriginState().retire(surfaceID, generation)
		s.takeBackDocumentName(key)
		return fmt.Errorf("surface %q lost its mount before project binding", surfaceID)
	}
	if !s.documents.Set(key, handle) {
		s.documents.unregisterView(surfaceID, generation)
		s.sourceOriginState().retire(surfaceID, generation)
		return fmt.Errorf("surface %q closed while its view was created", surfaceID)
	}
	s.windowEvent("view-source-registered", map[string]any{"plugin": plugin, "surface": surfaceID, "generation": generation})
	return nil
}

// viewLoaded records the created and loaded view of surface: the element that the surface holds and the trace of the request of its
// process. It runs on the UI thread.
func (s *Surfaces) viewLoaded(surfaceID string, surface unsafe.Pointer, plugin string, handle unsafe.Pointer) {
	s.setElement(surfaceID, SurfaceElement{Surface: surface, Key: handle})
	EmitHost(LevelDebug, "host.trace.view.process-request", map[string]any{"plugin": plugin, "surface": surfaceID})
}

// attachView creates the view web view of a view surface with the view configuration (isView) and loads soksak://<plugin>/<page> into it.
// The view state is not reported by this step. It runs on the UI thread.
func (s *Surfaces) attachView(surfaceID string, surface unsafe.Pointer, directory, folder, plugin, page, channel string, start ViewStart) error {
	key := DocumentKey{Surface: surfaceID, Name: viewRegionName}
	generation, err := s.reserveView(surfaceID)
	if err != nil {
		return err
	}
	var handle unsafe.Pointer
	handle, err = system.CreateDocument(surface, platform.DocumentOptions{
		Directory: directory, Folder: folder, Plugin: plugin, Label: ProcessLabel(plugin, viewRegionName), Channel: channel,
		SharesProcess: start.Process == "plugin",
	}, func(state string) {
		if !s.documents.currentView(surfaceID, handle, generation) {
			s.traceStaleViewCallback(surfaceID, "state")
			return
		}
		if err := s.viewState(surfaceID, state); err != nil {
			LogError("view channel", err)
		}
	})
	registeredEvent := false
	if err == nil {
		if err = s.mountView(surfaceID, plugin, generation, handle, start); err != nil {
			system.CloseDocument(handle)
			return err
		}
		registeredEvent = true
		err = system.SetViewMessage(handle, func(value string) {
			s.viewReceived(surfaceID, handle, plugin, generation, value)
		})
	}
	if err == nil {
		err = viewStepFault("message")
	}
	if err == nil {
		err = system.SetViewEnded(handle, func() {
			s.viewProcessEnded(surfaceID, handle, generation, time.Now())
		})
	}
	if err == nil {
		err = viewStepFault("ended")
	}
	if err == nil {
		err = system.SetViewResponsiveness(handle, func(responsive bool) {
			if !s.documents.currentView(surfaceID, handle, generation) {
				s.traceStaleViewCallback(surfaceID, "responsiveness")
				return
			}
			s.viewResponsiveness(surfaceID, plugin, generation, responsive)
		})
	}
	if err == nil {
		err = viewStepFault("responsiveness")
	}
	if err == nil {
		err = s.addThemeScript(handle, surfaceID)
	}
	if err == nil {
		err = viewStepFault("script")
	}
	if err == nil {
		err = s.addStartScript(handle, surfaceID, plugin, start)
	}
	if err == nil && (!system.LoadDocument(handle, "soksak://"+plugin+"/"+page) || viewLoadFault()) {
		err = fmt.Errorf("view of surface %q cannot load soksak://%s/%s", surfaceID, plugin, page)
	}
	if err != nil {
		s.takeBackDocumentName(key)
		if s.sourceOriginState().retire(surfaceID, generation) && registeredEvent {
			s.windowEvent("view-source-ended", map[string]any{"plugin": plugin, "surface": surfaceID, "generation": generation})
		}
		if handle != nil {
			system.CloseDocument(handle)
		}
		return err
	}
	s.viewLoaded(surfaceID, surface, plugin, handle)
	return nil
}

// addThemeScript adds the theme script of the view document, with the theme current at its creation, before the view loads its page
// (docs/spec/native-surfaces.md#view-surfaces).
func (s *Surfaces) addThemeScript(document unsafe.Pointer, surfaceID string) error {
	script, err := themeScript(s.Theme().ForSurface(surfaceID))
	if err != nil {
		return err
	}
	return system.AddDocumentScript(document, script)
}

// addStartScript adds the start values script of the view document, with the values that the page declared for the surface,
// before the view loads its page (docs/spec/native-surfaces.md#view-surfaces).
func (s *Surfaces) addStartScript(document unsafe.Pointer, surfaceID, plugin string, start ViewStart) error {
	folder, err := PluginDataFolder(s.host.configDir, plugin)
	if err != nil {
		return err
	}
	script, err := surfaceStartScript(surfaceID, start, StoredLevels(), folder)
	if err != nil {
		return err
	}
	return system.AddDocumentScript(document, script)
}

// PluginDataFolder creates the data folder of plugin in the configuration directory with mode 0700, so only the person reads what the
// plugin keeps there, and returns its absolute path (docs/spec/native-surfaces.md#view-surfaces).
func PluginDataFolder(configDir, plugin string) (string, error) {
	if !filepath.IsAbs(configDir) {
		return "", fmt.Errorf("plugin data folder of %s: configuration directory %q is not absolute", plugin, configDir)
	}
	folder := filepath.Join(configDir, pluginData, plugin)
	if err := os.MkdirAll(folder, 0o700); err != nil {
		return "", fmt.Errorf("plugin data folder of %s: %w", plugin, err)
	}
	return folder, nil
}

// surfaceStartScript returns the document-start script that sets window.sokSurface to the frozen start values of the view of
// surface, which the first page script of the view reads (docs/spec/native-surfaces.md#view-surfaces). A value that the surface
// has none of is carried as JSON null. levels is the stored level of each class of the host writer, and dataFolder is the data folder
// of the plugin of the view, which the host adds to the values that the page sent.
func surfaceStartScript(surface string, start ViewStart, levels map[string]string, dataFolder string) (string, error) {
	id, err := json.Marshal(surface)
	if err != nil {
		return "", fmt.Errorf("view start surface cannot be serialized: %w", err)
	}
	params := "null"
	if start.Params != nil {
		params = string(start.Params)
	}
	directory := "null"
	origin, err := viewOriginDirectory(surface, start.Origin)
	if err != nil {
		return "", err
	}
	if origin != nil {
		text, err := json.Marshal(*origin)
		if err != nil {
			return "", fmt.Errorf("view start origin cannot be serialized: %w", err)
		}
		directory = string(text)
	}
	project := "null"
	if start.Project != nil {
		id, err := json.Marshal(start.Project.ID)
		if err != nil {
			return "", fmt.Errorf("view start project cannot be serialized: %w", err)
		}
		root, err := json.Marshal(start.Project.Root)
		if err != nil {
			return "", fmt.Errorf("view start project cannot be serialized: %w", err)
		}
		project = `Object.freeze({"id":` + string(id) + `,"root":` + string(root) + "})"
	}
	declarations := "{}"
	if start.Declarations != nil {
		declarations = string(start.Declarations)
	}
	if err := checkViewDiagnostics(surface, start.Diagnostics); err != nil {
		return "", err
	}
	diagnostics := "null"
	if text := strings.TrimSpace(string(start.Diagnostics)); text != "null" {
		diagnostics = "Object.freeze(" + text + ")"
	}
	if err := checkViewSection(surface, start.Section); err != nil {
		return "", err
	}
	section := "null"
	if text := strings.TrimSpace(string(start.Section)); text != "null" {
		section = "Object.freeze(" + text + ")"
	}
	if err := checkViewDialog(surface, start.Section, start.Dialog); err != nil {
		return "", err
	}
	dialog := "null"
	if text := strings.TrimSpace(string(start.Dialog)); text != "null" {
		dialog = "Object.freeze(" + text + ")"
	}
	stored, err := json.Marshal(levels)
	if err != nil {
		return "", fmt.Errorf("view start levels cannot be serialized: %w", err)
	}
	folder, err := json.Marshal(dataFolder)
	if err != nil {
		return "", fmt.Errorf("view start data folder cannot be serialized: %w", err)
	}
	return "window.sokSurface = Object.freeze({\"surface\":" + string(id) +
		",\"params\":" + params +
		",\"origin\":Object.freeze({\"directory\":" + directory + "})" +
		",\"project\":" + project +
		",\"declarations\":Object.freeze(" + declarations + ")" +
		",\"diagnostics\":" + diagnostics +
		",\"section\":" + section +
		",\"dialog\":" + dialog +
		",\"levels\":Object.freeze(" + string(stored) + ")" +
		",\"dataFolder\":" + string(folder) + "});", nil
}

// viewResponsiveness relays a responsiveness notice of the view of surface: it writes the trace event of the notice and sends the
// view-responsiveness event to the owning surface. It ends no call of the view (docs/spec/native-surfaces.md#view-surfaces).
func (s *Surfaces) viewResponsiveness(surface, plugin string, generation uint64, responsive bool) {
	if !s.documents.currentGeneration(surface, plugin, generation) {
		s.traceStaleViewCallback(surface, "responsiveness")
		return
	}
	if !responsive {
		s.endPresentationWaitFor(surface, 0, generation, "unresponsive")
	}
	if responsive {
		EmitHost(LevelDebug, "host.trace.view.responsive", map[string]any{"plugin": plugin, "surface": surface})
	} else {
		EmitHost(LevelDebug, "host.trace.view.unresponsive", map[string]any{"plugin": plugin, "surface": surface})
	}
	s.emitToSurface(surface, "view-responsiveness", map[string]any{
		"surface": surface, "plugin": plugin, "generation": generation, "responsive": responsive,
	})
}

// viewSync is the step that the synchronization of a view takes next.
type viewSync int

const (
	// viewSyncSkip creates and places nothing: the view failed beyond the restart limit.
	viewSyncSkip viewSync = iota
	// viewSyncCreate creates the view from its record.
	viewSyncCreate
	// viewSyncPlace places the existing view.
	viewSyncPlace
)

// syncView creates the view of a view surface when the surface has none, and places the view over the whole surface. It runs on the UI thread.
func (s *Surfaces) syncView(surfaceID string, surface unsafe.Pointer, plugin, page string, visible bool, start ViewStart) error {
	step, handle, err := s.planViewSync(surfaceID, surface, plugin, page, visible, start)
	if err != nil || step == viewSyncSkip {
		return err
	}
	if step == viewSyncCreate {
		spec := s.viewRecords().specs[surfaceID]
		if err := s.attachView(surfaceID, surface, spec.directory, spec.folder, plugin, page, viewChannelScript, spec.start); err != nil {
			return err
		}
		if handle, err = s.documents.Get(DocumentKey{Surface: surfaceID, Name: viewRegionName}); err != nil {
			return err
		}
	}
	system.PlaceDocument(handle, 0, 0, 0, 0, visible)
	return nil
}

// planViewSync records the view of surfaceID and decides the step of its synchronization: no step for a view that failed beyond the
// restart limit, the creation of a view that does not exist, and the placement of the view that exists, which is returned. A view that
// is not shown ends its presentation wait. It runs on the UI thread.
func (s *Surfaces) planViewSync(surfaceID string, surface unsafe.Pointer, plugin, page string, visible bool, start ViewStart) (viewSync, unsafe.Pointer, error) {
	key := DocumentKey{Surface: surfaceID, Name: viewRegionName}
	if !visible {
		// A view that is not shown ends its presentation wait, because its presentation cannot come (presentation_wait.go).
		if channel, ok := s.documents.view(surfaceID); ok {
			s.endPresentationWaitFor(surfaceID, 0, channel.generation, "hidden")
		} else {
			s.endPresentationWait(surfaceID, "hidden")
		}
	}
	spec := s.viewRecords().track(surfaceID, surface, plugin, page, visible)
	spec.start = start
	// A view that failed beyond the restart limit is not created again until its surface is removed (view_lifecycle.go).
	if s.viewRecords().isStopped(surfaceID) {
		return viewSyncSkip, nil, nil
	}
	handle, err := s.documents.Get(key)
	if err == nil {
		return viewSyncPlace, handle, nil
	}
	// The folder is resolved at each creation, because a plugin update keeps the surface and its record while the installed version
	// changes; the record of the earlier creation holds the folder of the earlier version.
	folder, folderErr := PluginFolder(s.host.configDir, plugin)
	if folderErr != nil {
		return viewSyncSkip, nil, folderErr
	}
	spec.folder = folder
	spec.directory = filepath.Join(s.host.configDir, documentData)
	return viewSyncCreate, nil, nil
}

// documentChanged sends the document state only to the owning surface and notifies the host.window watchers. It is called on the UI thread.
func (s *Surfaces) documentChanged(key DocumentKey, state string) {
	payload := DocumentState{Surface: key.Surface, Document: key.Name, State: json.RawMessage(state)}
	s.emitToSurface(key.Surface, "document-state", payload)
	s.windowChanged()
}

// documentMessage sends a message of a plugin document to the owning surface, or writes its failure to the
// application log. It is called on the UI thread.
func (s *Surfaces) documentMessage(key DocumentKey, value string) {
	payload, reason, err := DocumentMessage(key.Surface, key.Name, value)
	if err != nil {
		LogError("document message "+key.Name, err)
		return
	}
	if reason != "" {
		LogError("document message "+key.Name, reason)
		return
	}
	s.emitToSurface(key.Surface, "document-message", payload)
}

// documentStream delivers a stream message of a document region to the subscriptions of its stream, and acknowledges a snapshot to native
// after the delivery. It is called on the UI thread.
func (s *Surfaces) documentStream(key DocumentKey, value string) {
	result, err := s.streams.Deliver(key, value)
	if err != nil {
		LogError("document stream "+key.Name, err)
		return
	}
	for _, delivery := range result.Deliveries {
		payload := map[string]any{"surface": delivery.Surface, "document": key.Name, "stream": delivery.Stream, "handle": delivery.Handle, "message": delivery.Message}
		s.emitToSurface(delivery.Surface, "document-stream", payload)
	}
	if !result.Ack {
		return
	}
	handle, err := s.documents.Get(key)
	if err != nil {
		LogError("document stream "+key.Name, err)
		return
	}
	if !system.AckDocumentStream(handle, result.Seq) {
		LogError("document stream "+key.Name, StreamAckRefusal(key, streamElements, result.Seq))
	}
}

// applyStreamEffects turns the collection of the streams of the regions on or off. It is called on the UI thread, and it fails with the
// name of the stream that native refused.
func (s *Surfaces) applyStreamEffects(effects []StreamEffect) error {
	for _, effect := range effects {
		handle, err := s.documents.Get(effect.Key)
		if err != nil {
			return err
		}
		if !system.SetDocumentStreamOn(handle, effect.Stream, effect.On) {
			return fmt.Errorf("document %q does not accept stream %q", effect.Key.Name, effect.Stream)
		}
	}
	return nil
}

// subscribeDocument opens a subscription of a stream of a document region and returns its handle. The first message of a requests subscription
// is the request log, and the subscription receives it before the entries that follow it.
func (s *Surfaces) subscribeDocument(viewID uint64, req DocumentRequest) (uint64, error) {
	key, err := s.checkDocument(viewID, req)
	if err != nil {
		return 0, err
	}
	if err := checkStream(req.Stream); err != nil {
		return 0, err
	}
	if _, err := s.requireRegion(key.Surface, key.Name, "document", ""); err != nil {
		return 0, err
	}
	var handle uint64
	mainThreadStep(func() {
		if _, err = s.documents.Get(key); err != nil {
			return
		}
		var effects []StreamEffect
		var initial json.RawMessage
		handle, effects, initial, err = s.streams.Subscribe(key, req.Stream)
		if err != nil {
			return
		}
		if initial != nil {
			s.emitToSurface(key.Surface, "document-stream", map[string]any{"surface": key.Surface, "document": key.Name, "stream": req.Stream, "handle": handle, "message": initial})
		}
		if err = s.applyStreamEffects(effects); err != nil {
			s.streams.Abandon(handle)
		}
	})
	return handle, err
}

// unsubscribeDocument ends a subscription of a document region. The last removal of the elements stream turns its collection off.
func (s *Surfaces) unsubscribeDocument(viewID uint64, req DocumentRequest) error {
	key, err := s.checkDocument(viewID, req)
	if err != nil {
		return err
	}
	if req.Handle == nil {
		return fmt.Errorf("document stream unsubscribe requires a handle")
	}
	if _, err := s.requireRegion(key.Surface, key.Name, "document", ""); err != nil {
		return err
	}
	mainThreadStep(func() {
		var effects []StreamEffect
		effects, err = s.streams.Unsubscribe(key, *req.Handle)
		if err == nil {
			err = s.applyStreamEffects(effects)
		}
	})
	return err
}

func (s *Surfaces) documentEvent(key DocumentKey, event string) {
	payload := map[string]any{"surface": key.Surface, "document": key.Name, "event": json.RawMessage(event)}
	s.emitToSurface(key.Surface, "document-event", payload)
	s.windowChanged()
}

// withDocument runs run on the UI thread for an open document region.
func (s *Surfaces) withDocument(viewID uint64, req DocumentRequest, run func(handle unsafe.Pointer) error) error {
	key, err := s.checkDocument(viewID, req)
	if err != nil {
		return err
	}
	if _, err := s.requireRegion(key.Surface, key.Name, "document", ""); err != nil {
		return err
	}
	// The lookup and the use run as one task of the UI thread. Closing also happens on the UI thread together with unregistering, so
	// the looked-up handle is not released during this task.
	mainThreadStep(func() {
		var handle unsafe.Pointer
		handle, err = s.documents.Get(key)
		if err == nil {
			err = run(handle)
		}
	})
	return err
}

func (s *Surfaces) loadDocument(viewID uint64, req DocumentRequest) error {
	return s.withDocument(viewID, req, func(handle unsafe.Pointer) error {
		if !system.LoadDocument(handle, req.URL) {
			return fmt.Errorf("only http, https, file, and sok addresses can be opened: %q", req.URL)
		}
		return nil
	})
}

// postDocument sends a JSON message to the current plugin document of a region.
func (s *Surfaces) postDocument(viewID uint64, req DocumentRequest) error {
	if !json.Valid(req.Message) {
		return fmt.Errorf("documentPost requires a JSON message")
	}
	return s.withDocument(viewID, req, func(handle unsafe.Pointer) error {
		if !system.PostDocument(handle, string(req.Message)) {
			return fmt.Errorf("document %s shows no plugin document", req.Document)
		}
		return nil
	})
}

// zoomDocument sets the page zoom of the document from the text scale.
func (s *Surfaces) zoomDocument(viewID uint64, req DocumentRequest) error {
	zoom, err := req.ZoomFactor()
	if err != nil {
		return err
	}
	return s.withDocument(viewID, req, func(handle unsafe.Pointer) error {
		if !system.ZoomDocument(handle, zoom) {
			return fmt.Errorf("document zoom %g was rejected", zoom)
		}
		return nil
	})
}

// queryDocument asks a document region for its media, capture and form state (docs/spec/plugins.md#memory-saver). The reply
// of native arrives later on the UI thread, and this call waits for it outside the UI thread.
func (s *Surfaces) queryDocument(viewID uint64, req DocumentRequest) (DocumentReport, error) {
	replies := make(chan string, 1)
	err := s.withDocument(viewID, req, func(handle unsafe.Pointer) error {
		system.QueryDocument(handle, func(reply string) { replies <- reply })
		return nil
	})
	if err != nil {
		return DocumentReport{}, err
	}
	return ParseDocumentReport(req.Document, <-replies)
}

// DocumentBoxes is the reply of documentBoxes: the number of matches of the selector, whether the reply holds fewer matches than
// that number, and the border box and the computed style of each match in document order (docs/spec/native-surfaces.md#box-query).
type DocumentBoxes struct {
	Total     int           `json:"total"`
	Truncated bool          `json:"truncated"`
	Boxes     []DocumentBox `json:"boxes"`
}

// DocumentBox is one match of a box query: its border box in CSS pixels of the region and the requested computed style values.
type DocumentBox struct {
	X      float64           `json:"x"`
	Y      float64           `json:"y"`
	Width  float64           `json:"width"`
	Height float64           `json:"height"`
	Style  map[string]string `json:"style"`
}

// ParseDocumentBoxes turns the box reply of native into DocumentBoxes. A reply {error} is the refusal of native, and its text is the
// error unchanged. A value that is not a box reply, with a field missing or of another type, is an invalid reply.
func ParseDocumentBoxes(reply string) (DocumentBoxes, error) {
	var refusal struct {
		Error *string `json:"error"`
	}
	if err := json.Unmarshal([]byte(reply), &refusal); err == nil && refusal.Error != nil {
		return DocumentBoxes{}, errors.New(*refusal.Error)
	}
	var value struct {
		Total     *int          `json:"total"`
		Truncated *bool         `json:"truncated"`
		Boxes     []DocumentBox `json:"boxes"`
	}
	if err := json.Unmarshal([]byte(reply), &value); err != nil || value.Total == nil || value.Truncated == nil || value.Boxes == nil {
		return DocumentBoxes{}, fmt.Errorf("document boxes answered an invalid reply: %s", reply)
	}
	return DocumentBoxes{Total: *value.Total, Truncated: *value.Truncated, Boxes: value.Boxes}, nil
}

// boxDocument measures the elements of a document region that match selector, with the named CSS property values, and waits for the
// reply of native outside the UI thread (docs/spec/native-surfaces.md#box-query).
func (s *Surfaces) boxDocument(viewID uint64, req DocumentRequest, selector string, properties []string) (DocumentBoxes, error) {
	// The selector is passed to native as a C string, which ends at a NUL character, so a selector with one is refused here.
	if strings.ContainsRune(selector, 0) {
		return DocumentBoxes{}, errors.New("selector must not contain a NUL character")
	}
	if properties == nil {
		properties = []string{}
	}
	encoded, err := json.Marshal(properties)
	if err != nil {
		return DocumentBoxes{}, err
	}
	replies := make(chan string, 1)
	err = s.withDocument(viewID, req, func(handle unsafe.Pointer) error {
		system.BoxDocument(handle, selector, string(encoded), func(reply string) { replies <- reply })
		return nil
	})
	if err != nil {
		return DocumentBoxes{}, err
	}
	return ParseDocumentBoxes(<-replies)
}

// documentInteractionState returns the interactionState of a document region as base64, empty when the web view yields none.
func (s *Surfaces) documentInteractionState(viewID uint64, req DocumentRequest) (string, error) {
	var state string
	err := s.withDocument(viewID, req, func(handle unsafe.Pointer) error {
		var ok bool
		if state, ok = system.DocumentInteractionState(handle); !ok {
			return fmt.Errorf("document %s is closed", req.Document)
		}
		return nil
	})
	return state, err
}

// Approvals is the session-scoped table of the grants of the gated operations of a document region. It lives at the
// host level, shared by every window, because a grant covers an origin for all callers.
type Approvals struct {
	mu     sync.Mutex
	grants map[string]bool
	next   uint64
}

// NewApprovals returns an empty approvals table.
func NewApprovals() *Approvals { return &Approvals{grants: map[string]bool{}} }

// The kinds of the gated operations.
const (
	ApprovalValueRead = "value-read"
	ApprovalAct       = "act"
	ApprovalEvaluate  = "evaluate"
	ApprovalInput     = "input"
)

// Granted reports whether the kind is granted for the origin.
func (a *Approvals) Granted(kind, origin string) bool {
	a.mu.Lock()
	defer a.mu.Unlock()
	return a.grants[kind+"\x00"+origin]
}

// Grant records the grant of the kind for the origin and returns the request identifier of the grant.
func (a *Approvals) Grant(kind, origin string) uint64 {
	a.mu.Lock()
	defer a.mu.Unlock()
	a.grants[kind+"\x00"+origin] = true
	a.next++
	return a.next
}

// Revoke removes the grant of the kind for the origin, or every grant of the kind without an origin.
func (a *Approvals) Revoke(kind, origin string) {
	a.mu.Lock()
	defer a.mu.Unlock()
	if origin == "" {
		for key := range a.grants {
			if strings.HasPrefix(key, kind+"\x00") {
				delete(a.grants, key)
			}
		}
		return
	}
	delete(a.grants, kind+"\x00"+origin)
}

// List returns the granted pairs in a stable order.
func (a *Approvals) List() [][2]string {
	a.mu.Lock()
	defer a.mu.Unlock()
	var list [][2]string
	for key := range a.grants {
		if kind, origin, ok := strings.Cut(key, "\x00"); ok {
			list = append(list, [2]string{kind, origin})
		}
	}
	sort.Slice(list, func(i, j int) bool {
		if list[i][0] != list[j][0] {
			return list[i][0] < list[j][0]
		}
		return list[i][1] < list[j][1]
	})
	return list
}

// DocumentCallError returns the failure of the document region call call with its name (docs/spec/native-host.md#host-calls).
func DocumentCallError(call string, err error) error {
	if err == nil {
		return nil
	}
	return fmt.Errorf("%s: %w", call, err)
}

// DocumentScrollPoint is the settled position of a scroll of the main document, in CSS pixels.
type DocumentScrollPoint struct {
	X float64 `json:"x"`
	Y float64 `json:"y"`
}

// ParseDocumentScrollPoint reads the reply of a scroll: the settled position, or the error that the reply names.
func ParseDocumentScrollPoint(document, reply string) (DocumentScrollPoint, error) {
	var both struct {
		DocumentScrollPoint
		Error string `json:"error"`
	}
	if err := json.Unmarshal([]byte(reply), &both); err != nil {
		return DocumentScrollPoint{}, fmt.Errorf("document %s scroll reply is not JSON: %s", document, reply)
	}
	if both.Error != "" {
		return DocumentScrollPoint{}, fmt.Errorf("document %s did not scroll: %s", document, both.Error)
	}
	return both.DocumentScrollPoint, nil
}

// scrollDocument scrolls the main document of the region to the CSS pixel position and returns the settled position.
// DocumentReadValue is the value of one read of an operable element, or the refusal that names the missing grant.
type DocumentReadValue struct {
	Value   *string `json:"value"`
	Refusal string  `json:"refusal,omitempty"`
	Request uint64  `json:"request,omitempty"`
}

// DocumentActResult is the outcome of one narrow action, or the refusal that names the missing grant.
type DocumentActResult struct {
	OK      bool   `json:"ok"`
	Refusal string `json:"refusal,omitempty"`
	Request uint64 `json:"request,omitempty"`
}

// actDocument runs one narrow action on the operable element ref of the frame at path under the act grant of the
// origin of that frame. The first reply of native names the origin and the classification of the element — a submit
// control or a field of a form — and a submit control or a form field of an origin without the act grant answers the
// refusal; every other element runs.
func (s *Surfaces) actDocument(viewID uint64, req DocumentRequest, approvals *Approvals, path string, ref, action int, value string) (DocumentActResult, error) {
	answers := make(chan string, 2)
	err := s.withDocument(viewID, req, func(handle unsafe.Pointer) error {
		system.ActDocument(handle, path, ref, action, value, false, func(reply string) { answers <- reply })
		return nil
	})
	if err != nil {
		return DocumentActResult{}, err
	}
	var probe struct {
		Origin    string `json:"origin"`
		Submit    bool   `json:"submit"`
		FormField bool   `json:"formField"`
		Error     string `json:"error"`
	}
	if err := json.Unmarshal([]byte(<-answers), &probe); err != nil || probe.Error != "" {
		return DocumentActResult{}, fmt.Errorf("document %s act probe failed: %s", req.Document, probe.Error)
	}
	if probe.Submit || (probe.FormField && !approvals.Granted(ApprovalAct, probe.Origin)) {
		return DocumentActResult{Refusal: "act requires approval", Request: approvals.Grant("request", probe.Origin)}, nil
	}
	err = s.withDocument(viewID, req, func(handle unsafe.Pointer) error {
		system.ActDocument(handle, path, ref, action, value, true, func(reply string) { answers <- reply })
		return nil
	})
	if err != nil {
		return DocumentActResult{}, err
	}
	var full struct {
		OK     bool   `json:"ok"`
		Origin string `json:"origin"`
		Error  string `json:"error"`
	}
	if err := json.Unmarshal([]byte(<-answers), &full); err != nil || full.Error != "" {
		return DocumentActResult{}, fmt.Errorf("document %s act failed: %s", req.Document, full.Error)
	}
	if full.Origin != probe.Origin {
		return DocumentActResult{}, fmt.Errorf("document %s act origin changed during the act", req.Document)
	}
	return DocumentActResult{OK: full.OK}, nil
}

// DocumentEvalResult is the result of one evaluation, or the refusal that names the missing grant.
type DocumentEvalResult struct {
	Value   json.RawMessage `json:"value,omitempty"`
	Refusal string          `json:"refusal,omitempty"`
	Request uint64          `json:"request,omitempty"`
}

// DocumentInputResult is the outcome of one coordinate input action.
type DocumentInputResult struct {
	OK    bool   `json:"ok"`
	Error string `json:"error,omitempty"`
}

// DocumentCaptureResult is the result of one capture.
type DocumentCaptureResult struct {
	Path    string `json:"path,omitempty"`
	Frames  string `json:"frames,omitempty"`
	Count   int    `json:"count,omitempty"`
	Limited bool   `json:"limited,omitempty"`
	Error   string `json:"error,omitempty"`
}

// captureDocument captures the region in the mode that the caller names.
func (s *Surfaces) captureDocument(viewID uint64, req DocumentRequest, mode, everyMs, count, forMs int) (DocumentCaptureResult, error) {
	answers := make(chan string, 1)
	err := s.withDocument(viewID, req, func(handle unsafe.Pointer) error {
		system.CaptureDocument(handle, mode, everyMs, count, forMs, func(reply string) { answers <- reply })
		return nil
	})
	if err != nil {
		return DocumentCaptureResult{}, err
	}
	var full DocumentCaptureResult
	if err := json.Unmarshal([]byte(<-answers), &full); err != nil {
		return DocumentCaptureResult{}, fmt.Errorf("document %s capture reply is not JSON", req.Document)
	}
	if full.Error != "" {
		return DocumentCaptureResult{}, fmt.Errorf("document %s capture failed: %s", req.Document, full.Error)
	}
	return full, nil
}

// inputDocument dispatches one coordinate input action on the region viewport.
func (s *Surfaces) inputDocument(viewID uint64, req DocumentRequest, approvals *Approvals, action int, x, y, dx, dy float64, key string) (DocumentInputResult, error) {
	answers := make(chan string, 1)
	err := s.withDocument(viewID, req, func(handle unsafe.Pointer) error {
		system.InputDocument(handle, action, x, y, dx, dy, key, func(reply string) { answers <- reply })
		return nil
	})
	if err != nil {
		return DocumentInputResult{}, err
	}
	var full struct {
		OK    bool   `json:"ok"`
		Error string `json:"error"`
	}
	if err := json.Unmarshal([]byte(<-answers), &full); err != nil {
		return DocumentInputResult{}, fmt.Errorf("document %s input reply is not JSON", req.Document)
	}
	if full.Error != "" {
		return DocumentInputResult{}, fmt.Errorf("document %s input failed: %s", req.Document, full.Error)
	}
	return DocumentInputResult{OK: full.OK}, nil
}

// evalDocument evaluates a JavaScript expression in the content world of the frame at path under the evaluate grant.
func (s *Surfaces) evalDocument(viewID uint64, req DocumentRequest, approvals *Approvals, path, source string, awaitPromise bool) (DocumentEvalResult, error) {
	answers := make(chan string, 2)
	err := s.withDocument(viewID, req, func(handle unsafe.Pointer) error {
		system.EvalDocument(handle, path, source, awaitPromise, false, func(reply string) { answers <- reply })
		return nil
	})
	if err != nil {
		return DocumentEvalResult{}, err
	}
	var probe struct {
		Origin string `json:"origin"`
		Error  string `json:"error"`
	}
	if err := json.Unmarshal([]byte(<-answers), &probe); err != nil || probe.Error != "" {
		return DocumentEvalResult{}, fmt.Errorf("document %s eval probe failed: %s", req.Document, probe.Error)
	}
	if !approvals.Granted(ApprovalEvaluate, probe.Origin) {
		return DocumentEvalResult{Refusal: "evaluate requires approval", Request: approvals.Grant("request", probe.Origin)}, nil
	}
	err = s.withDocument(viewID, req, func(handle unsafe.Pointer) error {
		system.EvalDocument(handle, path, source, awaitPromise, true, func(reply string) { answers <- reply })
		return nil
	})
	if err != nil {
		return DocumentEvalResult{}, err
	}
	var full struct {
		Value  json.RawMessage `json:"value"`
		Origin string          `json:"origin"`
		Error  string          `json:"error"`
	}
	if err := json.Unmarshal([]byte(<-answers), &full); err != nil || full.Error != "" {
		return DocumentEvalResult{}, fmt.Errorf("document %s eval failed: %s", req.Document, full.Error)
	}
	if full.Origin != probe.Origin {
		return DocumentEvalResult{}, fmt.Errorf("document %s eval origin changed during the evaluation", req.Document)
	}
	return DocumentEvalResult{Value: full.Value}, nil
}

// confirmGrant shows the confirmation panel of the region and records the grant of a positive answer.
func (s *Surfaces) confirmGrant(viewID uint64, req DocumentRequest, approvals *Approvals, kind, origin, summary string) (bool, error) {
	answers := make(chan string, 1)
	err := s.withDocument(viewID, req, func(handle unsafe.Pointer) error {
		system.ConfirmDocument(handle, kind, origin, summary, func(reply string) { answers <- reply })
		return nil
	})
	if err != nil {
		return false, err
	}
	var answer struct {
		Granted bool   `json:"granted"`
		Error   string `json:"error"`
	}
	if err := json.Unmarshal([]byte(<-answers), &answer); err != nil || answer.Error != "" {
		return false, fmt.Errorf("document %s confirmation failed: %s", req.Document, answer.Error)
	}
	if answer.Granted {
		approvals.Grant(kind, origin)
	}
	return answer.Granted, nil
}

// readDocument reads the value of the operable element ref of the frame at path under the value-read grant of the
// origin of that frame. The first reply of native names the origin without a value; a grant of that origin answers the
// value, and no grant answers the refusal with the request identifier of a grant that the person has not given.
func (s *Surfaces) readDocument(viewID uint64, req DocumentRequest, approvals *Approvals, path string, ref int) (DocumentReadValue, error) {
	answers := make(chan string, 2)
	err := s.withDocument(viewID, req, func(handle unsafe.Pointer) error {
		system.ReadDocument(handle, path, ref, false, func(reply string) { answers <- reply })
		return nil
	})
	if err != nil {
		return DocumentReadValue{}, err
	}
	var probe struct {
		Origin string `json:"origin"`
		Error  string `json:"error"`
	}
	if err := json.Unmarshal([]byte(<-answers), &probe); err != nil || probe.Error != "" {
		return DocumentReadValue{}, fmt.Errorf("document %s read probe failed: %s", req.Document, probe.Error)
	}
	if !approvals.Granted(ApprovalValueRead, probe.Origin) {
		return DocumentReadValue{Refusal: "value-read requires approval", Request: approvals.Grant("request", probe.Origin)}, nil
	}
	err = s.withDocument(viewID, req, func(handle unsafe.Pointer) error {
		system.ReadDocument(handle, path, ref, true, func(reply string) { answers <- reply })
		return nil
	})
	if err != nil {
		return DocumentReadValue{}, err
	}
	var full struct {
		Value  *string `json:"value"`
		Origin string  `json:"origin"`
		Error  string  `json:"error"`
	}
	if err := json.Unmarshal([]byte(<-answers), &full); err != nil || full.Error != "" {
		return DocumentReadValue{}, fmt.Errorf("document %s read failed: %s", req.Document, full.Error)
	}
	if full.Origin != probe.Origin {
		return DocumentReadValue{}, fmt.Errorf("document %s read origin changed during the read", req.Document)
	}
	return DocumentReadValue{Value: full.Value}, nil
}

func (s *Surfaces) scrollDocument(viewID uint64, req DocumentRequest, x, y float64) (DocumentScrollPoint, error) {
	replies := make(chan string, 1)
	err := s.withDocument(viewID, req, func(handle unsafe.Pointer) error {
		system.ScrollDocument(handle, x, y, func(reply string) { replies <- reply })
		return nil
	})
	if err != nil {
		return DocumentScrollPoint{}, err
	}
	return ParseDocumentScrollPoint(req.Document, <-replies)
}

// goDocument runs history navigation, opening a history entry, reload, and stop, and returns whether it ran.
func (s *Surfaces) goDocument(viewID uint64, req DocumentRequest) (bool, error) {
	action, offset, err := DocumentGoAction(req)
	if err != nil {
		return false, err
	}
	var done bool
	err = s.withDocument(viewID, req, func(handle unsafe.Pointer) error {
		done = system.GoDocument(handle, action, offset)
		return nil
	})
	return done, err
}

func (s *Surfaces) detachDocument(viewID uint64, req DocumentRequest) error {
	key, err := s.checkDocument(viewID, req)
	if err != nil {
		return err
	}
	// Unregistering and closing run as one task of the UI thread. No other task uses the handle in between.
	mainThreadStep(func() {
		var handle unsafe.Pointer
		handle, err = s.documents.Remove(key)
		if err == nil && handle != nil {
			system.CloseDocument(handle)
		}
		if err == nil {
			s.streams.RemoveRegion(key)
		}
	})
	if err != nil {
		return err
	}
	s.windowChanged()
	return nil
}

// surfaceTerminated removes the subscriptions of a surface whose WebContent process ended and turns off the element streams that lose their last
// subscriber. The regions stay attached until the framework reloads the page, which commits a new document, so they keep their request collection
// and their request logs. The requests to the documents of the surface end with 1003, because no reply comes from an ended process.
func (s *Surfaces) surfaceTerminated(viewID uint64) {
	surface := s.surfaceOf(viewID)
	if surface == "" {
		return
	}
	s.host.relay.Abandon(func(t relayTarget) bool { return t.owner == s && t.surface == surface })
	mainThreadStep(func() {
		for _, effect := range s.streams.RemovePage(surface) {
			if err := s.applyStreamEffects([]StreamEffect{effect}); err != nil {
				LogError("document stream "+effect.Key.Name, err)
			}
		}
	})
}

// closeSurfaceDocuments closes all document regions of a surface. Call it on the UI thread.
func (s *Surfaces) closeSurfaceDocuments(surface, caller string) {
	s.closeSurfaceDocumentsWith(surface, caller, system.CloseDocument)
}

// closeSurfaceDocumentsWith ends the view and the documents of surface in the host state and closes each document region with
// closeDocument, which is the native close of the platform. caller names the cause of the close for host.view.killed. The documents
// close before the window change is announced. Call it on the UI thread.
func (s *Surfaces) closeSurfaceDocumentsWith(surface, caller string, closeDocument func(unsafe.Pointer)) {
	// The view of the surface closes with its documents (docs/spec/logging.md#principles), so no presentation can end its wait.
	s.viewRecords().recordEnd(surface, caller)
	s.endPresentationWait(surface, "closed")
	if channel, ok := s.documents.view(surface); ok && s.sourceOriginState().retire(surface, channel.generation) {
		s.windowEvent("view-source-ended", map[string]any{"plugin": channel.plugin, "surface": surface, "generation": channel.generation})
	}
	// The regions close with their documents, so their request logs are released.
	s.streams.RemoveSurface(surface)
	handles := s.documents.RemoveSurface(surface)
	for _, handle := range handles {
		closeDocument(handle)
	}
	if len(handles) > 0 {
		s.windowChanged()
	}
}

// surfaceCommitted registers and cleans up the previous document and the image regions when the surface page started to show a new document.
// The new document creates its own entries and document regions again.
func (s *Surfaces) surfaceCommitted(viewID uint64, url string) {
	surface := s.surfaceOf(viewID)
	if surface == "" {
		return
	}
	mainThreadStep(func() {
		// The URL is noted before the documents close, so the end record of the view states the committed document.
		s.viewRecords().noteCommitted(surface, url)
		s.closeSurfaceDocuments(surface, "document-committed")
		s.closeSurfaceImages(surface)
		delete(s.compositionRevisions, surface)
		s.images.BeginGeneration(surface)
	})
	s.surfacesClosed([]string{surface})
}

// setDocumentsBackground blurs the document and image regions while a dialog is open. Call it on the UI thread.
func (s *Surfaces) setDocumentsBackground(enabled bool) {
	s.mu.Lock()
	dialog := s.dialogSurface
	s.mu.Unlock()
	// The regions of the dialog surface are the dialog itself, so the dialog leaves them unblurred.
	for key, handle := range s.documents.Entries() {
		system.SetDocumentBackground(handle, enabled && key.Surface != dialog)
	}
	for key, handle := range s.images.Entries() {
		system.SetImageBackground(handle, enabled && key.Surface != dialog)
	}
}

// seatImageBackground blurs a registered image region when a dialog is open. It reads the dialog on the UI thread after
// the region is registered, so a later change of the dialog, whose task runs on the same thread, finds the region.
func (s *Surfaces) seatImageBackground(surface string, handle unsafe.Pointer) {
	system.SetImageBackground(handle, s.backgroundOf(surface))
}

// The event goes to the app DOM, and the receiver of the module checks the surface owner of the payload.
func (s *Surfaces) emitToSurface(surface, name string, data any) {
	if s.views[surface] == nil {
		LogInfo("document", fmt.Sprintf("native event %s of closed surface %q arrived after the surface closed", name, surface))
		return
	}
	s.windowEvent(name, data)
}

// imageChanged sends the image region event only to the owning surface and notifies the host.window watchers. It is called on the UI thread.
func (s *Surfaces) imageChanged(key ImageKey, event string) {
	// Every event of a native region is recorded with its whole body before it is relayed (docs/spec/diagnostics.md).
	PerformanceObserve("host", func() map[string]any {
		return map[string]any{"event": "region", "surface": key.Surface, "name": key.Name, "body": json.RawMessage(event)}
	})
	if refreshRate, frame, err := frameEvent(event); frame || err != nil {
		if err != nil {
			LogError("image frame "+key.Name, err)
			return
		}
		s.sendFrameTick(key, refreshRate)
		return
	}
	if err := RecordInputRelay(key.Surface, key.Name, event); err != nil {
		LogError("input relay", err)
	}
	payload := map[string]any{"surface": key.Surface, "name": key.Name, "event": json.RawMessage(event)}
	s.emitToSurface(key.Surface, "image-event", payload)
	s.windowChanged()
}

// frameEvent reads the display frame that a region reports for its frame request: frame is true for an event of type frame, and
// refreshRate is its refresh rate, or nil for a window on no screen (docs/spec/native-surfaces.md#copy-path-frames).
func frameEvent(event string) (refreshRate *int, frame bool, err error) {
	var report struct {
		Type        string `json:"type"`
		RefreshRate *int   `json:"refreshRate"`
	}
	if err := json.Unmarshal([]byte(event), &report); err != nil {
		return nil, false, fmt.Errorf("region event %s: %w", event, err)
	}
	return report.RefreshRate, report.Type == "frame", nil
}

// sendFrameTick ends the frame requests of a region at its display frame and sends their answer to the supplier: the tick, or the
// refusal noScreen of a read request of a window on no screen, which names the window. The region reports the frame on the main thread,
// which sends the answer as it sends a released surface.
func (s *Surfaces) sendFrameTick(key ImageKey, refreshRate *int) {
	frame, ok := s.images.FrameTick(key, refreshRate)
	if !ok {
		return
	}
	tick := frame.Tick
	body, err := json.Marshal(frame.Body(s.window.Name()))
	if err == nil {
		err = s.sidecars.Send(tick.Owner, tick.Sidecar, key.Surface, body)
	}
	if err != nil {
		LogError("image tick "+key.Name, err)
	}
}

// attachImage creates a hidden image region inside a surface. It is an error when the same name already exists.
func (s *Surfaces) attachImage(viewID uint64, req ImageRequest) error {
	key, err := s.checkImage(viewID, req)
	if err != nil {
		return err
	}
	return s.attachCheckedImage(key, req)
}

// attachCheckedImage creates the image region of key, which checkImage accepted for the caller.
func (s *Surfaces) attachCheckedImage(key ImageKey, req ImageRequest) error {
	if req.Sidecar == "" {
		return fmt.Errorf("image %q: attach requires a sidecar", req.Name)
	}
	var err error
	mainThreadStep(func() { err = s.attachImageOnMain(key, req) })
	if err != nil {
		return err
	}
	s.windowChanged()
	return s.sendImageDrawing()
}

// attachImageOnMain checks the request, takes the name and creates the region in one step of the main thread. A close of the surface, a reload of its page and a detach
// run on the main thread too, so each of them runs before or after the whole attach and finds no name without its region.
func (s *Surfaces) attachImageOnMain(key ImageKey, req ImageRequest) error {
	if err := s.pendingImageDetachError(key.Surface); err != nil {
		return err
	}
	present, err := s.requireRegion(key.Surface, key.Name, "image", req.Sidecar)
	if err != nil {
		return err
	}
	lease := present == "lease"
	if err := s.images.Reserve(key, &ImageOwner{SidecarName: req.Sidecar, SidecarOwner: s, Lease: lease}); err != nil {
		return err
	}
	handle, err := s.createImage(key, req, lease)
	if err != nil {
		if _, removed := s.images.Remove(key); removed != nil {
			LogError(fmt.Sprintf("image %s", key.Name), fmt.Errorf("remove the reserved image: %w", removed))
		}
		return err
	}
	if !s.images.Set(key, handle) {
		system.CloseImage(handle)
		return fmt.Errorf("image %q lost its name while it was created", key.Name)
	}
	// The dialog is read in the step that registers the region, so a later change of the dialog, which runs on the same thread, finds the region.
	s.seatImageBackground(key.Surface, handle)
	return nil
}

// createImage creates the region of key in its surface. Call it on the main thread. The window state is read before the region counts as attached, so its first
// drawing state is exact (docs/spec/native-surfaces.md#image-regions).
func (s *Surfaces) createImage(key ImageKey, req ImageRequest, lease bool) (unsafe.Pointer, error) {
	if err := s.readOnScreen(); err != nil {
		return nil, err
	}
	view := s.views[key.Surface]
	if view == nil || view.handle == nil {
		return nil, fmt.Errorf("surface %q has no view", key.Surface)
	}
	// A region in the lease mode tells its supplier each surface that it stops holding (docs/spec/native-surfaces.md#image-regions).
	var released func(generation, raster uint64, sequence int)
	if lease {
		released = func(generation, raster uint64, sequence int) {
			body, err := json.Marshal(ReleasedReply(key.Name, generation, raster, sequence))
			if err == nil {
				err = s.sidecars.Send(s, req.Sidecar, key.Surface, body)
			}
			if err != nil {
				LogError(fmt.Sprintf("image %s released", key.Name), err)
			}
		}
	}
	return system.CreateImage(view.handle, key.Name, func(event string) {
		s.imageChanged(key, event)
	}, released)
}

// withImage runs run on the UI thread for an open image region.
func (s *Surfaces) withImage(viewID uint64, req ImageRequest, run func(handle unsafe.Pointer) error) error {
	key, err := s.checkImage(viewID, req)
	if err != nil {
		return err
	}
	if _, err := s.requireRegion(key.Surface, key.Name, "image", ""); err != nil {
		return err
	}
	// The lookup and the use run as one task of the UI thread. Closing also happens on the UI thread together with unregistering, so
	// the looked-up handle is not released during this task.
	mainThreadStep(func() {
		var handle unsafe.Pointer
		handle, err = s.images.Get(key)
		if err == nil {
			err = run(handle)
		}
	})
	return err
}

func (s *Surfaces) focusImage(viewID uint64, req ImageRequest) error {
	err := s.withImage(viewID, req, func(handle unsafe.Pointer) error {
		system.FocusImage(handle)
		return nil
	})
	if err == nil {
		s.windowChanged()
	}
	return err
}

func (s *Surfaces) caretImage(viewID uint64, req ImageRequest, x, y, w, h float64) error {
	return s.withImage(viewID, req, func(handle unsafe.Pointer) error {
		system.CaretImage(handle, x, y, w, h)
		return nil
	})
}

func (s *Surfaces) textImage(viewID uint64, req ImageRequest, text string) error {
	return s.withImage(viewID, req, func(handle unsafe.Pointer) error {
		system.TextImage(handle, text)
		return nil
	})
}

// closeSurfaceImages closes all image regions of a surface. Call it on the UI thread.
func (s *Surfaces) closeSurfaceImages(surface string) {
	s.images.CloseSurface(surface, func(handle unsafe.Pointer) {
		system.CloseImage(handle)
	})
	// Announces the region change.
}

func (s *Surfaces) detachImage(viewID uint64, req ImageRequest) error {
	key, err := s.checkImage(viewID, req)
	if err != nil {
		return err
	}
	// Unregistering and closing run as one task of the UI thread. No other task uses the handle in between.
	mainThreadStep(func() {
		var handle unsafe.Pointer
		handle, err = s.images.Remove(key)
		if err == nil && handle != nil {
			system.CloseImage(handle)
		}
	})
	if err != nil {
		return err
	}
	s.windowChanged()
	return nil
}

// Stream names of a document region (docs/spec/native-surfaces.md#document-streams).
const (
	streamElements    = "elements"
	streamInteractive = "interactive"
	streamRequests    = "requests"
)

// streamNativeOn reports whether native collects a stream only while it has a subscriber: the element snapshot and the interactive
// frames turn on with the first subscription and off with the last. The request collection runs while the region exists.
func streamNativeOn(stream string) bool {
	return stream == streamElements || stream == streamInteractive
}

// requestLogLimit is the number of request entries that a document region keeps for a new subscription.
const requestLogLimit = 200

// checkStream returns the error for a stream name that is neither elements nor requests.
func checkStream(name string) error {
	if name != streamElements && name != streamInteractive && name != streamRequests {
		return fmt.Errorf("unknown document stream %q", name)
	}
	return nil
}

// DocumentSubscription is the reply of a stream subscription: the handle that ends it.
type DocumentSubscription struct {
	Handle uint64 `json:"handle"`
}

// StreamEffect is a change of the collection of a stream of a document region. The caller applies it to the native document with
// the same key, and the effect of a removal is the turn off of a stream that has no subscriber.
type StreamEffect struct {
	Key    DocumentKey
	Stream string
	On     bool
}

// StreamDelivery is one message of a document stream for one subscription. It is sent only to the surface that made the subscription.
type StreamDelivery struct {
	Surface string
	Handle  uint64
	Stream  string
	Message json.RawMessage
}

// StreamResult is the outcome of a stream message of native. Ack is true for a snapshot, and native is acknowledged with Seq after the deliveries.
type StreamResult struct {
	Deliveries []StreamDelivery
	Ack        bool
	Seq        uint64
}

// StreamAckRefusal is the error of an acknowledgement that native refuses. It names the document, the stream and the seq.
func StreamAckRefusal(key DocumentKey, stream string, seq uint64) error {
	return fmt.Errorf("document %q stream %s: seq %d was not sent", key.Name, stream, seq)
}

type streamSubscriptionState struct {
	key    DocumentKey
	stream string
}

// streamLog is the request log of a document region: the most recent entries and the number of entries that the log dropped since the last reset.
type streamLog struct {
	entries []json.RawMessage
	dropped int64
}

// DocumentStreams are the stream subscriptions and the request logs of the document regions of a window. The host counts the subscriptions of each
// region and stream; the first elements subscription turns the collection of the element tree on and the last removal turns it off. A region collects
// its requests and keeps its request log from its attach to its removal, whether a page subscribes or not (docs/spec/native-surfaces.md#document-streams).
// It does not call native, so the caller applies the returned effects on the UI thread.
type DocumentStreams struct {
	mu   sync.Mutex
	next uint64
	subs map[uint64]streamSubscriptionState
	logs map[DocumentKey]*streamLog
}

func NewDocumentStreams() *DocumentStreams {
	return &DocumentStreams{subs: map[uint64]streamSubscriptionState{}, logs: map[DocumentKey]*streamLog{}}
}

// countLocked returns the subscriptions of a stream of a region. The caller holds mu.
func (d *DocumentStreams) countLocked(key DocumentKey, stream string) int {
	n := 0
	for _, sub := range d.subs {
		if sub.key == key && sub.stream == stream {
			n++
		}
	}
	return n
}

// Subscribers returns the number of subscriptions of a stream of a region.
func (d *DocumentStreams) Subscribers(key DocumentKey, stream string) int {
	d.mu.Lock()
	defer d.mu.Unlock()
	return d.countLocked(key, stream)
}

// LogState returns the number of entries in the request log of a region, the number of entries it dropped since the last reset, and whether the
// region has a request log.
func (d *DocumentStreams) LogState(key DocumentKey) (int, int64, bool) {
	d.mu.Lock()
	defer d.mu.Unlock()
	log := d.logs[key]
	if log == nil {
		return 0, 0, false
	}
	return len(log.entries), log.dropped, true
}

// logMessage is the entries message of the request log: the entries and the dropped count.
func logMessage(log *streamLog) (json.RawMessage, error) {
	entries := log.entries
	if entries == nil {
		// default: an empty log is sent as an empty array, so the page reads entries as a list in every message.
		entries = []json.RawMessage{}
	}
	return json.Marshal(struct {
		Type    string            `json:"type"`
		Entries []json.RawMessage `json:"entries"`
		Dropped int64             `json:"dropped"`
	}{"entries", entries, log.dropped})
}

// Attach creates the request log of a region that is being attached and returns the effect that turns its request collection on. It is an error
// when the region already has a request log.
func (d *DocumentStreams) Attach(key DocumentKey) ([]StreamEffect, error) {
	d.mu.Lock()
	defer d.mu.Unlock()
	if d.logs[key] != nil {
		return nil, fmt.Errorf("document %q already has a request log", key.Name)
	}
	d.logs[key] = &streamLog{}
	return []StreamEffect{{Key: key, Stream: streamRequests, On: true}}, nil
}

// Subscribe registers a subscription of stream on the region key and returns its handle, the effects to apply, and the first message
// of the subscriber. The first message of a requests subscription is the request log; an elements or interactive subscription has
// none, and native sends its first snapshot or folded value when the stream turns on. A requests subscription of a region without a
// request log is an error.
func (d *DocumentStreams) Subscribe(key DocumentKey, stream string) (uint64, []StreamEffect, json.RawMessage, error) {
	if err := checkStream(stream); err != nil {
		return 0, nil, nil, err
	}
	d.mu.Lock()
	defer d.mu.Unlock()
	var initial json.RawMessage
	if stream == streamRequests {
		log := d.logs[key]
		if log == nil {
			return 0, nil, nil, fmt.Errorf("document %q has no request log", key.Name)
		}
		message, err := logMessage(log)
		if err != nil {
			return 0, nil, nil, err
		}
		initial = message
	}
	d.next++
	handle := d.next
	d.subs[handle] = streamSubscriptionState{key: key, stream: stream}
	var effects []StreamEffect
	if streamNativeOn(stream) && d.countLocked(key, stream) == 1 {
		effects = append(effects, StreamEffect{Key: key, Stream: stream, On: true})
	}
	return handle, effects, initial, nil
}

// Abandon removes a subscription whose stream native refused to turn on. It returns no effect because native did not turn the stream on.
func (d *DocumentStreams) Abandon(handle uint64) {
	d.mu.Lock()
	defer d.mu.Unlock()
	delete(d.subs, handle)
}

// Unsubscribe ends the subscription handle of the region key. It is an error when the handle is not a subscription of that region.
func (d *DocumentStreams) Unsubscribe(key DocumentKey, handle uint64) ([]StreamEffect, error) {
	d.mu.Lock()
	defer d.mu.Unlock()
	sub, ok := d.subs[handle]
	if !ok || sub.key != key {
		return nil, fmt.Errorf("document stream handle %d is not subscribed to document %q", handle, key.Name)
	}
	delete(d.subs, handle)
	var effects []StreamEffect
	if streamNativeOn(sub.stream) && d.countLocked(key, sub.stream) == 0 {
		effects = append(effects, StreamEffect{Key: key, Stream: sub.stream, On: false})
	}
	return effects, nil
}

// removeSubscriptionsLocked removes the subscriptions that match and returns the turn-off effects of the element streams that lose their last
// subscriber. The request collection of a region does not depend on its subscriptions, so it has no effect. The caller holds mu.
func (d *DocumentStreams) removeSubscriptionsLocked(match func(DocumentKey) bool) []StreamEffect {
	lost := map[StreamEffect]bool{}
	for handle, sub := range d.subs {
		if !match(sub.key) {
			continue
		}
		delete(d.subs, handle)
		lost[StreamEffect{Key: sub.key, Stream: sub.stream}] = true
	}
	var effects []StreamEffect
	for effect := range lost {
		if streamNativeOn(effect.Stream) && d.countLocked(effect.Key, effect.Stream) == 0 {
			effects = append(effects, StreamEffect{Key: effect.Key, Stream: effect.Stream, On: false})
		}
	}
	sort.Slice(effects, func(i, j int) bool {
		a, b := effects[i], effects[j]
		if a.Key.Surface != b.Key.Surface {
			return a.Key.Surface < b.Key.Surface
		}
		if a.Key.Name != b.Key.Name {
			return a.Key.Name < b.Key.Name
		}
		return a.Stream < b.Stream
	})
	return effects
}

// removeRegionsLocked removes the subscriptions and the request logs of the closed regions that match. A closed region has no native stream left
// to turn off, so no effect is returned. The caller holds mu.
func (d *DocumentStreams) removeRegionsLocked(match func(DocumentKey) bool) {
	d.removeSubscriptionsLocked(match)
	for key := range d.logs {
		if match(key) {
			delete(d.logs, key)
		}
	}
}

// RemoveRegion removes the subscriptions of a closed region and releases its request log.
func (d *DocumentStreams) RemoveRegion(key DocumentKey) {
	d.mu.Lock()
	defer d.mu.Unlock()
	d.removeRegionsLocked(func(k DocumentKey) bool { return k == key })
}

// RemoveSurface removes the subscriptions and the request logs of the regions of a surface whose regions close: its page loaded a new document,
// or the surface or its window closed.
func (d *DocumentStreams) RemoveSurface(surface string) {
	d.mu.Lock()
	defer d.mu.Unlock()
	d.removeRegionsLocked(func(k DocumentKey) bool { return k.Surface == surface })
}

// RemovePage removes the subscriptions of the page of a surface whose web content process ended and returns the turn-off effects of the element
// streams that lose their last subscriber. The regions of the surface remain until the page loads again, so they keep their request collection
// and their request logs.
func (d *DocumentStreams) RemovePage(surface string) []StreamEffect {
	d.mu.Lock()
	defer d.mu.Unlock()
	return d.removeSubscriptionsLocked(func(k DocumentKey) bool { return k.Surface == surface })
}

// Deliver handles one stream message of native for the region key. It returns the deliveries to the subscriptions of the stream, and for a
// snapshot the seq that native is acknowledged with after the deliveries. A request entry for a region without a request log arrives after the
// removal of the region, whose document is closing, so it is not kept.
func (d *DocumentStreams) Deliver(key DocumentKey, value string) (StreamResult, error) {
	var envelope struct {
		Stream  string          `json:"stream"`
		Message json.RawMessage `json:"message"`
	}
	if err := json.Unmarshal([]byte(value), &envelope); err != nil {
		return StreamResult{}, errors.New("document stream message is not JSON")
	}
	var message struct {
		Type    string            `json:"type"`
		Seq     *uint64           `json:"seq"`
		Entries []json.RawMessage `json:"entries"`
	}
	if err := json.Unmarshal(envelope.Message, &message); err != nil {
		return StreamResult{}, errors.New("document stream message is not JSON")
	}
	if err := checkStream(envelope.Stream); err != nil {
		return StreamResult{}, err
	}
	d.mu.Lock()
	defer d.mu.Unlock()
	switch {
	case envelope.Stream == streamInteractive && message.Type == "frames":
		if message.Seq == nil {
			return StreamResult{}, errors.New(`document stream "interactive" frames message has no seq`)
		}
		deliveries := d.deliveriesLocked(key, streamInteractive, envelope.Message)
		return StreamResult{Deliveries: deliveries, Ack: true, Seq: *message.Seq}, nil
	case envelope.Stream == streamElements && message.Type == "snapshot":
		if message.Seq == nil {
			return StreamResult{}, errors.New(`document stream "elements" snapshot has no seq`)
		}
		deliveries := d.deliveriesLocked(key, streamElements, envelope.Message)
		return StreamResult{Deliveries: deliveries, Ack: true, Seq: *message.Seq}, nil
	case envelope.Stream == streamRequests && message.Type == "entries":
		if message.Entries == nil {
			return StreamResult{}, errors.New(`document stream "requests" entries message has no entries`)
		}
		log := d.logs[key]
		if log == nil {
			return StreamResult{}, nil
		}
		log.entries = append(log.entries, message.Entries...)
		if overflow := len(log.entries) - requestLogLimit; overflow > 0 {
			log.dropped += int64(overflow)
			log.entries = append([]json.RawMessage(nil), log.entries[overflow:]...)
		}
		body, err := json.Marshal(struct {
			Type    string            `json:"type"`
			Entries []json.RawMessage `json:"entries"`
			Dropped int64             `json:"dropped"`
		}{"entries", message.Entries, log.dropped})
		if err != nil {
			return StreamResult{}, err
		}
		return StreamResult{Deliveries: d.deliveriesLocked(key, streamRequests, body)}, nil
	case message.Type == "reset":
		if envelope.Stream == streamRequests {
			if log := d.logs[key]; log != nil {
				log.entries = nil
				log.dropped = 0
			}
		}
		return StreamResult{Deliveries: d.deliveriesLocked(key, envelope.Stream, json.RawMessage(`{"type":"reset"}`))}, nil
	default:
		return StreamResult{}, fmt.Errorf("document stream %q sent an unknown message type %q", envelope.Stream, message.Type)
	}
}

// deliveriesLocked returns the message for each subscription of a stream of the region, in the order of the handles. The caller holds mu.
func (d *DocumentStreams) deliveriesLocked(key DocumentKey, stream string, body json.RawMessage) []StreamDelivery {
	var handles []uint64
	for handle, sub := range d.subs {
		if sub.key == key && sub.stream == stream {
			handles = append(handles, handle)
		}
	}
	sort.Slice(handles, func(i, j int) bool { return handles[i] < handles[j] })
	deliveries := make([]StreamDelivery, 0, len(handles))
	for _, handle := range handles {
		deliveries = append(deliveries, StreamDelivery{Surface: key.Surface, Handle: handle, Stream: stream, Message: body})
	}
	return deliveries
}

// viewChannelPath is the path of the view channel script in the bundled frontend, where the staging tool places the plugin-api package.
const viewChannelPath = "modules/@soksak/plugin-api/view-start.js"

// viewChannelScript is the text of the view channel script that each view configuration runs before its page.
var viewChannelScript string

// viewChannelMarker is the field that each host message to a view carries.
const viewChannelMarker = 1

// viewChannel is the channel of one view surface: the plugin of its view and its ready document. An empty document means that no
// ready document is recorded.
type viewChannel struct {
	// Captured from the committed ViewStart before page load. This belongs to
	// this generation, not the window's later shown project or a first send.
	projectRoot  string
	projectBound bool
	plugin       string
	generation   uint64
	handle       unsafe.Pointer
	document     string
	// timeOrigin is the performance.timeOrigin that the ready document states; its page.start must state the same value.
	timeOrigin float64
	// processReady is set by the first ready message of the view, which writes host.trace.view.process-ready once.
	processReady bool
	// navigations is the navigation count that the last document state of the view reported. A higher count starts a new document.
	navigations uint64
	// calls holds the command of each call request of the view that the main page has not answered, by id.
	calls map[uint64]string
	// called is set by the first call request of the view. A view.error before it reaches the workbench as view-stopped.
	called bool
}

// openViewCall is a call request of a view that was open when the view process ended.
type openViewCall struct {
	plugin  string
	command string
	id      uint64
}

// trackViewCall records the call request id with command as open. It runs when the request is forwarded to the main page.
func (d *Documents) trackViewCall(surface string, generation, id uint64, command string) bool {
	d.mu.Lock()
	defer d.mu.Unlock()
	if channel, ok := d.views[surface]; ok && channel.generation == generation {
		channel.calls[id] = command
		channel.called = true
		return true
	}
	return false
}

// answerViewCall records that the main page answered the call request id of the view of surface, so the call is no longer open.
func (d *Documents) answerViewCall(surface string, generation, id uint64) {
	d.mu.Lock()
	defer d.mu.Unlock()
	if channel, ok := d.views[surface]; ok && channel.generation == generation {
		delete(channel.calls, id)
	}
}

// endViewCalls removes the open call requests of the view of surface and returns them in the order of their ids. It runs when the view
// process ends, and each returned call ends with the reason process-ended (docs/spec/native-surfaces.md#view-surfaces).
func (d *Documents) endViewCalls(surface string) []openViewCall {
	d.mu.Lock()
	defer d.mu.Unlock()
	channel, ok := d.views[surface]
	if !ok {
		return nil
	}
	ids := make([]uint64, 0, len(channel.calls))
	for id := range channel.calls {
		ids = append(ids, id)
	}
	sort.Slice(ids, func(i, j int) bool { return ids[i] < ids[j] })
	ended := make([]openViewCall, 0, len(ids))
	for _, id := range ids {
		ended = append(ended, openViewCall{plugin: channel.plugin, command: channel.calls[id], id: id})
	}
	channel.calls = map[uint64]string{}
	return ended
}

// firstReady reports whether the view of surface has no ready message yet, and records that it has one now. A view without a channel
// reports false.
func (d *Documents) firstReady(surface string, generation uint64) bool {
	d.mu.Lock()
	defer d.mu.Unlock()
	channel, ok := d.views[surface]
	if !ok || channel.generation != generation || channel.processReady {
		return false
	}
	channel.processReady = true
	return true
}

// registerView records the plugin of the view of surface. It runs when the view is created.
func (d *Documents) registerView(surface, plugin string, generation uint64, handle unsafe.Pointer) {
	d.mu.Lock()
	defer d.mu.Unlock()
	d.views[surface] = &viewChannel{plugin: plugin, generation: generation, handle: handle, calls: map[uint64]string{}}
}

// bindViewProject copies the exact mount context; a nil project is explicitly
// projectless and never borrows the window's current project.
func (d *Documents) bindViewProject(surface string, generation uint64, project *SurfaceProject) bool {
	d.mu.Lock()
	defer d.mu.Unlock()
	channel, ok := d.views[surface]
	if !ok || channel.generation != generation || channel.projectBound {
		return false
	}
	if project != nil {
		channel.projectRoot = project.Root
	}
	channel.projectBound = true
	return true
}

// unregisterView removes a view channel only when generation still owns the surface.
func (d *Documents) unregisterView(surface string, generation uint64) bool {
	d.mu.Lock()
	defer d.mu.Unlock()
	if channel, ok := d.views[surface]; !ok || channel.generation != generation {
		return false
	}
	delete(d.views, surface)
	return true
}

// currentView checks both the native handle and the host-assigned generation of one view incarnation.
func (d *Documents) currentView(surface string, handle unsafe.Pointer, generation uint64) bool {
	d.mu.Lock()
	defer d.mu.Unlock()
	channel, ok := d.views[surface]
	return ok && channel.handle == handle && channel.generation == generation
}

// view returns the channel of the view of surface, and false when the surface has no view.
func (d *Documents) view(surface string) (viewChannel, bool) {
	d.mu.Lock()
	defer d.mu.Unlock()
	channel, ok := d.views[surface]
	if !ok {
		return viewChannel{}, false
	}
	return *channel, true
}

// viewSurfaces returns the surfaces that have a view, in order.
func (d *Documents) viewSurfaces() []string {
	d.mu.Lock()
	defer d.mu.Unlock()
	surfaces := make([]string, 0, len(d.views))
	for surface := range d.views {
		surfaces = append(surfaces, surface)
	}
	sort.Strings(surfaces)
	return surfaces
}

// setReadyDocument records document as the ready document of the view of surface, and clears the record when document is empty.
func (d *Documents) setReadyDocument(surface string, generation uint64, document string, timeOrigin float64) bool {
	d.mu.Lock()
	defer d.mu.Unlock()
	channel, ok := d.views[surface]
	if !ok || channel.generation != generation || document == "" || !validViewTimeOrigin(timeOrigin) {
		return false
	}
	channel.document = document
	channel.timeOrigin = timeOrigin
	return true
}

func (d *Documents) currentGeneration(surface string, plugin string, generation uint64) bool {
	d.mu.Lock()
	defer d.mu.Unlock()
	channel, ok := d.views[surface]
	return ok && channel.plugin == plugin && channel.generation == generation
}

// viewReceived handles one message of the sok-view handler of the view handle of surface and writes its failure to the application log.
// A view that lost messages is closed and created again. It runs on the UI thread.
func (s *Surfaces) viewReceived(surface string, handle unsafe.Pointer, plugin string, generation uint64, value string) {
	if s.viewReceive(surface, handle, plugin, generation, value) {
		// The view has lost messages, so it is closed and created again (docs/spec/plugin-processes.md, rule 4).
		s.viewFailed(surface, handle, generation, time.Now(), "queue-overflow")
	}
}

// viewReceive dispatches one message of the sok-view handler of the view handle of surface, writes its failure to the application log
// and reports whether the view lost messages, which ends the view.
func (s *Surfaces) viewReceive(surface string, handle unsafe.Pointer, plugin string, generation uint64, value string) (overflowed bool) {
	if !s.documents.currentView(surface, handle, generation) {
		s.recordRetiredViewMessage(surface, plugin, value)
		s.traceStaleViewCallback(surface, "message")
		return false
	}
	accepted, err := s.viewMessageFrom(surface, plugin, generation, value)
	if !accepted && err == nil {
		s.recordRetiredViewMessage(surface, plugin, value)
		s.traceStaleViewCallback(surface, "message")
		return false
	}
	if err == nil {
		return false
	}
	LogError("view channel", err)
	var overflow viewOverflow
	return errors.As(err, &overflow)
}

func (s *Surfaces) traceStaleViewCallback(surface, reason string) {
	if PerformanceEnabled() {
		EmitHost(LevelDebug, "host.trace.view.callback-cancelled", map[string]any{"surface": surface, "reason": reason})
	}
}

func (s *Surfaces) recordRetiredViewMessage(surface, plugin, value string) {
	var received struct {
		Message json.RawMessage `json:"message"`
		Error   *string         `json:"error"`
	}
	if err := json.Unmarshal([]byte(value), &received); err != nil {
		LogError("view channel", fmt.Errorf("view %s %s: message is not JSON: %w", plugin, surface, err))
		return
	}
	if received.Error != nil {
		LogError("view channel", fmt.Errorf("view %s %s: %s", plugin, surface, *received.Error))
		return
	}
	if received.Message == nil {
		LogError("view channel", fmt.Errorf("view %s %s: message has neither message nor error", plugin, surface))
		return
	}
	var event struct {
		Event  string `json:"event"`
		Reason string `json:"reason"`
	}
	if err := json.Unmarshal(received.Message, &event); err != nil {
		LogError("view channel", fmt.Errorf("view %s %s: event is not an object: %w", plugin, surface, err))
		return
	}
	if event.Event == "view.error" {
		if event.Reason == "" {
			LogError("view channel", fmt.Errorf("view %s %s: view.error has no reason", plugin, surface))
		} else {
			LogError(fmt.Sprintf("view %s %s", plugin, surface), event.Reason)
		}
	}
}

// viewProcessEnded handles the report of the platform that the WebContent process of the view handle of surface ended, at the instant
// now of the report. It runs on the UI thread.
func (s *Surfaces) viewProcessEnded(surface string, handle unsafe.Pointer, generation uint64, now time.Time) {
	LogError("view channel", surface+": the view process ended")
	s.viewFailed(surface, handle, generation, now, "process-ended")
}

// viewFailed handles the end of the WebContent process of the view handle of surface, or a queue overflow of that view, which the
// failure counts at the instant now. It closes the native objects that the end leaves and creates the view again when its record
// allows. It runs on the UI thread.
func (s *Surfaces) viewFailed(surface string, handle unsafe.Pointer, generation uint64, now time.Time, caller string) {
	restart, ok := s.endView(surface, handle, generation, now, viewClosers{document: system.CloseDocument, image: system.CloseImage}, caller)
	if !ok || restart == nil {
		return
	}
	if err := s.syncView(surface, restart.native, restart.plugin, restart.page, restart.visible, restart.start); err != nil {
		LogError("view channel", err)
	}
}

// viewClosers are the native closes that the end of a view runs, each in its place among the changes of the host state: the close of a
// document and the close of an image.
type viewClosers struct {
	document func(unsafe.Pointer)
	image    func(unsafe.Pointer)
}

// endView ends the view handle of surface, which the failure counts at the instant now: it changes the host state, closes the native
// documents and images of the view and its regions with closers, and returns the record from which the view is created again, which is
// nil when the restarts are stopped. It reports false for a handle of a view that was already closed or replaced. The process end ends the
// presentation wait of the view before its documents close, so the wait ends with the reason process-ended and not with the close of the
// documents. It runs on the UI thread.
func (s *Surfaces) endView(surface string, handle unsafe.Pointer, generation uint64, now time.Time, closers viewClosers, caller string) (*viewSpec, bool) {
	return s.endViewWith(surface, handle, generation, now, closers, caller, true)
}

// endViewWith is endView, and counted states whether the end is a failure of the view: a reload ends the view without a failure, so
// it counts none and returns the record of the view whatever the restart state is.
func (s *Surfaces) endViewWith(surface string, handle unsafe.Pointer, generation uint64, now time.Time, closers viewClosers, caller string, counted bool) (*viewSpec, bool) {
	key := DocumentKey{Surface: surface, Name: viewRegionName}
	current, err := s.documents.Get(key)
	channel, ok := s.documents.view(surface)
	if err != nil || current != handle || !ok || channel.generation != generation {
		// The handle belongs to a view that was already closed or replaced, so its failure is already counted.
		s.traceStaleViewCallback(surface, "ended")
		return nil, false
	}
	// The view ends here, whether its process ended or its queue overflowed (docs/spec/logging.md#principles).
	s.viewRecords().recordEnd(surface, caller)
	if s.sourceOriginState().retire(surface, generation) {
		s.windowEvent("view-source-ended", map[string]any{"plugin": channel.plugin, "surface": surface, "generation": generation})
	}
	// The open calls are taken before the view is removed, because the removal drops the channel of the view.
	openCalls := s.documents.endViewCalls(surface)
	// The runs of the programs of the view end with the reason process-ended (docs/spec/native-surfaces.md#program-runs).
	s.programs.end(surface, ProgramProcessEnded)
	if _, err := s.documents.Remove(key); err != nil {
		LogError("view channel", err)
		return nil, false
	}
	closers.document(handle)
	// The process end ends the presentation wait of the view before its documents close, so the wait ends with the reason
	// process-ended and not with the close of the documents.
	s.endPresentationWaitFor(surface, 0, generation, "process-ended")
	// The regions of the view belong to the composition of the ended document, so they close with it, and the view that is created
	// again attaches them again (docs/spec/native-surfaces.md#view-surfaces, regions).
	s.closeSurfaceDocumentsWith(surface, caller, closers.document)
	s.images.CloseSurface(surface, closers.image)
	s.images.BeginGeneration(surface)
	// Each call that the view had open ends with the reason process-ended, and the host writes its peer-lost event.
	for _, call := range openCalls {
		EmitHost(LevelError, "host.call.peer-lost", map[string]any{"plugin": call.plugin, "command": call.command, "reason": "process-ended"})
	}
	// The page forgets the regions that the host closed with the ended view (docs/spec/native-surfaces.md#view-surfaces).
	s.emitToSurface(surface, "view-process-ended", map[string]any{"surface": surface, "plugin": channel.plugin, "generation": generation})
	lifecycle := s.viewRecords()
	spec := lifecycle.specs[surface]
	if !counted {
		if spec == nil {
			LogError("view channel", fmt.Errorf("%s: the view record is missing, so the view is not created again", surface))
			return nil, true
		}
		return spec, true
	}
	if !lifecycle.fail(surface, now) {
		reason := viewStopReason(surface)
		LogError("view channel", fmt.Errorf("%s: %s", surface, reason))
		if spec == nil {
			LogError("view channel", fmt.Errorf("%s: the view record is missing, so the view-stopped event is not sent", surface))
			return nil, true
		}
		s.emitToSurface(surface, "view-stopped", viewStoppedEvent(surface, spec.plugin, reason))
		return nil, true
	}
	if spec == nil {
		LogError("view channel", fmt.Errorf("%s: the view record is missing, so the view is not created again", surface))
		return nil, true
	}
	return spec, true
}

// viewMessage dispatches one message of the sok-view handler of the view of surface. The message is {"message": value} for a message
// of the view and {"error": reason} for a message from another frame. It returns the reason that the host writes to the application
// log, or nil when the message needs no log line.
// ViewMessage delivers one message of the sok-view handler of the view of surface, as the native handler does, and returns its failure.
// A message that the host accepts returns nil, and a failure of the page that is written to the error display path returns nil too
// (docs/spec/native-surfaces.md#view-surfaces).
func (s *Surfaces) ViewMessage(surface, value string) error { return s.viewMessage(surface, value) }

func (s *Surfaces) viewMessage(surface, value string) error {
	channel, ok := s.documents.view(surface)
	if !ok {
		return fmt.Errorf("%s: view channel message of a surface without a view", surface)
	}
	accepted, err := s.viewMessageFrom(surface, channel.plugin, channel.generation, value)
	if !accepted && err == nil {
		return fmt.Errorf("%s: view channel message belongs to a retired source generation", surface)
	}
	return err
}

// surfaceHostCalls are the host calls that a plugin surface may send through runtime.native.call. They are the host calls that the
// runtime grants to surface webviews: the document, image and composition regions, the sidecar send, the exposure register and
// reply, and the view bridge (docs/spec/host-contract.md#contract-cases, settings.secret.host-calls). Every other name, including
// secretSet, secretGet and secretDelete, is refused on the host side before the call runs.
var surfaceHostCalls = map[string]bool{
	"documentAttach": true, "documentLoad": true, "documentZoom": true, "documentGo": true, "documentPost": true,
	"documentDetach": true, "documentSubscribe": true, "documentUnsubscribe": true, "documentQuery": true, "documentBoxes": true,
	"documentInteractionState": true, "documentCapture": true,
	"imageAttach": true, "imageFocus": true, "imageCaret": true, "imageText": true, "imageDetach": true,
	"compositionDeclare": true, "compositionPlace": true,
	"sidecarSend": true, "viewSidecarSend": true,
	"exposureRegister": true, "exposureReply": true,
	"viewRequest": true, "viewEvent": true, "viewReply": true, "viewSidecarRoute": true,
	"registered": true, "changed": true,
}

// refuseViewNativeCall refuses a runtime.native.call of a view whose name is not in surfaceHostCalls on the host side, because the
// list of the page is not a guard against a view that bypasses the page. The view receives the error reply with code -32000, and the
// refusal is returned for the error display path.
func (s *Surfaces) refuseViewNativeCall(surface string, generation uint64, payload map[string]any) error {
	// default: ViewCallEvent refuses a call without an integer id before this refusal, so every call that reaches it has an id.
	id, _ := payload["id"].(uint64)
	// default: a call without params has no runtime.native.call name, so the refusal below reports the missing name.
	raw, _ := payload["params"].(json.RawMessage)
	var params struct {
		Name string `json:"name"`
	}
	if err := json.Unmarshal(raw, &params); err != nil || params.Name == "" {
		return fmt.Errorf("%s: view call %d runtime.native.call requires a non-empty name", surface, id)
	}
	if surfaceHostCalls[params.Name] {
		return nil
	}
	message := fmt.Sprintf("host call %s is not served to plugins", params.Name)
	reply := map[string]any{"sok": 1, "reply": id, "error": map[string]any{"code": -32000, "message": message}}
	if err := s.postViewGeneration(surface, generation, reply); err != nil {
		return errors.Join(errors.New(message), fmt.Errorf("%s: reply of view call %d: %w", surface, id, err))
	}
	return errors.New(message)
}

func (s *Surfaces) viewMessageFrom(surface, plugin string, generation uint64, value string) (bool, error) {
	var received struct {
		Message json.RawMessage `json:"message"`
		Error   *string         `json:"error"`
	}
	if err := json.Unmarshal([]byte(value), &received); err != nil {
		return false, fmt.Errorf("%s: view message is not JSON: %w", surface, err)
	}
	if received.Error != nil {
		return true, errors.New(*received.Error)
	}
	if received.Message == nil {
		return false, fmt.Errorf("%s: view message has neither message nor error", surface)
	}
	if err := validateViewMessageEnvelope(surface, received.Message); err != nil {
		return true, err
	}
	if !s.documents.currentGeneration(surface, plugin, generation) {
		return false, nil
	}
	// A reply of the view answers a request of the main page, and goes to the main page as view-reply (docs/spec/native-surfaces.md#view-surfaces).
	reply, isReply, err := ViewReplyEvent(surface, plugin, received.Message)
	if err != nil {
		return true, err
	}
	if isReply {
		// The reply that goes to the view is recorded at the debug level, with its identifier and outcome (docs/spec/logging.md).
		outcome := "result"
		if _, failed := reply["error"]; failed {
			outcome = "error"
		}
		reply["generation"] = generation
		EmitHost(LevelDebug, "host.view.reply", map[string]any{"plugin": plugin, "surface": surface, "id": reply["id"], "outcome": outcome})
		s.emitToSurface(surface, "view-reply", reply)
		return true, nil
	}
	payload, isCall, err := ViewCallEvent(surface, plugin, received.Message)
	if err != nil {
		return true, err
	}
	if isCall {
		if payload["command"] == "runtime.log" {
			return true, s.viewLogRequest(surface, plugin, generation, payload)
		}
		if payload["command"] == "runtime.native.call" {
			if err := s.refuseViewNativeCall(surface, generation, payload); err != nil {
				return true, err
			}
		}
		// A call request goes to the main page of the window, which answers it (docs/spec/native-surfaces.md#view-surfaces). A
		// cancel carries no command and opens no call.
		if id, ok := payload["id"].(uint64); ok {
			if command, ok := payload["command"].(string); ok {
				if !s.documents.trackViewCall(surface, generation, id, command) {
					return false, nil
				}
				// The call that goes to the main page is recorded at the debug level, so a call without a reply shows as a record without
				// its host.view.reply (docs/spec/logging.md).
				EmitHost(LevelDebug, "host.view.call", map[string]any{"plugin": plugin, "surface": surface, "id": id, "command": command})
			}
		}
		payload["generation"] = generation
		s.emitToSurface(surface, "view-call", payload)
		return true, nil
	}
	var event struct {
		Event      string   `json:"event"`
		Plugin     string   `json:"plugin"`
		Document   string   `json:"document"`
		TimeOrigin *float64 `json:"time_origin"`
		Reason     string   `json:"reason"`
	}
	if err := json.Unmarshal(received.Message, &event); err != nil {
		return true, fmt.Errorf("%s: view event is not an object: %w", surface, err)
	}
	switch event.Event {
	case "view.ready":
		if accepted, err := s.viewReady(surface, plugin, generation, event.Plugin, event.Document, event.TimeOrigin); !accepted || err != nil {
			return accepted, err
		}
		// The current theme is the first message to a ready document (docs/spec/native-surfaces.md#view-surfaces).
		return true, s.postViewGeneration(surface, generation, map[string]any{"event": "theme", "data": s.Theme().ForSurface(surface)})
	case "view.error":
		if strings.HasPrefix(event.Reason, viewQueueFullPrefix) {
			return true, viewOverflow{reason: event.Reason}
		}
		if event.Reason == "" {
			return true, fmt.Errorf("%s: view.error has no reason", surface)
		}
		// A failure of the page is written on the error display path of the view, with its plugin and surface
		// (docs/spec/native-surfaces.md#view-surfaces). The view continues, so the message is accepted.
		LogError(fmt.Sprintf("view %s %s", plugin, surface), event.Reason)
		// A page that fails before its first call sends view-stopped, so the workbench shows the failure instead of the loading state.
		// A page that fails after a call keeps its surface (docs/spec/native-surfaces.md#view-surfaces).
		if channel, ok := s.documents.view(surface); ok && !channel.called {
			s.emitToSurface(surface, "view-stopped", viewStoppedEvent(surface, plugin, event.Reason))
		}
		return true, nil
	}
	return true, fmt.Errorf("%s: view event %q is unknown", surface, event.Event)
}

// viewReady records the ready document of the view of surface from a view.ready message of eventPlugin, and writes the trace of the
// first ready message of the view. It reports false for a view of another generation, and an error for a message that names another
// plugin, no document or no positive finite time origin.
func (s *Surfaces) viewReady(surface, plugin string, generation uint64, eventPlugin, document string, timeOrigin *float64) (bool, error) {
	if eventPlugin != plugin || document == "" || timeOrigin == nil || !validViewTimeOrigin(*timeOrigin) {
		return true, fmt.Errorf("%s: view.ready names plugin %q, document %q and time origin %s, want plugin %q, a document and a positive finite time origin", surface, eventPlugin, document, viewTimeOriginText(timeOrigin), plugin)
	}
	if !s.documents.setReadyDocument(surface, generation, document, *timeOrigin) {
		return false, nil
	}
	if s.documents.firstReady(surface, generation) {
		EmitHost(LevelDebug, "host.trace.view.process-ready", map[string]any{"plugin": eventPlugin, "surface": surface})
	}
	return true, nil
}

// validateViewMessageEnvelope rejects malformed message shapes before a retired view callback is canceled. It does not validate
// event payloads or dispatch messages; those operations remain scoped to the current generation.
func validateViewMessageEnvelope(surface string, message json.RawMessage) error {
	var fields map[string]json.RawMessage
	if err := json.Unmarshal(message, &fields); err != nil {
		return fmt.Errorf("%s: view message is not an object: %w", surface, err)
	}
	if fields == nil {
		return fmt.Errorf("%s: view message is not an object", surface)
	}
	if raw, ok := fields["event"]; ok {
		var event *string
		if err := json.Unmarshal(raw, &event); err == nil && event != nil {
			switch *event {
			case "view.ready":
				return nil
			case "view.error":
				var fields struct {
					Reason string `json:"reason"`
				}
				if err := json.Unmarshal(message, &fields); err != nil || fields.Reason == "" {
					return fmt.Errorf("%s: view.error has no reason", surface)
				}
				return nil
			default:
				return fmt.Errorf("%s: view event %q is unknown", surface, *event)
			}
		}
	}
	for _, name := range []string{"reply", "command", "cancel"} {
		if raw, ok := fields[name]; ok && strings.TrimSpace(string(raw)) != "null" {
			return nil
		}
	}
	return fmt.Errorf("%s: view message has no event, reply, command or cancel", surface)
}

// viewState records the navigation state of the view of surface. A navigation that starts after the last state clears the ready record
// of the view, so the next ready message of the new document is the first record of it. The progress of a navigation keeps the record.
func (s *Surfaces) viewState(surface, state string) error {
	var loaded struct {
		// Loading is decoded only to check that the state carries a JSON boolean.
		Loading     bool    `json:"loading"`
		Navigations *uint64 `json:"navigations"`
	}
	if err := json.Unmarshal([]byte(state), &loaded); err != nil {
		return fmt.Errorf("%s: view state is not JSON: %w", surface, err)
	}
	if loaded.Navigations == nil {
		return fmt.Errorf("%s: view state has no navigations", surface)
	}
	return s.documents.recordViewNavigations(surface, *loaded.Navigations)
}

// recordViewNavigations records the navigation count that the state of the view of surface reports. A count above the last one clears
// the ready document; a count below the last one is an error, because the native state counts navigations upward only.
func (d *Documents) recordViewNavigations(surface string, navigations uint64) error {
	d.mu.Lock()
	defer d.mu.Unlock()
	channel, ok := d.views[surface]
	if !ok {
		return nil
	}
	if navigations < channel.navigations {
		return fmt.Errorf("%s: view state counts %d navigations, below the %d counted before", surface, navigations, channel.navigations)
	}
	if navigations > channel.navigations {
		channel.navigations = navigations
		channel.document = ""
		channel.timeOrigin = 0
	}
	return nil
}

// postView posts message to the ready document of the view of surface, with the field sok 1. It returns an error when the view has no
// ready document or when the document refuses the message.
func (s *Surfaces) postView(surface string, message map[string]any) error {
	ready, err := s.sendToView(surface, message)
	if err != nil {
		return err
	}
	if !ready {
		return fmt.Errorf("%s has no ready document", surface)
	}
	return nil
}

func (s *Surfaces) postViewGeneration(surface string, generation uint64, message map[string]any) error {
	ready, stale, err := s.sendToViewGeneration(surface, &generation, message)
	if err != nil {
		return err
	}
	if stale {
		return nil
	}
	if !ready {
		return fmt.Errorf("%s has no ready document", surface)
	}
	return nil
}

// sendToView posts message to the ready document of the view of surface and reports whether the view has one. A view without a ready
// document is not an error here, so the theme of a view that is not ready is skipped.
func (s *Surfaces) sendToView(surface string, message map[string]any) (bool, error) {
	ready, _, err := s.sendToViewGeneration(surface, nil, message)
	return ready, err
}

func (s *Surfaces) sendToViewGeneration(surface string, generation *uint64, message map[string]any) (bool, bool, error) {
	// The lookup and the post run as one task of the UI thread, as withDocument does: the native post needs the main thread, and
	// the view is closed on the UI thread, so it is not closed between the generation check, lookup and post.
	var postErr error
	var ready, stale bool
	s.invoke(func() {
		var post viewPost
		post, ready, stale, postErr = s.planViewPost(surface, generation, message)
		if postErr != nil || !ready {
			return
		}
		if viewPostFault() || !system.PostDocument(post.handle, post.text) {
			ready = false
			postErr = fmt.Errorf("%s: the view document refused the message", surface)
		}
	})
	return ready, stale, postErr
}

// viewPost is one message that the host posts to the document of the view of a surface.
type viewPost struct {
	handle unsafe.Pointer
	text   string
}

// planViewPost returns the post of message to the ready document of the view of surface, with the field sok 1. ready is false for a
// view without a ready document, and stale is true when generation is given and the view of the surface is of another generation or has
// none; neither is an error, and neither has a post. It runs on the UI thread.
func (s *Surfaces) planViewPost(surface string, generation *uint64, message map[string]any) (post viewPost, ready, stale bool, err error) {
	message["sok"] = viewChannelMarker
	data, err := json.Marshal(message)
	if err != nil {
		return viewPost{}, false, false, err
	}
	channel, ok := s.documents.view(surface)
	if !ok || (generation != nil && channel.generation != *generation) {
		return viewPost{}, false, generation != nil, nil
	}
	if channel.document == "" {
		return viewPost{}, false, false, nil
	}
	handle, err := s.documents.Get(DocumentKey{Surface: surface, Name: viewRegionName})
	if err != nil {
		return viewPost{}, false, false, err
	}
	return viewPost{handle: handle, text: string(data)}, true, false, nil
}

// postThemeToViews posts the current theme to each view that has a ready document. It runs after the theme changed. A view without a
// ready document receives the current theme with its ready message, and the skip is recorded (recordThemeDeferred).
func (s *Surfaces) postThemeToViews() {
	for _, surface := range s.documents.viewSurfaces() {
		ready, err := s.sendToView(surface, map[string]any{"event": "theme", "data": s.Theme()})
		if err != nil {
			LogError("view channel", err)
		} else if !ready {
			recordThemeDeferred(surface)
		}
	}
}

// themeDeferredReason is the reason of host.view.theme.deferred.
const themeDeferredReason = "the view has no ready document; its ready message receives the current theme"

// recordThemeDeferred writes host.view.theme.deferred for a theme change that the view of surface receives with its ready message.
func recordThemeDeferred(surface string) {
	EmitHost(LevelDebug, "host.view.theme.deferred", map[string]any{"surface": surface, "reason": themeDeferredReason})
}

// viewStoppedEvent returns the payload of the view-stopped event of the view of surface, which has the plugin id and the reason. The
// main page answers it by showing the reason on the card of the surface (docs/spec/native-surfaces.md#view-surfaces).
func viewStoppedEvent(surface, plugin, reason string) map[string]any {
	return map[string]any{"surface": surface, "plugin": plugin, "reason": reason}
}

// ViewCallEvent returns the payload of the view-call event for a call request or a cancel of the view of surface, which has the plugin id.
// A call request is {"id", "command", "params"}; its id is an integer and its command is not empty. A cancel is {"id", "cancel": true}, and
// its payload is {"id", "cancel": true} with the surface and plugin. It returns false when message is neither, and an error for a call
// message whose fields are invalid, including a cancel that is not true or that names a command.
func ViewCallEvent(surface, plugin string, message json.RawMessage) (map[string]any, bool, error) {
	var call struct {
		ID      *uint64         `json:"id"`
		Command *string         `json:"command"`
		Cancel  *bool           `json:"cancel"`
		Params  json.RawMessage `json:"params"`
		Cids    json.RawMessage `json:"cids"`
	}
	if err := json.Unmarshal(message, &call); err != nil {
		return nil, false, fmt.Errorf("%s: view message is not an object: %w", surface, err)
	}
	if call.Command == nil && call.Cancel == nil {
		return nil, false, nil
	}
	if call.ID == nil {
		return nil, true, fmt.Errorf("%s: view call has no integer id", surface)
	}
	if call.Cancel != nil {
		if !*call.Cancel || call.Command != nil {
			return nil, true, fmt.Errorf("%s: view call %d cancel must be true and name no command", surface, *call.ID)
		}
		return map[string]any{"surface": surface, "plugin": plugin, "id": *call.ID, "cancel": true}, true, nil
	}
	if call.Command == nil || *call.Command == "" {
		return nil, true, fmt.Errorf("%s: view call %d has an empty command", surface, *call.ID)
	}
	params := call.Params
	if len(params) == 0 {
		params = json.RawMessage(`null`)
	}
	cids, err := causeCidsOf(call.Cids)
	if err != nil {
		return nil, true, fmt.Errorf("%s: view call %d %w", surface, *call.ID, err)
	}
	payload := map[string]any{"surface": surface, "plugin": plugin, "id": *call.ID, "command": *call.Command, "params": params}
	// The cids of the cause of the call are forwarded only when the call has some.
	if len(cids) > 0 {
		payload["cids"] = cids
	}
	return payload, true, nil
}

// ViewReplyRequest is the reply of the main page to a call request of the view of Surface. It has a result or an error, not both.
type ViewReplyRequest struct {
	Page       string          `json:"page"`
	Surface    string          `json:"surface"`
	Generation uint64          `json:"generation"`
	ID         uint64          `json:"id"`
	Result     json.RawMessage `json:"result,omitempty"`
	Error      *ViewReplyError `json:"error,omitempty"`
}

// ViewReplyError is the error of a view reply, with the code and the message of the call envelope.
type ViewReplyError struct {
	Code    int    `json:"code"`
	Message string `json:"message"`
}

// ViewReplyMessage returns the message that the host posts to the view for a reply: {"id", "result"} or {"id", "error"}.
func ViewReplyMessage(req ViewReplyRequest) (map[string]any, error) {
	if req.Page == "" {
		return nil, errors.New("view reply names no page")
	}
	if len(req.Result) == 0 && req.Error == nil {
		return nil, fmt.Errorf("view reply %d has neither a result nor an error", req.ID)
	}
	if len(req.Result) != 0 && req.Error != nil {
		return nil, fmt.Errorf("view reply %d has both a result and an error", req.ID)
	}
	if req.Error != nil {
		if req.Error.Message == "" {
			return nil, fmt.Errorf("view reply %d has an error without a message", req.ID)
		}
		return map[string]any{"id": req.ID, "error": map[string]any{"code": req.Error.Code, "message": req.Error.Message}}, nil
	}
	return map[string]any{"id": req.ID, "result": req.Result}, nil
}

// replyView posts the reply of the main page to the view of req.Surface through the ready document of the view.
func (s *Surfaces) replyView(req ViewReplyRequest) error {
	if req.Surface == "" {
		return errors.New("view reply names no surface")
	}
	if err := validateViewGeneration("view reply", req.Generation); err != nil {
		return err
	}
	message, err := ViewReplyMessage(req)
	if err != nil {
		return err
	}
	outcome := "result"
	if req.Error != nil {
		outcome = "error"
	}
	if !s.currentViewGeneration(req.Surface, req.Generation) {
		EmitHost(LevelDebug, "host.view.reply.dispatch", map[string]any{
			"window": s.name, "page": req.Page, "surface": req.Surface,
			"generation": req.Generation, "id": req.ID, "outcome": outcome,
			"disposition": "discarded", "reason": "view-generation-not-current",
		})
		return nil
	}
	ready, stale, err := s.sendToViewGeneration(req.Surface, &req.Generation, message)
	if err != nil {
		return err
	}
	disposition := "posted"
	fields := map[string]any{
		"window": s.name, "page": req.Page, "surface": req.Surface,
		"generation": req.Generation, "id": req.ID, "outcome": outcome, "disposition": disposition,
	}
	if stale {
		fields["disposition"] = "discarded"
		fields["reason"] = "view-generation-not-current"
		EmitHost(LevelDebug, "host.view.reply.dispatch", fields)
		return nil
	}
	if !ready {
		return fmt.Errorf("%s has no ready document", req.Surface)
	}
	EmitHost(LevelDebug, "host.view.reply.dispatch", fields)
	s.documents.answerViewCall(req.Surface, req.Generation, req.ID)
	return nil
}

// ViewEventRequest is the event that the main page pushes to the view of Surface. Event names the subscription and Data is its value,
// which may be any JSON value.
type ViewEventRequest struct {
	Surface    string          `json:"surface"`
	Generation uint64          `json:"generation"`
	Event      string          `json:"event"`
	Data       json.RawMessage `json:"data,nullvalue"`
}

// pushViewEvent posts the event of req to the ready document of its view as {"sok": 1, "event", "data"}. An event without a name or
// without data is refused. A view without a ready document refuses it, and the caller writes that error to the application log.
func (s *Surfaces) pushViewEvent(req ViewEventRequest) (bool, error) {
	if req.Surface == "" {
		return false, errors.New("view event names no surface")
	}
	if err := validateViewGeneration("view event", req.Generation); err != nil {
		return false, err
	}
	if req.Event == "" {
		return false, errors.New("view event has an empty event name")
	}
	if len(req.Data) == 0 {
		return false, fmt.Errorf("view event %s has no data", req.Event)
	}
	if !s.currentViewGeneration(req.Surface, req.Generation) {
		return false, nil
	}
	ready, stale, err := s.sendToViewGeneration(req.Surface, &req.Generation, map[string]any{"event": req.Event, "data": req.Data})
	if err != nil {
		return false, err
	}
	if stale {
		return false, nil
	}
	if !ready {
		return false, fmt.Errorf("%s has no ready document", req.Surface)
	}
	return true, nil
}

// ViewRequestRequest is the command request that the main page sends to the view of Surface. Params is the params of the command, and
// Cids are the correlation identifiers of the cause of the request, which the request carries only when it has some.
type ViewRequestRequest struct {
	Surface    string          `json:"surface"`
	Generation uint64          `json:"generation"`
	ID         uint64          `json:"id"`
	Command    string          `json:"command"`
	Params     json.RawMessage `json:"params,nullvalue"`
	Cids       []string        `json:"cids,omitempty"`
}

// pushViewRequest posts the command request of req to the ready document of its view as {"sok": 1, "id", "command", "params"}, with the
// member "cids" when req has cids. A request has an id and a command; a request without params carries null. A view without a ready
// document refuses it, and so does a cids list that a log line cannot hold (docs/spec/logging.md#correlation-identifier).
func (s *Surfaces) pushViewRequest(req ViewRequestRequest) (any, error) {
	if req.Surface == "" {
		return nil, errors.New("view request names no surface")
	}
	if err := validateViewGeneration("view request", req.Generation); err != nil {
		return nil, err
	}
	if req.ID == 0 {
		return nil, errors.New("view request has no id")
	}
	if req.Command == "" {
		return nil, fmt.Errorf("view request %d has an empty command", req.ID)
	}
	if !validCauseCids(req.Cids) {
		return nil, fmt.Errorf("view request %d cids must be non-empty strings without a quote, a backslash or a control character", req.ID)
	}
	if !s.currentViewGeneration(req.Surface, req.Generation) {
		return map[string]any{"cancelled": true, "sourceGeneration": req.Generation}, nil
	}
	params := req.Params
	if len(params) == 0 {
		params = json.RawMessage(`null`)
	}
	message := map[string]any{"id": req.ID, "command": req.Command, "params": params}
	if len(req.Cids) > 0 {
		message["cids"] = req.Cids
	}
	ready, stale, err := s.sendToViewGeneration(req.Surface, &req.Generation, message)
	if err != nil {
		return nil, err
	}
	if stale {
		return map[string]any{"cancelled": true, "sourceGeneration": req.Generation}, nil
	}
	if !ready {
		return nil, fmt.Errorf("%s has no ready document", req.Surface)
	}
	return nil, nil
}

func validateViewGeneration(where string, generation uint64) error {
	if generation == 0 {
		return fmt.Errorf("%s source generation must be positive", where)
	}
	if generation > maxSourceGeneration {
		return fmt.Errorf("%s source generation exceeds the JavaScript safe integer limit", where)
	}
	return nil
}

func (s *Surfaces) currentViewGeneration(surface string, generation uint64) bool {
	current, active := s.sourceOriginState().current(surface)
	channel, exists := s.documents.view(surface)
	return active && exists && current == generation && channel.generation == generation
}

// causeCidsOf returns the list of the cids member of a view message: none for an absent member, otherwise the list, which every
// identifier of must be a non-empty string without a quote, a backslash or a control character (docs/spec/logging.md#correlation-identifier).
// A null member is refused like any other non-list, because the spec defines only an omitted list.
func causeCidsOf(raw json.RawMessage) ([]string, error) {
	const refusal = "cids must be non-empty strings without a quote, a backslash or a control character"
	if len(raw) == 0 {
		return nil, nil
	}
	// json.Unmarshal stores null into a slice as nil without an error, so null is refused before the decode.
	if string(raw) == "null" {
		return nil, errors.New(refusal)
	}
	var cids []string
	if err := json.Unmarshal(raw, &cids); err != nil {
		return nil, errors.New(refusal)
	}
	if !validCauseCids(cids) {
		return nil, errors.New(refusal)
	}
	return cids, nil
}

// validCauseCids reports whether every identifier is a non-empty string without a quote, a backslash or a control character, which a
// log line holds (docs/spec/logging.md#correlation-identifier).
func validCauseCids(cids []string) bool {
	for _, cid := range cids {
		if cid == "" {
			return false
		}
		for _, r := range cid {
			if r == '"' || r == '\\' || r < 0x20 || r == 0x7f {
				return false
			}
		}
	}
	return true
}

// ViewReplyEvent returns the payload of the view-reply event for a reply of the view of surface, which has the plugin id. A reply is
// {"reply": id, "result"} or {"reply": id, "error": {"code", "message"}}, and it has exactly one of result and error. It returns false when
// message has no reply field, and an error for a reply whose fields are invalid.
func ViewReplyEvent(surface, plugin string, message json.RawMessage) (map[string]any, bool, error) {
	var reply struct {
		Reply  json.RawMessage `json:"reply"`
		Result json.RawMessage `json:"result"`
		Error  json.RawMessage `json:"error"`
	}
	if err := json.Unmarshal(message, &reply); err != nil {
		return nil, false, fmt.Errorf("%s: view message is not an object: %w", surface, err)
	}
	if len(reply.Reply) == 0 {
		return nil, false, nil
	}
	var id uint64
	if err := json.Unmarshal(reply.Reply, &id); err != nil {
		return nil, true, fmt.Errorf("%s: view reply has no integer id", surface)
	}
	hasResult, hasError := len(reply.Result) > 0, len(reply.Error) > 0
	if hasResult && hasError {
		return nil, true, fmt.Errorf("%s: view reply %d has both a result and an error", surface, id)
	}
	if !hasResult && !hasError {
		return nil, true, fmt.Errorf("%s: view reply %d has neither a result nor an error", surface, id)
	}
	if hasError {
		var failure ViewReplyError
		if err := json.Unmarshal(reply.Error, &failure); err != nil || failure.Message == "" {
			return nil, true, fmt.Errorf("%s: view reply %d has an error without a message", surface, id)
		}
		return map[string]any{"surface": surface, "plugin": plugin, "id": id, "error": failure}, true, nil
	}
	return map[string]any{"surface": surface, "plugin": plugin, "id": id, "result": reply.Result}, true, nil
}

// viewHandle returns the native handle of the view of surface, or the error `surface "<surface>" has no view`.
func (s *Surfaces) viewHandle(surface string) (unsafe.Pointer, error) {
	view, ok := s.documents.view(surface)
	if !ok {
		return nil, fmt.Errorf("surface %q has no view", surface)
	}
	return view.handle, nil
}

// takeViewBinary takes the bytes that the binary store of the view of surface keeps under id, and releases the id. A surface without a
// view gives the error `surface "<surface>" has no view`, and a closed view or an unstored id gives the native error text
// (docs/spec/native-surfaces.md#document-regions). The caller must run this operation on the main thread.
func (s *Surfaces) takeViewBinary(surface, id string) ([]byte, error) {
	handle, err := s.viewHandle(surface)
	if err != nil {
		return nil, err
	}
	return system.TakeDocumentBinary(handle, id)
}

// putViewBinary stores bytes with their content type in the binary store of the view of surface under the id that the native put mints,
// and returns the id, which the view downloads from its binary path. A surface without a view gives the error
// `surface "<surface>" has no view`, and a refusal of the native put gives its error text (docs/spec/native-surfaces.md#document-regions).
// The caller must run this operation on the main thread.
func (s *Surfaces) putViewBinary(surface string, bytes []byte, contentType string) (string, error) {
	handle, err := s.viewHandle(surface)
	if err != nil {
		return "", err
	}
	return system.PutDocumentBinary(handle, bytes, contentType)
}

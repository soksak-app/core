package workbench_test

import (
	"context"
	"encoding/json"
	"fmt"
	"image"
	"maps"
	"math"
	"os"
	"path/filepath"
	"reflect"
	"slices"
	"strings"
	"sync"
	"testing"
	"time"

	"github.com/egoist/mygo/ui"

	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
	host "github.com/soksak-app/core/packages/host/go/src"
	sok "github.com/soksak-app/core/packages/sok/go/src"
	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// storedSettings is the stored settings values after a write that patches patch and removes remove.
func storedSettings(values, patch map[string]any, remove []string) map[string]any {
	stored := maps.Clone(values)
	if stored == nil {
		stored = map[string]any{}
	}
	maps.Copy(stored, patch)
	for _, key := range remove {
		delete(stored, key)
	}
	return stored
}

// storedHost answers the host calls of the shell from memory, as the workspace store of the language host library does.
// windowWidth is the width of the window of the fixture: width when a test sets it, else the shared window of 1200 points.
func (s *storedHost) windowWidth() float64 {
	if s.width == 0 {
		return 1200
	}
	return s.width
}

// hostRoleAnswer is the answer of the role kinds of the workspace call, the typed Go value that the Go host answers with the members of
// the status core.tab.role (docs/spec/agent-roles.md#tab-role-state); a tab without a role holds the null members.
type hostRoleAnswer struct {
	Role        any `json:"role"`
	Generation  any `json:"generation"`
	State       any `json:"state"`
	Seq         int `json:"seq"`
	Fingerprint any `json:"fingerprint"`
	Path        any `json:"path"`
}

type storedHost struct {
	// barHeight is the height of the window's first row as the shell reports it, read when a preparation is answered; madeShell sets it.
	barHeight      func() float32
	width          float64                   // The window width in points of a test that needs a wider plane; 0 is the shared window of 1200 points.
	folderSettings map[string]map[string]any // The settings files of the folders, by root.
	keepsProjects  bool                      // The answer of projectRemoveAsk is that the project stays.
	// removalAnswers holds the argument of each projectRemoveAnswer call.
	removalAnswers []string
	// activities is the record of the project activities of the Go host library, which projectActivity publishes to as the one window
	// of the shell that holds each of its projects.
	activities host.ProjectActivities
	plugins    *pluginsHost
	// reloads counts the starts of the workbench that the shell asked for.
	reloads int
	// located is the project that the shell last named as the one that its window shows, and held the project that the project home
	// named as the one to return to (F1149-1).
	located, held string
	// environment is the environment.json of the shell, and the test environment when it is nil.
	environment []byte
	// address is the project and library is the held project that the address of the window names at the start of a shell.
	address, library string
	// backdrops are the colors that the shell gave the window behind its surfaces.
	backdrops []string
	// detaching are the surfaces whose image detach is pending when a window starts.
	detaching []string
	projects  []map[string]any
	// roles are the role definitions of roles.json by identifier, and rolesSeq counts their changes as the host status core.roles does.
	roles    map[string]map[string]any
	rolesSeq int
	// tabRoles are the role states of the tabs by identifier, which the role kinds answer as the Go host does: a typed Go value, not a
	// decoded JSON object.
	tabRoles map[string]*hostRoleAnswer
	// rolePutRefused, when set, is the refusal of each role assignment, as the host answers a failed write of a role file.
	rolePutRefused error
	// opens holds the requests of projectOpen, owners the window of each project with 0 as the window of the shell, and windows the
	// number of further windows that the requests made.
	opens   []projectOpenRequest
	owners  map[string]int
	windows int
	// geometry is the answer of windowState.
	geometry any
	// createRefused is the refusal of projectCreate.
	createRefused error
	// cloneRefused is the refusal of projectClone, and clones holds the argument of each projectClone call.
	cloneRefused error
	// savePath is the path that the save panel of folderSave answers, or nil for a cancel; saves holds the suggested names.
	savePath any
	saves    []string
	clones   []map[string]string
	// chosenFolder is the folder that the folder dialog of folderChoose answers, /chosen when it is empty, and creates holds the
	// argument of each projectCreate call.
	chosenFolder string
	creates      []map[string]string
	// open are the projects that the host names as owned by a window.
	open []string
	// appUpdate is the answer of appUpdateState, and opened holds the arguments of linkOpen.
	appUpdate any
	// holdAppUpdate, when set, keeps the answer of appUpdateState until it opens.
	holdAppUpdate *gate
	opened        []json.RawMessage
	// backgrounds are the values of setDialogBackground in their order.
	backgrounds []bool
	// radii are the radii of setDialogBackground in their order.
	radii []float64
	// forwards are the requests that the shell forwarded to surfaces, and each gets an empty result.
	forwards []map[string]any
	// holdForwards, when set, keeps the answer of a forwarded request until it opens.
	holdForwards *gate
	// failForwards, when set, is the answer of a forwarded request.
	failForwards error
	// extra holds the host calls that the base table has not.
	extra map[string]workbench.HostCall
	calls []string
	shown []any
	// tabState is the document of the tab state store, sessionTabs the tabs with a stored session, and tabFileSurfaces the surfaces with
	// a folder of tab files (docs/spec/projects.md#persistence).
	tabState        any
	notices         any
	sessionTabs     []string
	tabFileSurfaces []string
	// startFails tells that the start of the shell shows an error, so the fixture does not audit it.
	startFails bool
	// refusedFiles are the errors of refused stored files that the snapshot carries, projectsError and settingsError.
	refusedFiles map[string]string
	// pluginData holds the entries of the plugin keys by plugin and key, as plugin-data.json of the host
	// (docs/spec/plugins.md#plugin-data).
	pluginData map[string]map[string]any
	// retains holds the argument of each sidecarsRetain call, and holdRetains, when set, keeps the answer of each retain until it
	// opens.
	retains     []json.RawMessage
	holdRetains *gate
	failing     map[string]error
	// policies holds the policy of each log call that stores one, and traces the action of each performance call.
	policies []map[string]string
	// policyBatches captures what actually reached the host before each policy transition.
	policyBatches [][]map[string]any
	// workspaces holds each workspace call that the host took: its kind, and for a patch the patched members in their order.
	workspaces []string
	// added holds the text of the project of each workspace add, as the shell sent it.
	added []json.RawMessage
	// holdWorkspace keeps an actual settings handler pending for retirement owners.
	holdWorkspace *gate
	traces        []string
	// installed is the document of the installed plugins, and it is empty without plugins.
	installed string
	// transcribed holds the lines of the diagnostic transcript that the host call log received.
	transcribed []transcriptLine
	// classes is the policy in force that the host call log answers; none stores the errors.
	classes map[string]any
	// batchCalls makes each batch of events a call of calls.
	batchCalls bool
	mu         sync.Mutex
	batches    []map[string]any
	// common holds the common settings, and settings each write of the settings.
	common   map[string]any
	settings []map[string]any
	// theme and language hold the last theme and menu language that the shell sent.
	theme, language json.RawMessage
	// controls is the area of the window buttons that windowControls answers; set it on cases of core.chrome.
	controls layout.Rect
	// titlebar is the title bar height of the window when the workbench starts, which windowControls answers. A test that does not
	// set it has the title bar of a new window, 40.
	titlebar float64
}

// log answers the host call log and keeps the events of its batches.
func (h *storedHost) log(_ context.Context, argument json.RawMessage) (any, error) {
	if err := h.failing["log"]; err != nil {
		return nil, err
	}
	var request struct {
		Action  string            `json:"action"`
		Events  []map[string]any  `json:"events"`
		Classes map[string]string `json:"classes"`
		Start   string            `json:"start"`
		Line    string            `json:"line"`
	}
	if err := json.Unmarshal(argument, &request); err != nil {
		return nil, err
	}
	switch request.Action {
	case "transcript":
		h.mu.Lock()
		defer h.mu.Unlock()
		h.transcribed = append(h.transcribed, transcriptLine{Start: request.Start, Line: request.Line})
		return nil, nil
	case "clock":
		return &host.ClockReading{TsMicros: time.Now().UnixMicro(), MonoNs: 1 << 40}, nil
	case "policy":
		h.mu.Lock()
		defer h.mu.Unlock()
		h.policies = append(h.policies, request.Classes)
		h.policyBatches = append(h.policyBatches, slices.Clone(h.batches))
		return nil, nil
	case "policy-read":
		if h.classes != nil {
			return map[string]any{"classes": h.classes}, nil
		}
		return map[string]any{"classes": sok.DefaultLogPolicy().Classes()}, nil
	}
	h.mu.Lock()
	defer h.mu.Unlock()
	h.batches = append(h.batches, request.Events...)
	if h.batchCalls {
		h.calls = append(h.calls, "log")
	}
	return nil, nil
}

// transcriptLine is a line of the diagnostic transcript that the host call log received.
type transcriptLine struct{ Start, Line string }

// transcripts returns the lines of the diagnostic transcript that the host received, in their order.
func (h *storedHost) transcripts() []transcriptLine {
	h.mu.Lock()
	defer h.mu.Unlock()
	return slices.Clone(h.transcribed)
}

// transcriptLines returns the texts of the lines of the diagnostic transcript that the host received.
func (h *storedHost) transcriptLines() []string {
	var lines []string
	for _, line := range h.transcripts() {
		lines = append(lines, line.Line)
	}
	return lines
}

// called reports whether the host received the call name.
func (h *storedHost) called(name string) bool {
	h.mu.Lock()
	defer h.mu.Unlock()
	return slices.Contains(h.calls, name)
}

// written returns the events named name that reached the host.
func (h *storedHost) written(name string) []map[string]any {
	h.mu.Lock()
	defer h.mu.Unlock()
	var events []map[string]any
	for _, event := range h.batches {
		if event["event"] == name {
			events = append(events, event)
		}
	}
	return events
}

// shownErrors takes the errors that the shell recorded and returns their texts.
func (f *shellFixture) shownErrors() []string {
	f.t.Helper()
	var texts []string
	for _, record := range f.shownRecords() {
		texts = append(texts, record.text)
	}
	return texts
}

// shownRecord is a record workbench.record.error: its place and its text.
type shownRecord struct{ where, text string }

// shownRecords takes the errors that the shell recorded and returns their places and texts.
func (f *shellFixture) shownRecords() []shownRecord {
	f.t.Helper()
	f.pending.drain(f.t)
	f.tester.Frame()
	f.pending.drain(f.t)
	f.host.mu.Lock()
	defer f.host.mu.Unlock()
	var records []shownRecord
	kept := f.host.batches[:0]
	for _, event := range f.host.batches {
		if event["event"] != "workbench.record.error" {
			kept = append(kept, event)
			continue
		}
		fields, _ := event["fields"].(map[string]any)
		where, _ := fields["where"].(string)
		text, _ := fields["text"].(string)
		records = append(records, shownRecord{where, text})
	}
	f.host.batches = kept
	return records
}

func (h *storedHost) table() map[string]workbench.HostCall {
	answer := func(name string, read func(argument json.RawMessage) (any, error)) workbench.HostCall {
		return func(_ context.Context, argument json.RawMessage) (any, error) {
			h.mu.Lock()
			h.calls = append(h.calls, name)
			h.mu.Unlock()
			if err := h.failing[name]; err != nil {
				return nil, err
			}
			return read(argument)
		}
	}
	none := func(json.RawMessage) (any, error) { return nil, nil }
	return map[string]workbench.HostCall{
		"log": h.log,
		"notificationState": answer("notificationState", func(json.RawMessage) (any, error) {
			return map[string]string{"authorization": "notDetermined"}, nil
		}),
		"workspace": answer("workspace", h.workspace),
		"performance": answer("performance", func(argument json.RawMessage) (any, error) {
			var request struct {
				Action string `json:"action"`
			}
			if err := json.Unmarshal(argument, &request); err != nil {
				return nil, err
			}
			h.traces = append(h.traces, request.Action)
			return nil, nil
		}),
		"projectFolder": answer("projectFolder", func(argument json.RawMessage) (any, error) {
			var root string
			if err := json.Unmarshal(argument, &root); err != nil {
				return nil, err
			}
			return map[string]string{"root": root, "identity": "identity of " + root}, nil
		}),
		"projectClone": answer("projectClone", func(argument json.RawMessage) (any, error) {
			var request map[string]string
			if err := json.Unmarshal(argument, &request); err != nil {
				return nil, err
			}
			h.mu.Lock()
			h.clones = append(h.clones, request)
			h.mu.Unlock()
			if h.cloneRefused != nil {
				return nil, h.cloneRefused
			}
			return map[string]string{"root": request["target"], "identity": "identity of " + request["target"]}, nil
		}),
		"projectCreate": answer("projectCreate", func(argument json.RawMessage) (any, error) {
			if h.createRefused != nil {
				return nil, h.createRefused
			}
			var request struct{ Parent, Name string }
			if err := json.Unmarshal(argument, &request); err != nil {
				return nil, err
			}
			h.mu.Lock()
			h.creates = append(h.creates, map[string]string{"parent": request.Parent, "name": request.Name})
			h.mu.Unlock()
			// The host writes the root with the separator of its system, which the form of the parent shows.
			separator := "/"
			if strings.Contains(request.Parent, "\\") {
				separator = "\\"
			}
			root := strings.TrimRight(request.Parent, "/\\") + separator + request.Name
			return map[string]string{"root": root, "identity": "identity of " + root}, nil
		}),
		"projectOpen": answer("projectOpen", h.projectOpen),
		"windowState": answer("windowState", func(json.RawMessage) (any, error) { return h.geometry, nil }),
		"windowControls": answer("windowControls", func(json.RawMessage) (any, error) {
			row := h.titlebar
			if row == 0 {
				row = declaredStartRow()
			}
			// AppKit centers the window buttons in the title bar height (packages/native/src/platform/darwin/window_controls.m).
			const buttonsHeight = 14
			return map[string]any{"controls": map[string]any{"x": 7, "y": (row - buttonsHeight) / 2, "w": 52, "h": buttonsHeight}, "row": row}, nil
		}),
		"projectShown": answer("projectShown", func(argument json.RawMessage) (any, error) {
			var shown any
			if err := json.Unmarshal(argument, &shown); err != nil {
				return nil, err
			}
			h.shown = append(h.shown, shown)
			return nil, nil
		}),
		"projectRelease": answer("projectRelease", func(argument json.RawMessage) (any, error) {
			var id string
			if err := json.Unmarshal(argument, &id); err != nil {
				return nil, err
			}
			delete(h.owners, id)
			return nil, nil
		}),
		"projectRemoveAsk": answer("projectRemoveAsk", func(json.RawMessage) (any, error) { return !h.keepsProjects, nil }),
		"projectRemoveAnswer": answer("projectRemoveAnswer", func(argument json.RawMessage) (any, error) {
			h.removalAnswers = append(h.removalAnswers, string(argument))
			return nil, nil
		}),
		"projectActivity": answer("projectActivity", func(argument json.RawMessage) (any, error) {
			var request host.ProjectActivityRequest
			if err := json.Unmarshal(argument, &request); err != nil {
				return nil, err
			}
			_, err := h.activities.Publish("main", "main", request.ID, request.Spaces)
			return nil, err
		}),
		"folderChoose": answer("folderChoose", func(json.RawMessage) (any, error) {
			if h.chosenFolder != "" {
				return h.chosenFolder, nil
			}
			return "/chosen", nil
		}),
		"folderSave": answer("folderSave", func(argument json.RawMessage) (any, error) {
			var request struct {
				SuggestedName string `json:"suggestedName"`
			}
			if err := json.Unmarshal(argument, &request); err != nil {
				return nil, err
			}
			h.mu.Lock()
			h.saves = append(h.saves, request.SuggestedName)
			h.mu.Unlock()
			return h.savePath, nil
		}),
		"windowReady": answer("windowReady", none),
		"sidecarsRetain": answer("sidecarsRetain", func(argument json.RawMessage) (any, error) {
			h.mu.Lock()
			h.retains = append(h.retains, argument)
			hold := h.holdRetains
			h.mu.Unlock()
			if hold != nil {
				hold.wait()
			}
			return nil, nil
		}),
		"setTheme":           answer("setTheme", func(argument json.RawMessage) (any, error) { h.theme = argument; return nil, nil }),
		"compositionDeclare": answer("compositionDeclare", none),
		"syncSurfaces":       answer("syncSurfaces", h.syncAnswer),
		"presentSurfaces":    answer("presentSurfaces", presentedPlacements),
		"surfaceFocus":       answer("surfaceFocus", none),
		"exposureForward": answer("exposureForward", func(argument json.RawMessage) (any, error) {
			var request map[string]any
			if err := json.Unmarshal(argument, &request); err != nil {
				return nil, err
			}
			h.forwards = append(h.forwards, request)
			if h.holdForwards != nil {
				h.holdForwards.wait()
			}
			if h.failForwards != nil {
				return nil, h.failForwards
			}
			return map[string]any{"result": nil}, nil
		}),
		"viewReply": answer("viewReply", none),
		"setDialogBackground": answer("setDialogBackground", func(argument json.RawMessage) (any, error) {
			var request host.DialogBackground
			if err := json.Unmarshal(argument, &request); err != nil {
				return nil, err
			}
			h.backgrounds = append(h.backgrounds, request.Enabled)
			h.radii = append(h.radii, request.Radius)
			return nil, nil
		}),
		"setMenuLanguage": answer("setMenuLanguage", func(argument json.RawMessage) (any, error) { h.language = argument; return nil, nil }),
		"windowNew":       answer("windowNew", none),
		"windowClose":     answer("windowClose", none),
		"windowCloseKept": answer("windowCloseKept", none),
		"pluginsState":    answer("pluginsState", h.pluginHost().state),
		"pluginsRun":      answer("pluginsRun", h.pluginHost().run),
		"pluginsUseRegistry": answer("pluginsUseRegistry", func(argument json.RawMessage) (any, error) {
			var request struct{ Index string }
			if err := json.Unmarshal(argument, &request); err != nil {
				return nil, err
			}
			plugins := h.pluginHost()
			plugins.used = append(plugins.used, request.Index)
			plugins.registry = request.Index
			return nil, nil
		}),
		"pluginsStarter": answer("pluginsStarter", func(argument json.RawMessage) (any, error) {
			var request struct {
				State, Pack, Registry string
				Plugins               []string
			}
			if err := json.Unmarshal(argument, &request); err != nil {
				return nil, err
			}
			plugins := h.pluginHost()
			plugins.jobs = append(plugins.jobs, request.State+" "+request.Pack)
			plugins.starter = map[string]any{"format": 1, "state": request.State, "pack": request.Pack, "registry": request.Registry, "plugins": request.Plugins}
			return nil, nil
		}),
		// The settings tab reads the setup parts when it opens (docs/spec/cli.md#agents-in-the-application); this host has none.
		"setupState":   answer("setupState", func(json.RawMessage) (any, error) { return map[string]any{"parts": []any{}}, nil }),
		"setupInstall": answer("setupInstall", func(json.RawMessage) (any, error) { return map[string]any{"parts": []any{}}, nil }),
		"linkOpen":     answer("linkOpen", func(argument json.RawMessage) (any, error) { h.opened = append(h.opened, argument); return nil, nil }),
		"appUpdateState": answer("appUpdateState", func(json.RawMessage) (any, error) {
			if h.holdAppUpdate != nil {
				h.holdAppUpdate.wait()
			}
			return h.appUpdate, nil
		}),
		"appUpdateStage":   answer("appUpdateStage", func(json.RawMessage) (any, error) { return map[string]string{"bundle": "/staged/soksak.app"}, nil }),
		"appUpdateApply":   answer("appUpdateApply", none),
		"sidecarsOutdated": answer("sidecarsOutdated", func(json.RawMessage) (any, error) { return h.pluginHost().outdated, nil }),
		"debugFiles": answer("debugFiles", func(json.RawMessage) (any, error) {
			return []map[string]any{{"path": "older.log", "size": 1, "modified": 1}, {"path": "newer.log", "size": 2, "modified": 2}}, nil
		}),
		"debugRecord": answer("debugRecord", func(json.RawMessage) (any, error) {
			return map[string]string{"path": "logs/state-20261104T000000Z.json"}, nil
		}),
		"debugSave": answer("debugSave", func(argument json.RawMessage) (any, error) {
			var request struct{ Path string }
			if err := json.Unmarshal(argument, &request); err != nil {
				return nil, err
			}
			return map[string]string{"saved": "/saved/" + request.Path}, nil
		}),
		"debugRead": answer("debugRead", func(argument json.RawMessage) (any, error) {
			var request struct{ Path string }
			if err := json.Unmarshal(argument, &request); err != nil {
				return nil, err
			}
			return map[string]any{"path": request.Path, "size": 4, "kind": "text", "text": "text of " + request.Path}, nil
		}),
	}
}

// pluginHost returns the plugin state of the host, which has no plugin and a registry that the test did not set by default.
func (h *storedHost) pluginHost() *pluginsHost {
	if h.plugins == nil {
		h.plugins = &pluginsHost{core: "1.0.0", plugins: map[string]map[string]any{}}
	}
	return h.plugins
}

func (h *storedHost) project(id string) map[string]any {
	for _, project := range h.projects {
		if project["id"] == id {
			return project
		}
	}
	return nil
}

// projectOpenRequest is the argument of projectOpen.
type projectOpenRequest struct {
	ID       string          `json:"id"`
	Separate bool            `json:"separate"`
	Geometry json.RawMessage `json:"geometry"`
}

// projectOpen answers as the host does: the window of a project stays its owner, and a separate request from a window that owns a
// project makes a window (docs/spec/projects.md).
func (h *storedHost) projectOpen(argument json.RawMessage) (any, error) {
	var request projectOpenRequest
	if err := json.Unmarshal(argument, &request); err != nil {
		return nil, err
	}
	h.opens = append(h.opens, request)
	if h.owners == nil {
		h.owners = map[string]int{}
	}
	owner, known := h.owners[request.ID]
	if !known {
		occupied := slices.Contains(slices.Collect(maps.Values(h.owners)), 0)
		if request.Separate && occupied {
			h.windows++
			owner = h.windows
		}
		h.owners[request.ID] = owner
	}
	return map[string]bool{"local": owner == 0, "staged": !known}, nil
}

func (h *storedHost) workspace(argument json.RawMessage) (any, error) {
	if h.holdWorkspace != nil {
		h.holdWorkspace.wait()
	}
	var request struct {
		Kind        string
		ID          string
		Project     map[string]any
		Patch       map[string]any
		Remove      []string
		Delta       int
		Tab         string
		Role        any
		Fingerprint string
		Entry       map[string]any
		Plugin      string
		Key         string
		Base        json.RawMessage
		Default     json.RawMessage
		Notices     []any
	}
	if err := json.Unmarshal(argument, &request); err != nil {
		return nil, err
	}
	taken := request.Kind
	for _, member := range slices.Sorted(maps.Keys(request.Patch)) {
		taken += " " + member
	}
	h.mu.Lock()
	h.workspaces = append(h.workspaces, taken)
	h.mu.Unlock()
	switch request.Kind {
	case "snapshot":
		for _, project := range h.projects {
			if settings, ok := h.folderSettings[project["root"].(string)]; ok {
				project["settings"] = settings
			}
		}
		// The host answers with the store of this moment, which a later write does not change.
		projects, err := json.Marshal(h.projects)
		if err != nil {
			return nil, err
		}
		pluginData, err := json.Marshal(h.pluginData)
		if err != nil {
			return nil, err
		}
		snapshot := map[string]any{"projects": json.RawMessage(projects), "open": h.open, "common": h.common, "pluginData": json.RawMessage(pluginData)}
		if h.pluginData == nil {
			snapshot["pluginData"] = map[string]any{}
		}
		for member, text := range h.refusedFiles {
			snapshot[member] = text
		}
		return snapshot, nil
	case "settings":
		h.settings = append(h.settings, map[string]any{"project": request.ID, "patch": request.Patch, "remove": request.Remove})
		// The host stores the write, so the next snapshot holds it: the common settings, or the settings file of the folder of the
		// project.
		if request.ID == "" {
			h.common = storedSettings(h.common, request.Patch, request.Remove)
		} else if project := h.project(request.ID); project != nil {
			root := project["root"].(string)
			if h.folderSettings == nil {
				h.folderSettings = map[string]map[string]any{}
			}
			h.folderSettings[root] = storedSettings(h.folderSettings[root], request.Patch, request.Remove)
		}
		return nil, nil
	case "tabState", "tabSession":
		return nil, nil
	case "role":
		if held, ok := h.tabRoles[request.Tab]; ok {
			return held, nil
		}
		return &hostRoleAnswer{}, nil
	case "roles":
		definitions := map[string]any{}
		for id, definition := range h.roles {
			definitions[id] = definition
		}
		return definitions, nil
	case "rolePut":
		if h.rolePutRefused != nil {
			return nil, h.rolePutRefused
		}
		// The host finds the tab in the stored layout, as the Go host does, so a role of a tab that no stored layout holds is refused.
		stored, err := json.Marshal(h.projects)
		if err != nil {
			return nil, err
		}
		if !strings.Contains(string(stored), fmt.Sprintf(`"id":%q`, request.Tab)) {
			return nil, fmt.Errorf("surface %q has no tab", request.Tab)
		}
		if h.tabRoles == nil {
			h.tabRoles = map[string]*hostRoleAnswer{}
		}
		answer := &hostRoleAnswer{Role: request.Role, Generation: 1, State: "pending", Seq: 1, Fingerprint: "0123456789abcdef", Path: ""}
		h.tabRoles[request.Tab] = answer
		return answer, nil
	case "roleConfirm":
		return &hostRoleAnswer{}, nil
	case "tabSessions":
		return []string{}, nil
	// The folders of tab files: the listing gives the surfaces that have one, and a removal and a move answer null, as the host does.
	case "tabFiles":
		return append([]string{}, h.tabFileSurfaces...), nil
	case "tabFilesRemove", "tabFilesMove":
		return nil, nil
	case "roleDefine":
		if h.roles == nil {
			h.roles = map[string]map[string]any{}
		}
		definition := map[string]any{"text": request.Entry["text"], "ko": request.Entry["ko"], "files": request.Entry["files"]}
		h.roles[request.ID] = definition
		h.rolesSeq++
		return map[string]any{"id": request.ID, "text": definition["text"], "ko": definition["ko"], "files": definition["files"]}, nil
	case "roleDefinitionRemove":
		if _, held := h.roles[request.ID]; !held {
			return nil, fmt.Errorf("role %s is not defined", request.ID)
		}
		delete(h.roles, request.ID)
		h.rolesSeq++
		return true, nil
	case "rolesStatus":
		list := []any{}
		for _, id := range slices.Sorted(maps.Keys(h.roles)) {
			list = append(list, map[string]any{"id": id, "text": h.roles[id]["text"], "ko": h.roles[id]["ko"], "files": h.roles[id]["files"]})
		}
		return map[string]any{"seq": h.rolesSeq, "roles": list}, nil
	case "notices":
		return h.notices, nil
	case "noticesPut":
		h.notices = map[string]any{"format": 1, "notices": request.Notices}
		return 1, nil
	case "tabStatePut", "tabSessionPut":
		return 1, nil
	case "add":
		sent, err := json.Marshal(request.Project)
		if err != nil {
			return nil, err
		}
		h.added = append(h.added, sent)
		for _, project := range h.projects {
			if project["root"] == request.Project["root"] {
				return project, nil
			}
		}
		delete(request.Project, "settings") // The settings of a project are the file of its folder.
		h.projects = append(h.projects, request.Project)
		return request.Project, nil
	case "pluginData":
		// The store compares base with the stored value of the key, or its default, as JSON values (docs/spec/plugins.md#plugin-data).
		if request.Base != nil {
			standing := request.Default
			if entry, ok := h.pluginData[request.Plugin][request.Key]; ok {
				text, err := json.Marshal(entry.(map[string]any)["value"])
				if err != nil {
					return nil, err
				}
				standing = text
			}
			var stored, base any
			if json.Unmarshal(standing, &stored) != nil || json.Unmarshal(request.Base, &base) != nil {
				return nil, fmt.Errorf("pluginData base or default is not JSON")
			}
			if !reflect.DeepEqual(stored, base) {
				return false, nil
			}
		}
		if h.pluginData == nil {
			h.pluginData = map[string]map[string]any{}
		}
		if h.pluginData[request.Plugin] == nil {
			h.pluginData[request.Plugin] = map[string]any{}
		}
		h.pluginData[request.Plugin][request.Key] = request.Entry
		return true, nil
	case "patch":
		project := h.project(request.ID)
		if project == nil {
			return nil, fmt.Errorf("unknown project %s", request.ID)
		}
		for key, value := range request.Patch {
			project[key] = value
		}
		return project, nil
	case "move":
		at := slices.IndexFunc(h.projects, func(project map[string]any) bool { return project["id"] == request.ID })
		to := at + request.Delta
		if at >= 0 && to >= 0 && to < len(h.projects) {
			project := h.projects[at]
			h.projects = slices.Insert(slices.Delete(h.projects, at, at+1), to, project)
		}
		return nil, nil
	case "remove":
		for i, project := range h.projects {
			if project["id"] == request.ID {
				h.projects = append(h.projects[:i], h.projects[i+1:]...)
				break
			}
		}
		return nil, nil
	}
	return nil, fmt.Errorf("unknown workspace call %s", request.Kind)
}

// shellFixture is a shell over storedHost, whose later steps run when the test asks.
type shellFixture struct {
	t       testing.TB
	host    *storedHost
	shell   *workbench.Shell
	tester  *ui.Tester
	pending steps
	lines   []string
	reloads int
	// declared lists the error records that the test expects the shell to write; settle fails on any other record.
	declared []shownRecord
	// frames counts the frames that the shell asked for, and drawn the requests that until answered with a frame.
	frames, drawn int
	// treeReads counts the reads of the element tree.
	treeReads int
	// treeEdit changes the element tree that the shell reads, as a window that drew elsewhere.
	treeEdit func(tree []ui.ElementNode)
	// inView tells that the view function builds a frame, where the element tree of a window refuses to be read
	// (ui.Content.ElementTree).
	inView bool
	// ids is the random source of the new identifiers of the shell.
	ids idSource
}

// installedDocument is the document of the installed plugins of the host.
func (h *storedHost) installedDocument() string {
	if h.installed == "" {
		return `{"plugins":[{"id": "fieldprobe", "package": "f", "version": "1.0.0", "folder": "/installed/plugin", "manifest": {"maker": "acme", "id": "fieldprobe", "name": "파일", "description": "fieldprobe", "sections": [
		{"id": "fieldprobe.tree", "name": "파일 트리", "composition": {"kind": "view", "page": "ui/tree.html"}, "height": "fill", "caption": true},
		{"id": "fieldprobe.bookmarks", "name": "북마크", "composition": {"kind": "view", "page": "ui/bookmarks.html"}, "height": 160, "caption": true}]}}]}`
	}
	return h.installed
}

// environment reads the test environment: the form of the environment declaration of an application, whose cards, settings and
// sidebar sets name the probe plugins of these tests.
func environment(t testing.TB) []byte {
	t.Helper()
	text, err := os.ReadFile(filepath.Join("testdata", "test-environment.json"))
	if err != nil {
		t.Fatal(err)
	}
	return text
}

// environmentOf is the environment.json of the shell of stored.
func environmentOf(t testing.TB, stored *storedHost) []byte {
	t.Helper()
	if stored.environment != nil {
		return stored.environment
	}
	return environment(t)
}

// treeCards is the card nodes of a stored tree whose root node is root, in the order of the tree, each with its id as id as well.
func treeCards(root map[string]any) []map[string]any {
	cards := []map[string]any{}
	var visit func(node map[string]any)
	visit = func(node map[string]any) {
		switch {
		case node["kids"] != nil:
			for _, kid := range node["kids"].([]any) {
				visit(kid.(map[string]any)["node"].(map[string]any))
			}
		case node["inner"] != nil:
			visit(node["inner"].(map[string]any))
		default:
			card := map[string]any{"id": node["card"]}
			for key, value := range node {
				card[key] = value
			}
			cards = append(cards, card)
		}
	}
	visit(root)
	return cards
}

// treeBox is the box id in a stored tree whose root node is root, or nil.
func treeBox(root map[string]any, id string) map[string]any {
	if root["box"] == id {
		return root
	}
	if inner, ok := root["inner"].(map[string]any); ok {
		if box := treeBox(inner, id); box != nil {
			return box
		}
	}
	kids, _ := root["kids"].([]any) // silent: a card or a box has no kids.
	for _, kid := range kids {
		if box := treeBox(kid.(map[string]any)["node"].(map[string]any), id); box != nil {
			return box
		}
	}
	return nil
}

func newShell(t testing.TB, stored *storedHost) *shellFixture {
	t.Helper()
	f := startedShell(t, stored)
	f.settle()
	return f
}

// startedShell is newShell without its settle, for a start whose failure the test expects.
func startedShell(t testing.TB, stored *storedHost) *shellFixture {
	t.Helper()
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	return startedShellOf(t, stored, declared)
}

// startedShellOf is startedShell with the declarations declared.
func startedShellOf(t testing.TB, stored *storedHost, declared *workbench.Declarations) *shellFixture {
	t.Helper()
	f, err := madeShell(t, stored, declared)
	if err != nil {
		t.Fatal(err)
	}
	f.tester = ui.NewTester(func(c *ui.Context) {
		f.inView = true
		defer func() { f.inView = false }()
		f.shell.View(c)
	}, int(stored.windowWidth()), 800)
	f.tester.SetSystemSymbols(squareSymbols)
	f.shell.Start()
	return f
}

// madeShell returns the fixture of a shell of the stored host with the declarations declared that is not drawn or started, or the
// error that refuses the shell, for a refusal that the test expects.
func madeShell(t testing.TB, stored *storedHost, declared *workbench.Declarations) (*shellFixture, error) {
	t.Helper()
	f := &shellFixture{t: t, host: stored, pending: make(steps, 256)}
	table := stored.table()
	for name, call := range stored.extra {
		table[name] = call
	}
	shell, err := workbench.NewShell(workbench.ShellOptions{
		Now:       time.Now,
		Detaching: func() []string { return nil },
		Window: func() (workbench.WindowView, error) {
			return workbench.WindowView{Visible: true, Scale: 2, Width: 1200, Height: 800}, nil
		},
		Element: func(string) (uintptr, uintptr, bool) { return 0, 0, false },
		// The fixture draws no native view element, so no frame of it has a surface host to move in a layout transaction.
		OpenLayout:  func() (uint64, error) { return 0, nil },
		Declared:    declared,
		Calls:       workbench.NewCalls(table, f.pending.post),
		Environment: environmentOf(t, stored),
		Installed:   []byte(stored.installedDocument()),
		Invalidate:  func() { f.frames++ },
		Elements:    fixtureElements{f},
		Post:        f.pending.post,
		Report:      func(line string) { f.lines = append(f.lines, line) },
		Reload:      func() { stored.reloads++ },
		Project:     stored.address,
		Library:     stored.library,
		Located:     func(shown, held string) { stored.located, stored.held = shown, held },
		Backdrop:    func(color string) error { stored.backdrops = append(stored.backdrops, color); return nil },
		FirstScreen: func() {},
		OnScreen:    func(run func()) { run() },
		Name:        windowName,
		Random:      &f.ids,
	})
	if err != nil {
		return nil, err
	}
	f.shell = shell
	stored.barHeight = shell.ChromeBarHeight
	return f, nil
}

// squareSymbols stands in for the library of symbols of the system: each symbol paints the square of the box of an icon, which
// tells a symbol from what lies under it at any point of that box.
func squareSymbols(name string, pointSize, scale float64) (image.Image, bool) {
	side := int(math.Ceil(13 * scale))
	mask := image.NewAlpha(image.Rect(0, 0, side, side))
	for i := range mask.Pix {
		mask.Pix[i] = 255
	}
	return mask, true
}

// settle runs every later step and draws the frame that shows their result.
func (f *shellFixture) settle() {
	f.t.Helper()
	f.pending.drain(f.t)
	f.tester.Frame()
	f.pending.drain(f.t)
	f.tester.Frame()
	noteElementNames(f.tester.ElementTree())
	if len(f.lines) > 0 {
		f.t.Fatalf("the shell reported %q", f.lines)
	}
	// A record is accepted only when the test declares it (shellFixture.declared); every other record fails the check.
	for _, event := range f.host.written("workbench.record.error") {
		fields, _ := event["fields"].(map[string]any)
		if record := (shownRecord{fmt.Sprint(fields["where"]), fmt.Sprint(fields["text"])}); !slices.Contains(f.declared, record) {
			f.t.Fatalf("the shell recorded %v", event)
		}
	}
}

// exposedNode returns the element with the element name, and with the item when item is not "".
func exposedNode(nodes []ui.ElementNode, name, item string) (ui.ElementNode, bool) {
	noteElementNames(nodes)
	return findExposed(nodes, name, item)
}

func findExposed(nodes []ui.ElementNode, name, item string) (ui.ElementNode, bool) {
	for _, node := range nodes {
		if exposed, ok := node.Key.(workbench.Exposed); ok && exposed.Name == name && (item == "" || exposed.Item == item) {
			return node, true
		}
		if found, ok := findExposed(node.Children, name, item); ok {
			return found, true
		}
	}
	return ui.ElementNode{}, false
}

// has tells whether the window shows the element: an element without a size holds its index and shows nothing.
func (f *shellFixture) has(name, item string) bool {
	node, ok := exposedNode(f.tester.ElementTree(), name, item)
	return ok && (node.Bounds.W > 0 || node.Bounds.H > 0)
}

// click presses the element with the element name and shows the result.
func (f *shellFixture) click(name, item string) {
	f.t.Helper()
	node, ok := exposedNode(f.tester.ElementTree(), name, item)
	if !ok {
		f.t.Fatalf("no element %s %q; the texts are %q", name, item, f.tester.Texts())
	}
	f.tester.ClickAt(node.Bounds.X+node.Bounds.W/2, node.Bounds.Y+node.Bounds.H/2)
	f.settle()
}

// run runs a command as the endpoint runs it and shows the result.
func (f *shellFixture) run(name string, params any) {
	f.t.Helper()
	raw, err := json.Marshal(params)
	if err != nil {
		f.t.Fatal(err)
	}
	var failure error
	f.shell.Registry().RunLater(name, raw, func(_ any, err error) { failure = err })
	f.settle()
	if failure != nil {
		f.t.Fatal(failure)
	}
}

// answerText runs a command as the endpoint runs it and returns its answer as JSON.
func (f *shellFixture) answerText(name string, params any) string {
	f.t.Helper()
	raw, err := json.Marshal(params)
	if err != nil {
		f.t.Fatal(err)
	}
	answered := false
	var value any
	var failure error
	f.shell.Registry().RunLater(name, raw, func(answer any, err error) { answered, value, failure = true, answer, err })
	f.settle()
	if !answered {
		f.t.Fatalf("%s did not answer", name)
	}
	if failure != nil {
		f.t.Fatalf("%s failed: %v", name, failure)
	}
	text, err := json.Marshal(value)
	if err != nil {
		f.t.Fatal(err)
	}
	return string(text)
}

// audit fails the test when the frame has an interactive element without a command or an element name.
func (f *shellFixture) audit() {
	f.t.Helper()
	if unbound := workbench.Audit(f.tester.ElementTree()); len(unbound) > 0 {
		f.t.Fatalf("elements without a command or an element name: %+v", unbound)
	}
}

// openedShell opens a project through the form of the project home.
func openedShell(t *testing.T) *shellFixture {
	t.Helper()
	f := newShell(t, &storedHost{})
	f.run("core.home.open-path", map[string]string{"path": "/work/alpha"})
	return f
}

// cardsOf returns the stored cards of the active space of the only project.
func (f *shellFixture) cardsOf() []map[string]any {
	f.t.Helper()
	project := f.host.projects[0]
	encoded, err := json.Marshal(project)
	if err != nil {
		f.t.Fatal(err)
	}
	var record struct {
		ActiveSpaceID string `json:"activeSpaceId"`
		Spaces        []struct {
			ID     string
			Layout struct {
				State struct{ Root map[string]any }
			}
		}
	}
	if err := json.Unmarshal(encoded, &record); err != nil {
		f.t.Fatal(err)
	}
	for _, space := range record.Spaces {
		if space.ID == record.ActiveSpaceID {
			return treeCards(space.Layout.State.Root)
		}
	}
	f.t.Fatalf("no active space in %s", encoded)
	return nil
}

// tabbedCards returns the ids of the stored cards that hold tabs.
func (f *shellFixture) tabbedCards() []string {
	var ids []string
	for _, card := range f.cardsOf() {
		data, _ := card["data"].(map[string]any) // silent: a window sidebar has no data.
		if fixed, _ := card["fixed"].(bool); fixed {
			continue
		}
		if data != nil && data["tabs"] != nil {
			ids = append(ids, card["card"].(string))
		}
	}
	return ids
}

// The project home of a window without a project starts with the logo line, the two buttons and the key hint line (docs/spec/projects.md#project-home).
func TestHomeShowsTheStartOfAnEmptyWorkspace(t *testing.T) {
	f := newShell(t, &storedHost{})
	if !f.tester.HasText("어디서 시작할까?") || !f.tester.HasText("새 프로젝트") || !f.tester.HasText("폴더 열기") || !f.tester.HasText("↑↓") || !f.tester.HasText("이동") || !f.tester.HasText("설정 · 플러그인") {
		t.Fatalf("the home shows %q", f.tester.Texts())
	}
	if !f.has("core.chrome.settings", "") || !f.has("core.chrome.projects", "") {
		t.Fatal("the chrome of the home has no logo or no settings button")
	}
	f.audit()
}

func TestTheWindowNamesTheProjectThatItShows(t *testing.T) {
	f := openedShell(t)
	id := f.host.projects[0]["id"].(string)
	if f.host.located != id {
		t.Fatalf("the window names %q, not %s", f.host.located, id)
	}
	// The project home shows no project, so its address names none, and a new start of the workbench starts at the project home (F1149).
	f.run("core.projects.browse", nil)
	if f.host.located != "" {
		t.Fatalf("the project home names the project %q", f.host.located)
	}
	f.run("core.project.activate", map[string]string{"id": id})
	if f.host.located != id {
		t.Fatalf("the window names %q after the activation, not %s", f.host.located, id)
	}
	if err := f.finish("core.project.close", map[string]string{"id": id}); err != nil {
		t.Fatal(err)
	}
	if f.host.located != "" {
		t.Fatalf("the window still names %q", f.host.located)
	}
}

// The start calls are the calls with a rule of the specification at start: performance once with the stored switch
// (docs/spec/performance-trace.md#the-switch), setTheme before the views (docs/spec/native-surfaces.md#view-surfaces) and setMenuLanguage
// for the titles of the menu (docs/spec/host-contract.md#application-menu). appUpdateState is not in the list: no rule of the
// specification requires it at start, so its call at start is a defect until a rule names it.
func TestWindowIsReadyAfterTheSnapshot(t *testing.T) {
	f := newShell(t, &storedHost{})
	// The specification sets no order among these calls, so they are compared as a set.
	got := slices.Clone(f.host.calls)
	slices.Sort(got)
	want := []string{"notificationState", "performance", "pluginsState", "setMenuLanguage", "setTheme", "sidecarsOutdated", "sidecarsRetain", "windowControls", "windowReady", "workspace", "workspace"}
	if !slices.Equal(got, want) {
		t.Fatalf("the start called %v, want %v", got, want)
	}
}

func TestStartSendsTheThemeAndTheLanguageOfTheMenu(t *testing.T) {
	f := newShell(t, &storedHost{})
	if f.host.theme == nil || f.host.language == nil {
		t.Fatalf("the start called %v", f.host.calls)
	}
}

// startCalls are the calls of the start without the appearance and the trace switch, which run in their own order beside them.
func startCalls(calls []string) []string {
	var kept []string
	for _, call := range calls {
		if call != "setTheme" && call != "setMenuLanguage" && call != "performance" {
			kept = append(kept, call)
		}
	}
	return kept
}

func TestHomeFormOpensAProject(t *testing.T) {
	f := openedShell(t)
	if len(f.host.projects) != 1 || f.host.projects[0]["root"] != "/work/alpha" || f.host.projects[0]["title"] != "alpha" {
		t.Fatalf("the store holds %v", f.host.projects)
	}
	if !f.has("core.project-tab", "") || !f.has("core.space-tab", "") || !f.has("core.card", "") {
		t.Fatalf("the project screen shows %q", f.tester.Texts())
	}
	if len(f.host.shown) != 1 {
		t.Fatalf("the shown projects are %v", f.host.shown)
	}
	f.audit()
}

func TestHomeAddCreatesAFolderAtTheSavedPath(t *testing.T) {
	f := newShell(t, &storedHost{savePath: "/work/beta"})
	f.run("core.home.add", nil)
	f.audit()
	if len(f.host.projects) != 1 || f.host.projects[0]["root"] != "/work/beta" {
		t.Fatalf("the store holds %v", f.host.projects)
	}
}

func TestSplitMakesACardAndStoresIt(t *testing.T) {
	f := projectWithPlugins(t)
	before := f.tabbedCards()
	f.click("core.card.split-x", before[0])
	f.click("core.picker.item", "acme")
	after := f.tabbedCards()
	if len(after) != len(before)+1 {
		t.Fatalf("the split stored %v after %v", after, before)
	}
	for _, id := range after {
		if !f.has("core.card", id) {
			t.Fatalf("card %s is not drawn", id)
		}
	}
	f.audit()
	f.click("core.card.close", after[len(after)-1])
	if len(f.tabbedCards()) != len(before) {
		t.Fatalf("the close stored %v", f.tabbedCards())
	}
}

func TestTabsOfACard(t *testing.T) {
	f := projectWithPlugins(t)
	card := f.tabbedCards()[0]
	f.click("core.card.add", card)
	f.click("core.picker.item", "acme")
	cards := f.cardsOf()
	var tabs []any
	for _, stored := range cards {
		if stored["id"] == card {
			tabs = stored["data"].(map[string]any)["tabs"].([]any)
		}
	}
	if len(tabs) != 2 {
		t.Fatalf("the card holds %v", tabs)
	}
	first := tabs[0].(map[string]any)["id"].(string)
	f.click("core.card.tab", first)
	f.click("core.card.tab-close", first)
	for _, stored := range f.cardsOf() {
		if stored["id"] == card && len(stored["data"].(map[string]any)["tabs"].([]any)) != 1 {
			t.Fatalf("the card holds %v", stored["data"])
		}
	}
	f.audit()
}

func TestSpacesOfAProject(t *testing.T) {
	f := openedShell(t)
	f.click("core.space-tab.add", "")
	project := f.host.projects[0]
	if len(project["spaces"].([]any)) != 2 {
		t.Fatalf("the project holds %v", project["spaces"])
	}
	first := project["spaces"].([]any)[0].(map[string]any)["id"].(string)
	f.click("core.space-tab", first)
	if f.host.projects[0]["activeSpaceId"] != first {
		t.Fatalf("the active space is %v", f.host.projects[0]["activeSpaceId"])
	}
	f.click("core.space-tab.close", first)
	if len(f.host.projects[0]["spaces"].([]any)) != 1 {
		t.Fatalf("the project holds %v", f.host.projects[0]["spaces"])
	}
	f.audit()
}

func TestStoredProjectOpensItsLayout(t *testing.T) {
	first := projectWithPlugins(t)
	card := first.tabbedCards()[0]
	first.click("core.card.split-x", card)
	first.click("core.picker.item", "acme")
	cards := first.tabbedCards()
	second := newShell(t, first.host)
	second.click("core.home.open", first.host.projects[0]["id"].(string))
	for _, id := range cards {
		if !second.has("core.card", id) {
			t.Fatalf("card %s is not drawn; the texts are %q", id, second.tester.Texts())
		}
	}
}

func TestHostFailureShowsInTheHome(t *testing.T) {
	f := newShell(t, &storedHost{failing: map[string]error{"projectFolder": fmt.Errorf("project directory is gone")}})
	if _, err := f.shell.Registry().Run("core.home.open-path", json.RawMessage(`{"path":"/work/alpha"}`)); err != nil {
		t.Fatal(err)
	}
	f.pending.drain(t)
	f.tester.Frame()
	if !f.tester.HasText("project directory is gone") {
		t.Fatalf("the project home shows %q", f.tester.Texts())
	}
}

// until runs the steps until done reports true, and draws a frame when the shell asked for one, as the window does: a command
// whose run asked for a frame answers after it (docs/spec/exposure.md#registration).
func (f *shellFixture) until(done func() bool) {
	f.t.Helper()
	f.pending.until(f.t, func() bool {
		if f.frames > f.drawn {
			f.drawn = f.frames
			f.tester.Frame()
		}
		return done()
	})
}

// until runs the steps until done reports true. It judges done once at each event that can change the state: a step, and a
// change of the goroutines of the workbench (activity), which a host call makes when it ends or waits at a gate or
// a mailbox of the test. It has no time limit: a state that never arrives holds the test, and the limit of the test runner reports
// it.
func (s steps) until(t testing.TB, done func() bool) {
	t.Helper()
	for !done() {
		s.next()
	}
}

// core.project.open adds the folder as a project with a fresh layout, shows it and answers with the project.
func TestProjectOpenCommandOpensTheFolder(t *testing.T) {
	stored := &storedHost{}
	f := newShell(t, stored)
	var answer any
	var failure error
	answered := false
	f.shell.Registry().RunLater("core.project.open", json.RawMessage(`{"root":"/work/alpha"}`), func(value any, err error) {
		answered, answer, failure = true, value, err
	})
	f.settle()
	if !answered || failure != nil {
		t.Fatalf("the command answered %v with %v", answered, failure)
	}
	project := status[map[string]any](t, f, "core.project")
	text, err := json.Marshal(answer)
	if err != nil {
		t.Fatal(err)
	}
	var opened struct {
		ID   string `json:"id"`
		Root string `json:"root"`
	}
	if err := json.Unmarshal(text, &opened); err != nil {
		t.Fatal(err)
	}
	if opened.Root != "/work/alpha" || project["id"] != opened.ID || len(stored.projects) != 1 || stored.projects[0]["color"] != "#ffb36b" {
		t.Fatalf("the command answered %s, the shell shows %v and stores %v", text, project, stored.projects)
	}
}

// answerOf runs the command name, which may answer in a later step, and returns the text of its answer.
func (f *shellFixture) answerOf(name string, params any) string {
	f.t.Helper()
	raw, err := json.Marshal(params)
	if err != nil {
		f.t.Fatal(err)
	}
	var value any
	var failure error
	answered := false
	f.shell.Registry().RunLater(name, raw, func(result any, err error) { value, failure, answered = result, err, true })
	f.settle()
	if !answered || failure != nil {
		f.t.Fatalf("%s answered %v with %v", name, answered, failure)
	}
	text, err := json.Marshal(value)
	if err != nil {
		f.t.Fatal(err)
	}
	return string(text)
}

// core.project.close answers after the host removed the project, as a client that closes the last window reads it.
func TestProjectCloseCommandAnswersThatItClosed(t *testing.T) {
	f := openedShell(t)
	id := f.host.projects[0]["id"].(string)
	if got := f.answerOf("core.project.close", map[string]string{"id": id}); got != `{"closed":true}` {
		t.Fatalf("the command answered %s", got)
	}
	if len(f.host.projects) != 0 {
		t.Fatalf("the host still stores %v", f.host.projects)
	}
}

func TestProjectCloseCommandAnswersThatTheHostKeptTheProject(t *testing.T) {
	f := openedShell(t)
	f.host.keepsProjects = true
	id := f.host.projects[0]["id"].(string)
	if got := f.answerOf("core.project.close", map[string]string{"id": id}); got != `{"closed":false}` {
		t.Fatalf("the command answered %s", got)
	}
	if len(f.host.projects) != 1 {
		t.Fatalf("the host stores %v", f.host.projects)
	}
}

func TestProjectCloseCommandRefusesAnUnknownProject(t *testing.T) {
	f := openedShell(t)
	if err := f.finish("core.project.close", map[string]string{"id": "project-none"}); err == nil || err.Error() != "Unknown project: project-none" {
		t.Fatalf("the command failed with %v", err)
	}
}

// core.window.new opens a window and answers null when the host opened it.
func TestWindowNewCommandOpensAWindow(t *testing.T) {
	f := newShell(t, &storedHost{})
	var answer any = "no answer"
	var failure error
	f.shell.Registry().RunLater("core.window.new", json.RawMessage(`{}`), func(value any, err error) { answer, failure = value, err })
	f.settle()
	if failure != nil || answer != nil {
		t.Fatalf("the command answered %v with %v", answer, failure)
	}
	if !f.host.called("windowNew") {
		t.Fatalf("the host received %v", f.host.calls)
	}
}

// A folder that holds a settings file shows them when it opens, as after a start of the application.
func TestAnOpenedFolderTakesTheSettingsOfItsFile(t *testing.T) {
	stored := &storedHost{folderSettings: map[string]map[string]any{"/work/alpha": {"mode": "light"}}}
	f := newShell(t, stored)
	if err := f.finish("core.project.open", map[string]string{"root": "/work/alpha"}); err != nil {
		t.Fatal(err)
	}
	var theme struct {
		Scheme string `json:"scheme"`
	}
	if err := json.Unmarshal(stored.theme, &theme); err != nil {
		t.Fatal(err)
	}
	if theme.Scheme != "light" {
		t.Fatalf("the window shows the scheme %s of %s", theme.Scheme, stored.theme)
	}
}

// A folder that the application knows opens as the project that it is.
func TestOpeningAKnownFolderAddsNoProject(t *testing.T) {
	f := newShell(t, &storedHost{})
	for range 2 {
		if err := f.finish("core.project.open", map[string]string{"root": "/work/alpha"}); err != nil {
			t.Fatal(err)
		}
	}
	projects := status[[]map[string]any](t, f, "core.projects")
	if len(projects) != 1 {
		t.Fatalf("the window lists %v", projects)
	}
}

// Coming back to the application keeps the theme: the mode is a setting.
func TestAnActivationKeepsTheTheme(t *testing.T) {
	stored := &storedHost{}
	f := newShell(t, stored)
	before := string(stored.theme)
	f.shell.Event("window-active", nil)
	f.settle()
	if got := string(stored.theme); got != before {
		t.Fatalf("the theme went from %s to %s", before, got)
	}
}

// A project whose settings file the host refused does not open, and the window states the reason (docs/spec/projects.md#settings).
func TestAProjectWithARefusedSettingsFileDoesNotOpen(t *testing.T) {
	project := storedProject(tab("tab-aaaaaa", "notes"))
	project["settingsError"] = "the settings file is refused"
	f := newShell(t, &storedHost{projects: []map[string]any{project}})
	f.shell.Registry().RunLater("core.project.activate", json.RawMessage(`{"id":"`+project["id"].(string)+`"}`), func(_ any, err error) {
		if err != nil {
			t.Error(err)
		}
	})
	f.pending.drain(t)
	f.tester.Frame()
	if errors := f.host.written("workbench.record.error"); len(errors) != 1 || !strings.Contains(fmt.Sprint(errors[0]), "the settings file is refused") {
		t.Fatalf("the shell recorded %v", errors)
	}
	if opened := f.host.called("projectOpen"); opened {
		t.Fatal("the window opened the project")
	}
}

// The host answers a folder that it knows with its project, and the window keeps one tab of that project.
func TestProjectOpenCommandShowsAKnownFolderOnce(t *testing.T) {
	stored := &storedHost{}
	f := newShell(t, stored)
	for range 2 {
		if err := f.finish("core.project.open", map[string]string{"root": "/work/alpha"}); err != nil {
			t.Fatal(err)
		}
	}
	if projects := status[[]map[string]any](t, f, "core.projects"); len(projects) != 1 {
		t.Fatalf("the window holds the projects %v", projects)
	}
}

func TestProjectOpenCommandRefusesAnEmptyRoot(t *testing.T) {
	f := newShell(t, &storedHost{})
	if err := f.finish("core.project.open", map[string]string{"root": " "}); err == nil || err.Error() != "Project directory is empty" {
		t.Fatalf("the command failed with %v", err)
	}
}

// declaredStartRow is the title bar row of a window that starts without a test value: the declared chrome metric chrome-h, which the host
// sets for the first draw, so the start needs no placement that only moves the row.
func declaredStartRow() float64 {
	declared, err := workbench.Declared()
	if err != nil {
		panic(err)
	}
	row, ok := declared.Metric("chrome-h")
	if !ok {
		panic("the declaration has no chrome metric chrome-h")
	}
	return row
}

// syncAnswer answers syncSurfaces as the host does: each visible surface of the request is seated on the scale of the window, and the
// window buttons are answered with the bar of the shell.
func (h *storedHost) syncAnswer(argument json.RawMessage) (any, error) {
	var request map[string]any
	if err := json.Unmarshal(argument, &request); err != nil {
		return nil, err
	}
	return map[string]any{"ticket": 1, "placements": seatPlacements(request, 2), "chrome": h.chromeAnswer()}, nil
}

// chromeAnswer answers the window buttons of the host: a button of the height of its control, centered in the bar of the shell, which
// the verification of the window buttons reads. Without a shell the answer names no buttons.
func (h *storedHost) chromeAnswer() map[string]any {
	if h.controls.W > 0 {
		return map[string]any{"controls": h.controls, "row": 40.0}
	}
	if h.barHeight == nil {
		return map[string]any{}
	}
	const buttons = 16.0
	return map[string]any{"controls": map[string]any{"x": 0.0, "y": (float64(h.barHeight()) - buttons) / 2, "w": 0.0, "h": buttons}}
}

// presentedPlacements answers presentSurfaces with the placements that the preparation seated, as the host answers the placements it
// applied (docs/spec/native-surfaces.md).
func presentedPlacements(argument json.RawMessage) (any, error) {
	var request map[string]any
	if err := json.Unmarshal(argument, &request); err != nil {
		return nil, err
	}
	placements, _ := request["placements"].([]any)
	if placements == nil {
		placements = []any{}
	}
	return placements, nil
}

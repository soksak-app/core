package workbench

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"maps"
	"reflect"
	"slices"
	"strings"
	"time"

	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// The projects of a window and the binding of the plane to the stored layout of a space, as packages/workbench/projects.js does.

// storedLayout is a stored layout: the state of the plane with the other members as they are stored.
type storedLayout struct {
	State          layout.State    `json:"state"`
	Groups         json.RawMessage `json:"groups"`
	Leader         json.RawMessage `json:"leader"`
	LastCard       json.RawMessage `json:"lastCard"`
	Named          int             `json:"named"`
	FocusedID      json.RawMessage `json:"focusedId"`
	WindowSidebars json.RawMessage `json:"windowSidebars"`
	Sidebars       json.RawMessage `json:"sidebars"`
	// Layers are the tabs of the layers of the space without a home, stored only while it holds one (docs/spec/projects.md#owned-members).
	Layers []layout.Tab `json:"layers"`
}

// newLayout returns the layout of a new space, from the grid of the environment declaration: its tree, each card node with the tabs that
// it declares as its data, the card focus of the environment as its focused card, the size record of each fixed window sidebar, its
// declared size or else the setting sidebarWidth, and no section choice (docs/spec/projects.md#project-folder).
func (s *Shell) newLayout() (json.RawMessage, error) {
	var leader *string
	last := 1
	windowSidebars := map[string]any{}
	var node func(raw json.RawMessage) (map[string]any, error)
	node = func(raw json.RawMessage) (map[string]any, error) {
		var fields map[string]json.RawMessage
		if err := json.Unmarshal(raw, &fields); err != nil {
			return nil, fmt.Errorf("the grid of the environment declares the node %s: %w", raw, err)
		}
		out := map[string]any{}
		for key, value := range fields {
			out[key] = value
		}
		switch {
		case fields["kids"] != nil:
			var kids []struct {
				Share json.RawMessage `json:"share"`
				Node  json.RawMessage `json:"node"`
			}
			if err := json.Unmarshal(fields["kids"], &kids); err != nil {
				return nil, fmt.Errorf("the grid of the environment declares the kids %s: %w", fields["kids"], err)
			}
			made := []map[string]any{}
			for _, kid := range kids {
				inner, err := node(kid.Node)
				if err != nil {
					return nil, err
				}
				made = append(made, map[string]any{"share": kid.Share, "node": inner})
			}
			out["kids"] = made
		case fields["card"] != nil:
			var id string
			if err := json.Unmarshal(fields["card"], &id); err != nil {
				return nil, fmt.Errorf("the grid of the environment declares the card %s: %w", fields["card"], err)
			}
			// The leader of the root level is its first card that is not a window sidebar, and lastCard the largest card number of the
			// declared cards, at least 1 (docs/spec/groups.md#storage).
			if leader == nil && !layout.IsWindowSide(id) {
				leader = &id
			}
			if n, ok := layout.CardNumber(id); ok {
				last = max(last, n)
			}
			if layout.IsWindowSide(id) {
				key := layout.SizeKey(id)
				size := fields[key]
				// default: a fixed sidebar whose size the environment declaration omits starts with the setting sidebarWidth on its
				// axis (docs/spec/external-sidebars.md).
				if size == nil {
					var err error
					if size, err = json.Marshal(s.settings.Value("sidebarWidth")); err != nil {
						return nil, err
					}
				}
				windowSidebars[id] = map[string]json.RawMessage{key: size}
			}
			delete(out, "tabs")
			if fields["tabs"] != nil {
				var tabs []struct {
					Plugin string `json:"plugin"`
					Title  string `json:"title"`
				}
				if err := json.Unmarshal(fields["tabs"], &tabs); err != nil {
					return nil, fmt.Errorf("the grid of the environment declares the tabs of %s: %w", id, err)
				}
				made := make([]layout.Tab, 0, len(tabs))
				for _, tab := range tabs {
					// A first tab of a space has no source tab, so its origin is null, written with the layout that creates it
					// (docs/spec/projects.md#tab-origin). It has no agent role, so its member role is null
					// (docs/spec/agent-roles.md#tab-role-state).
					made = append(made, layout.Tab{ID: s.issueTab(made), Plugin: tab.Plugin, Title: tab.Title,
						Rest: map[string]json.RawMessage{"origin": json.RawMessage(`{"directory":null}`), "role": json.RawMessage("null")}})
				}
				// A content card that declares no tab starts empty, with the active id null
				// (docs/spec/plugins.md#environmentjson).
				if len(made) > 0 {
					out["data"] = tabData(made, made[0].ID)
				} else {
					out["data"] = map[string]any{"tabs": made, "activeId": nil}
				}
			}
		}
		return out, nil
	}
	root, err := node(s.grid.Root)
	if err != nil {
		return nil, err
	}
	return json.Marshal(map[string]any{"state": map[string]any{"root": root}, "leader": leader,
		"lastCard": last, "focusedId": s.focus, "windowSidebars": windowSidebars, "sidebars": map[string]any{}, "named": 0})
}

// issueTab returns a new tab id that also differs from the tabs of the card that is being made.
func (s *Shell) issueTab(made []layout.Tab) string {
	for {
		id := s.newTabID()
		repeated := false
		for _, tab := range made {
			repeated = repeated || tab.ID == id
		}
		if !repeated {
			return id
		}
	}
}

// tabData is the data of a card that holds tabs.
func tabData(tabs []layout.Tab, active string) map[string]any {
	return map[string]any{"tabs": tabs, "activeId": active}
}

// openFolder adds the folder as a project of the color and shows it, as projects.open does. done takes the stored project, or the
// failure, after the project is shown.
func (s *Shell) openFolder(folder ProjectFolderValue, color string, done func(project json.RawMessage, err error)) {
	first, err := s.newLayout()
	if err != nil {
		done(nil, err)
		return
	}
	space := layout.Space{ID: s.newSpaceID(), Title: "SPACE1", Layout: first}
	id := s.newProjectID()
	record := map[string]any{"id": id, "root": folder.Root, "identity": folder.Identity, "title": baseName(folder.Root),
		"color": color, "named": 1, "spaces": []layout.Space{space}, "activeSpaceId": space.ID, "settings": map[string]any{}}
	s.calls.CallInOrder("workspace", "workspace", map[string]any{"kind": "add", "project": record}, func(value any, err error) {
		if err != nil {
			done(nil, err)
			return
		}
		raw, err := json.Marshal(value)
		if err != nil {
			done(nil, err)
			return
		}
		added, err := readProject(raw)
		if err != nil {
			done(nil, err)
			return
		}
		s.adoptAdded(added.ID, func(err error) {
			if err != nil {
				done(nil, err)
				return
			}
			s.activateThen(added.ID, func(err error) {
				if err != nil {
					done(nil, err)
					return
				}
				done(raw, nil)
			})
		})
	})
}

// adoptAdded takes the project id that the workspace just added or already knew, as readProjects does after an add: the record of
// the workspace holds the settings of the file of its folder, which the answer of the add does not. A project that the window holds
// keeps its layouts and takes the settings.
func (s *Shell) adoptAdded(id string, done func(err error)) {
	s.calls.CallInOrder("workspace", "workspace", map[string]string{"kind": "snapshot"}, func(value any, err error) {
		if err != nil {
			done(err)
			return
		}
		snapshot, err := decode[struct {
			Projects []json.RawMessage `json:"projects"`
		}](value)
		if err != nil {
			done(err)
			return
		}
		for _, raw := range snapshot.Projects {
			stored, err := readProject(raw)
			if err != nil {
				done(err)
				return
			}
			if stored.ID != id {
				continue
			}
			if known := s.project(id); known != nil {
				delete(known.Rest, "settings")
				if settings, ok := stored.Rest["settings"]; ok {
					known.Rest["settings"] = settings
				}
				done(nil)
				return
			}
			s.projects = append(s.projects, stored)
			done(nil)
			return
		}
		done(fmt.Errorf("Unknown project: %s", id))
	})
}

// projectOpenColor is the color of a project that core.project.open opens without one, the first tint.
const projectOpenColor = "#ffb36b"

// drawnColor reports whether color has the form #rrggbb, in either letter case, which every workbench draws as the color of a project
// (docs/spec/projects.md#project-folder).
func drawnColor(color string) bool {
	if len(color) != 7 || color[0] != '#' {
		return false
	}
	for _, digit := range color[1:] {
		if !strings.ContainsRune("0123456789abcdefABCDEF", digit) {
			return false
		}
	}
	return true
}

// registerProjectOpen registers core.project.open, which opens a folder for an endpoint client as the project home form does for a person.
func (s *Shell) registerProjectOpen() {
	s.registry.CommandLater("core.project.open", func(raw json.RawMessage, answer func(any, error)) {
		value, err := params[struct {
			Root  string  `json:"root"`
			Color *string `json:"color"`
		}](raw)
		switch {
		case err != nil:
			answer(nil, Refuse(InvalidParams, "core.project.open: %s", err))
			return
		case value.Color != nil && !drawnColor(*value.Color):
			answer(nil, Refuse(InvalidParams, "color must have the form #rrggbb"))
			return
		case strings.TrimSpace(value.Root) == "":
			answer(nil, errors.New("Project directory is empty"))
			return
		}
		color := projectOpenColor
		if value.Color != nil {
			color = *value.Color
		}
		// The action marker of opening a project (docs/spec/performance-trace.md#producers).
		s.events.Trace("action", func() map[string]any { return map[string]any{"kind": "project.open", "root": value.Root} })
		s.openRoot(value.Root, color, func(project json.RawMessage, err error) {
			if err != nil {
				answer(nil, err)
				return
			}
			answer(project, nil)
		})
	})
}

// openRoot opens the folder of root as a project on a fresh layout.
func (s *Shell) openRoot(root, color string, done func(project json.RawMessage, err error)) {
	s.calls.Call("projectFolder", root, func(reply any, err error) {
		if err != nil {
			done(nil, err)
			return
		}
		folder, err := decode[ProjectFolderValue](reply)
		if err != nil {
			done(nil, err)
			return
		}
		s.openFolder(folder, color, done)
	})
}

// registerProjectClose registers core.project.close. The window that shows the project asks about its modified tabs, and the
// command answers when the host removed the project or when a tab or another window kept it.
func (s *Shell) registerProjectClose() {
	s.registry.CommandLater("core.project.close", func(raw json.RawMessage, answer func(any, error)) {
		value, err := params[idParam](raw)
		if err != nil {
			answer(nil, Refuse(InvalidParams, "core.project.close: %s", err))
			return
		}
		if s.project(value.ID) == nil {
			answer(nil, fmt.Errorf("Unknown project: %s", value.ID))
			return
		}
		remove := func() {
			s.removeProjectThen(value.ID, func(removed bool, err error) {
				if err != nil {
					answer(nil, err)
					return
				}
				answer(closed(removed), nil)
			})
		}
		if value.ID != s.active {
			remove()
			return
		}
		s.settleModified(closeAnswers, func(settled bool) {
			if !settled {
				answer(closed(false), nil)
				return
			}
			remove()
		})
	})
}

// newWindow opens a new unassigned window, as projects.newWindow does, and gives done the outcome of the host call.
func (s *Shell) newWindow(done func(err error)) {
	cids := s.events.BeginOperation("workbench.window.operation", map[string]any{"action": "new"})
	s.calls.Caused(cids).Call("windowNew", nil, func(_ any, err error) { done(err) })
}

// ProjectFolderValue is the answer of projectFolder and projectCreate.
type ProjectFolderValue struct {
	Root     string `json:"root"`
	Identity string `json:"identity"`
}

// freeTint returns the first tint that no project uses, or the first tint when every tint is used.
func (s *Shell) freeTint() string {
	for _, tint := range tints {
		used := false
		for _, project := range s.projects {
			used = used || project.Color == tint
		}
		if !used {
			return tint
		}
	}
	return tints[0]
}

// activate shows the project id in the window, as projects.activate does.
func (s *Shell) activate(id string) { s.activateThen(id, s.failed) }

// activateThen is activate that runs done after the project is shown, or with the error that refused or failed it.
func (s *Shell) activateThen(id string, done func(err error)) {
	project := s.project(id)
	if project == nil {
		done(fmt.Errorf("Unknown project: %s", id))
		return
	}
	var refused string
	if err := member(project.Rest, "settingsError", &refused); err != nil {
		done(err)
		return
	}
	// The host refused the settings file of the project, so the window does not open it (docs/spec/projects.md#settings).
	if refused != "" {
		done(errors.New(refused))
		return
	}
	// The settings of the project are checked before the window opens it, so a refused project leaves the window as it was
	// (checkProject and selectProject of packages/workbench/projects.js and packages/workbench/settings.js).
	var overrides map[string]any
	if err := member(project.Rest, "settings", &overrides); err != nil {
		done(err)
		return
	}
	if err := s.settings.Check(s.settings.Common(), overrides); err != nil {
		done(err)
		return
	}
	open := func() {
		s.keep()
		s.saveGeometry(func(err error) {
			if err != nil {
				done(err)
				return
			}
			s.openStored(id, project, done)
		})
	}
	// Replace mode asks about the modified tabs of the shown project first, because opening replaces it (docs/spec/projects.md#settings).
	if !s.replacesShown(id) {
		open()
		return
	}
	s.settleModified(closeAnswers, func(settled bool) {
		if !settled {
			done(nil)
			return
		}
		open()
	})
}

// replacesShown tells whether opening the project id replaces the project that the window shows: replace mode opens the project in
// the window of the shown project (docs/spec/projects.md#settings).
func (s *Shell) replacesShown(id string) bool {
	return s.settings.Value("projectOpening") == "replace" && s.active != "" && !s.browsing && s.active != id
}

// releaseReplaced releases the shown project when the open of id replaced it: the project keeps its stored state and stays in the
// registry, and the window forgets its surfaces, as releaseProject of packages/workbench/projects.js does.
func (s *Shell) releaseReplaced(id string, done func(err error)) {
	if !s.replacesShown(id) {
		done(nil)
		return
	}
	shown := s.active
	s.calls.Call("projectRelease", shown, func(_ any, err error) {
		if err != nil {
			done(err)
			return
		}
		var tabs []string
		for tab, held := range s.surfaces.held {
			if held.owner == shown {
				tabs = append(tabs, tab)
			}
		}
		s.forgetSurfaces(tabs)
		delete(s.windowProjects, shown)
		s.activity.Sync()
		done(nil)
	})
}

// openStored asks the host for the window of the stored project, as the rest of projects.activate does, and shows the project when
// the window is this one.
func (s *Shell) openStored(id string, project *projectRecord, done func(err error)) {
	root, identity, geometry := project.Root, project.Identity, project.Rest["geometry"]
	s.calls.Call("projectFolder", root, func(value any, err error) {
		if err != nil {
			done(err)
			return
		}
		folder, err := decode[ProjectFolderValue](value)
		if err != nil {
			done(err)
			return
		}
		if folder.Identity != identity {
			done(fmt.Errorf("Project directory has changed: %s", root))
			return
		}
		cids := s.events.BeginOperation("workbench.project.operation", map[string]any{"action": "open", "project": id})
		s.calls.Caused(cids).Call("projectOpen", map[string]any{"id": id, "root": root, "separate": s.settings.Value("projectOpening") == "windows", "geometry": geometry}, func(value any, err error) {
			if err != nil {
				done(err)
				return
			}
			opened, err := decode[struct {
				Local bool `json:"local"`
			}](value)
			if err != nil {
				done(err)
				return
			}
			opening := map[string]any{"lastOpened": time.Now().UnixMilli()}
			if project := s.project(id); project != nil {
				if err := project.take(opening); err != nil {
					done(err)
					return
				}
			}
			s.patch(id, opening)
			if opened.Local {
				s.releaseReplaced(id, func(err error) {
					if err != nil {
						done(err)
						return
					}
					s.showThen(id, done)
				})
				return
			}
			// Another window holds the project, so this window leaves the project home for the project that it shows.
			s.showThen(s.active, done)
		})
	})
}

// saveGeometry stores the size and position of the window for the project that it shows, as projects.saveGeometry does. The project home
// and a window without an ordinary size store nothing, and so does a geometry that the window stored last.
func (s *Shell) saveGeometry(done func(err error)) {
	id := s.active
	if id == "" || s.browsing {
		done(nil)
		return
	}
	s.calls.Call("windowState", nil, func(value any, err error) {
		if err != nil {
			done(err)
			return
		}
		geometry, err := json.Marshal(value)
		if err != nil {
			done(err)
			return
		}
		if string(geometry) == "null" || string(s.savedGeometry[id]) == string(geometry) {
			done(nil)
			return
		}
		s.calls.CallInOrder("workspace", "workspace", map[string]any{"kind": "patch", "id": id, "patch": map[string]any{"geometry": json.RawMessage(geometry)}}, func(_ any, err error) {
			if err != nil {
				done(err)
				return
			}
			s.savedGeometry[id] = geometry
			if project := s.project(id); project != nil {
				if project.Rest == nil {
					project.Rest = map[string]json.RawMessage{}
				}
				project.Rest["geometry"] = geometry
			}
			done(nil)
		})
	})
}

// show puts the project id on the screen.
func (s *Shell) show(id string) { s.showThen(id, s.failed) }

// showThen is show that runs done after the host took the project, or with the error that failed it.
func (s *Shell) showThen(id string, done func(err error)) {
	project := s.project(id)
	if project == nil {
		done(nil)
		return
	}
	if err := s.loadSpace(project); err != nil {
		done(err)
		return
	}
	s.active, s.browsing = id, false
	// The shown project has no spaces that this window stored, as select of packages/workbench/projects.js.
	s.savedLayout = ""
	s.windowProjects[id] = true
	s.options.Library = ""
	s.options.Located(id, "")
	s.errors.Hide(workbenchErrorPlace)
	// The settings of the shown project are those that the store holds, which a write of this window reaches in the record only at
	// the change event of the store, so the window reads the store first, as selectProject of packages/workbench/settings.js does.
	s.calls.CallInOrder("workspace", "workspace", map[string]string{"kind": "snapshot"}, func(value any, err error) {
		if err != nil {
			done(fmt.Errorf("show project: %w", err))
			return
		}
		if err := s.compareData(value); err != nil {
			done(fmt.Errorf("show project: %w", err))
			return
		}
		snapshot, err := decode[struct {
			Common map[string]any `json:"common"`
		}](value)
		if err != nil {
			done(fmt.Errorf("show project: %w", err))
			return
		}
		settingsErr := s.beginSettings(orEmpty(snapshot.Common))
		s.calls.Call("projectShown", map[string]any{"project": map[string]string{"id": id, "root": project.Root, "title": project.Title}},
			func(_ any, err error) {
				s.shownProject(err)
				done(errors.Join(settingsErr, err))
			})
		s.options.Invalidate()
	})
	s.tabsSettled()
	s.options.Invalidate()
}

// checkStoredSpace checks the stored layout of a space, whose tabs carry the mark of a layer, an owned member of format 5
// (docs/spec/projects.md#owned-members).
func checkStoredSpace(space *layout.Space, units []layout.PluginUnit) error {
	return layout.CheckStoredLayout(space.Layout, units)
}

// loadSpace makes the plane of the active space of project.
func (s *Shell) loadSpace(project *projectRecord) error {
	space, err := layout.SpaceIn(&project.Project, project.ActiveSpaceID)
	if err != nil {
		return err
	}
	// The space opens after the check of its stored layout that the project home preview runs, as build of packages/workbench/plane.js
	// does, with the prefix of docs/spec/groups.md#storage.
	if err := checkStoredSpace(space, s.pluginUnits()); err != nil {
		return fmt.Errorf("projects.json: project %s space %s: %w", project.Root, space.ID, err)
	}
	var stored storedLayout
	if err := json.Unmarshal(space.Layout, &stored); err != nil {
		return fmt.Errorf("space %s: %w", space.ID, err)
	}
	// The layer tabs of the space stay in their home cards with their marks, and the layers without a home in the list of the space
	// (docs/spec/plugins.md#layers).
	var loose []layout.Tab
	if stored.State, loose, err = s.layersOnAdopt(stored.State, stored.Layers, spaceKey(project.ID, space.ID)); err != nil {
		return fmt.Errorf("space %s: %w", space.ID, err)
	}
	if space.ID != s.planeSpace {
		s.leavePlace()
	}
	s.planeSpace = space.ID
	s.tabsNamed = stored.Named
	gap := s.palette.PlaneGap()
	width, height := 0.0, 0.0
	if s.plane != nil {
		width, height = s.plane.Width(), s.plane.Height()
	}
	// The smallest drawn card keeps the grab width of its active tab in its head (docs/spec/groups.md#minimum-size).
	minWidth, err := s.options.Declared.CardMinimumWidth()
	if err != nil {
		return fmt.Errorf("space %s: %w", space.ID, err)
	}
	grid, err := layout.New(nil, layout.Options{Gap: &gap, MinWidth: &minWidth, Width: &width, Height: &height})
	if err != nil {
		return fmt.Errorf("space %s: %w", space.ID, err)
	}
	// The refusals of the stored layout carry the prefix of docs/spec/groups.md#storage.
	plane, err := layout.ReadTree(stored.State, stored.Groups, stored.Leader, stored.LastCard, s.groupOptions(), grid)
	if err != nil {
		return fmt.Errorf("projects.json: project %s space %s: %w", project.Root, space.ID, err)
	}
	if err := s.sidebars.Restore(stored.Sidebars); err != nil {
		return fmt.Errorf("space %s: %w", space.ID, err)
	}
	s.windowSidebars = map[string]layout.WindowSidebar{}
	if len(stored.WindowSidebars) > 0 {
		if s.windowSidebars, err = layout.RestoreWindowSidebars(stored.WindowSidebars); err != nil {
			return fmt.Errorf("space %s: %w", space.ID, err)
		}
	}
	s.showPlane(plane)
	s.looseLayers = loose
	s.fullscreen = ""
	// A new space stores no focus and focuses the card that workspace.focus of the environment names (docs/spec/plugins.md#environmentjson);
	// a stored group card focuses the first card with a tab; a stored null keeps the focus clear (docs/spec/groups.md#focus), and so
	// does the stored focus of a card that left the layout, because the workbench chooses no card for the ring
	// (docs/spec/projects.md#persistence).
	focused, err := storedFocus(stored.FocusedID)
	if err != nil {
		return fmt.Errorf("space %s: %w", space.ID, err)
	}
	switch {
	case focused == nil:
		s.focusCard("")
	case *focused == "":
		// A layout whose grid is not the grid of the environment has no focus card of it, and focuses its first card with a tab.
		if _, known := plane.Card(s.focus); known && !plane.IsGroup(s.focus) {
			s.focusCard(s.focus)
		} else {
			s.focusCard(s.firstCard())
		}
	case plane.IsGroup(*focused):
		s.focusCard(s.firstCard())
	default:
		if _, known := plane.Card(*focused); known {
			s.focusCard(*focused)
		} else {
			s.focusCard("")
		}
	}
	if _, err := s.arrangeWindowSidebars(); err != nil {
		return fmt.Errorf("space %s: %w", space.ID, err)
	}
	s.operated = map[string]map[string]layout.Side{}
	s.columnsChanged = true
	// The views of this space take the scale that changed while it was off the screen.
	s.followScale()
	return nil
}

// arrangeWindowSidebars matches the fixed sidebars of the plane to the settings left and right, and tells whether the plane changed.
// A plane without its size has no room for a column, and its first frame arranges it.
func (s *Shell) arrangeWindowSidebars() (bool, error) {
	if s.plane == nil || s.plane.Width() == 0 {
		return false, nil
	}
	shown := func(side string) bool {
		on, _ := s.settings.Value(side).(bool) // silent: the settings store checks the type of the value.
		return on
	}
	width, _ := s.settings.Value("sidebarWidth").(float64) // silent: the settings store checks the type of the value.
	minimum := s.sidebarSizes().Min
	// The sides whose links give a set for the focused card hold a sidebar while their switch is on, arranged in the order
	// (docs/spec/external-sidebars.md).
	changed, err := layout.ArrangeWindowSidebars(s.plane, s.sidebarOrder(), s.sidebars.SetSides(s.focusedSurface()), s.windowSidebars, width, minimum, shown)
	// A focused card that left the plane clears the ring: the workbench chooses no other card for it
	// (docs/spec/exposure.md#the-keyboard-follows-the-focus-ring).
	if _, ok := s.findCard(s.focused); !ok && s.focused != "" {
		s.focusCard("")
	}
	return changed, err
}

// firstCard returns the first content card with a tab, which takes the focus of a stored group card and of a layout without the
// focus card of the environment.
func (s *Shell) firstCard() string {
	for _, card := range s.contentCards() {
		data, err := layout.DecodeCardData(card.Data)
		if err != nil || data == nil || len(data.TabList()) == 0 {
			continue
		}
		return card.ID
	}
	return ""
}

// keep writes the plane into the active space and stores the spaces of the project.
func (s *Shell) keep() { s.keepThen(func() {}) }

// keepThen is keep that runs stored after the write is confirmed.
func (s *Shell) keepThen(stored func()) {
	project := s.opened()
	if project == nil || s.plane == nil {
		return
	}
	if err := s.keepPlane(project); err != nil {
		s.fail(err)
		return
	}
	s.storeSpacesThen(project, stored)
}

func (s *Shell) keepPlane(project *projectRecord) error {
	space, err := layout.SpaceIn(&project.Project, project.ActiveSpaceID)
	if err != nil {
		return err
	}
	var kept map[string]json.RawMessage
	if err := json.Unmarshal(space.Layout, &kept); err != nil {
		return err
	}
	state, leader, last := s.planes.Stored()
	if kept["state"], err = json.Marshal(state); err != nil {
		return err
	}
	if kept["leader"], err = json.Marshal(leader); err != nil {
		return err
	}
	if kept["lastCard"], err = json.Marshal(last); err != nil {
		return err
	}
	if kept["named"], err = json.Marshal(s.tabsNamed); err != nil {
		return err
	}
	// No focused card is stored as null (docs/spec/projects.md#persistence).
	var focused *string
	if s.focused != "" {
		focused = &s.focused
	}
	if kept["focusedId"], err = json.Marshal(focused); err != nil {
		return err
	}
	if kept["sidebars"], err = json.Marshal(s.sidebars.Stored()); err != nil {
		return err
	}
	layout.KeepWindowSidebarWidths(s.plane, s.windowSidebars)
	if kept["windowSidebars"], err = json.Marshal(s.windowSidebars); err != nil {
		return err
	}
	// The layers without a home of the space are stored only while it holds one (docs/spec/projects.md#owned-members).
	delete(kept, "layers")
	if len(s.looseLayers) > 0 {
		if kept["layers"], err = json.Marshal(s.looseLayers); err != nil {
			return err
		}
	}
	next, err := json.Marshal(kept)
	if err != nil {
		return err
	}
	for i := range project.Spaces {
		if project.Spaces[i].ID == space.ID && !bytes.Equal(project.Spaces[i].Layout, next) {
			project.Spaces[i].Layout = next
			// The sets page names the cards that chose each set from the stored layouts (cardUses), so a changed layout is an input of it.
			s.settingsInputsChanged()
		}
	}
	return nil
}

func (s *Shell) storeSpaces(project *projectRecord) {
	s.storeSpacesThen(project, func() {})
}

// storeSpacesThen stores the spaces of project and runs stored after the write is confirmed. A refused write shows its error.
func (s *Shell) storeSpacesThen(project *projectRecord, stored func()) {
	s.storeSpacesDone(project, func(err error) {
		if err != nil {
			s.fail(err)
			return
		}
		stored()
	})
}

// storeSpacesDone stores the spaces of project unless they are the spaces that this window stored last, as keep of
// packages/workbench/projects.js does, and runs done after the writes of the store that started before it. A refused write reaches
// done, and the same spaces are written again by the next store.
func (s *Shell) storeSpacesDone(project *projectRecord, done func(error)) {
	patch := spacesPatch(project)
	encoded, err := json.Marshal(patch)
	if err != nil {
		done(err)
		return
	}
	key := string(encoded)
	if key == s.savedLayout {
		s.calls.AfterOrder("workspace", func() { done(nil) })
		return
	}
	s.savedLayout = key
	s.calls.CallInOrder("workspace", "workspace", map[string]any{"kind": "patch", "id": project.ID, "patch": patch}, func(_ any, err error) {
		if err != nil && s.savedLayout == key {
			s.savedLayout = ""
		}
		done(err)
	})
}

// spacesPatch is the patch that stores the spaces of project.
func spacesPatch(project *projectRecord) map[string]any {
	return map[string]any{"spaces": project.Spaces, "activeSpaceId": project.ActiveSpaceID, "named": project.Named}
}

// patch writes members of the stored project id in the order of the changes.
func (s *Shell) patch(id string, members map[string]any) { s.patchThen(id, members, func() {}) }

// patchThen is patch that runs stored after the write is confirmed.
func (s *Shell) patchThen(id string, members map[string]any, stored func()) {
	s.calls.CallInOrder("workspace", "workspace", map[string]any{"kind": "patch", "id": id, "patch": members}, func(_ any, err error) {
		if err != nil {
			s.fail(err)
			return
		}
		stored()
	})
}

// settle stores the plane and asks for a frame after a change of the plane.
func (s *Shell) settle() { s.settleThen(func() {}) }

// settleThen is settle that runs stored after the plane is stored.
func (s *Shell) settleThen(stored func()) {
	s.closePicker()
	if _, err := s.arrangeWindowSidebars(); err != nil {
		s.fail(err)
	}
	s.held = nil
	// A group whose owner went is released before the plane is stored (docs/spec/groups.md#owned-groups).
	s.releaseGroups()
	if s.plane != nil {
		s.text.KeepPressedCard(func(card string) bool {
			_, ok := s.findCard(card)
			return ok
		})
	}
	s.keepThen(stored)
	s.tabsSettled()
	s.options.Invalidate()
}

// leavePlace ends the press on a card of the plane leaving the screen: another space has cards of the same ids, which were not
// pressed (docs/spec/text-size.md#scope).
func (s *Shell) leavePlace() {
	s.text.KeepPressedCard(func(string) bool { return false })
}

// browse shows the project home, as the project button does. The project home shows the common settings (beginSettings), and the address names
// no project to show but the project to return to, so a new start of the workbench, such as the apply of a plugin change, starts at
// the project home with the way back (docs/spec/installation.md#applying-a-change).
func (s *Shell) browse() error {
	// The project home comes to the front; an open settings tab stays open behind it, as a press on a project tab leaves it
	// (docs/spec/settings.md#opening-and-closing).
	s.settingsState.front = false
	s.keep()
	s.leavePlace()
	s.browsing = true
	held := ""
	if project := s.returnable(); project != nil {
		held = project.ID
	}
	s.options.Located("", held)
	s.options.Invalidate()
	return s.beginSettings(s.settings.Common())
}

// removeProjectThen removes the project id, as projects.close does, and tells whether the project was removed: a kept tab of the
// project keeps it.
func (s *Shell) removeProjectThen(id string, done func(removed bool, err error)) {
	operation := s.calls.Caused(s.events.BeginOperation("workbench.project.operation", map[string]any{"action": "remove", "project": id}))
	operation.Call("projectRemoveAsk", id, func(value any, err error) {
		if err != nil {
			done(false, err)
			return
		}
		allowed, err := decode[bool](value)
		if err != nil {
			done(false, err)
			return
		}
		if !allowed {
			done(false, nil)
			return
		}
		if id != s.active {
			s.keep()
		}
		operation.Call("projectRelease", id, func(_ any, err error) {
			if err != nil {
				done(false, err)
				return
			}
			s.calls.CallInOrder("workspace", "workspace", map[string]any{"kind": "remove", "id": id}, func(_ any, err error) {
				if err != nil {
					done(false, err)
					return
				}
				s.dropProject(id)
				done(true, nil)
			})
		})
	})
}

// removalAsked answers the request of the host that another window sends before it removes a project, as answerRemoval of
// packages/workbench/projects.js does: a window that shows the project in its plane asks for each modified tab first, and the
// removal waits for the answer (docs/spec/projects.md#settings).
func (s *Shell) removalAsked(data []any) {
	id, err := eventBody[string]("project-remove-request", data)
	if err != nil {
		s.fail(err)
		return
	}
	answer := func(allowed bool) {
		s.calls.Call("projectRemoveAnswer", map[string]any{"id": id, "allowed": allowed}, func(_ any, err error) { s.failed(err) })
	}
	if id != s.active || s.browsing {
		answer(true)
		return
	}
	s.settleModified(closeAnswers, answer)
}

// dropProject takes the removed project out of the window. The window shows the next project, or the project home without one.
func (s *Shell) dropProject(id string) {
	var tabs []string
	for tab, held := range s.surfaces.held {
		if held.owner == id {
			tabs = append(tabs, tab)
		}
	}
	s.forgetSurfaces(tabs)
	delete(s.windowProjects, id)
	defer s.activity.Sync()
	for i := range s.projects {
		if s.projects[i].ID == id {
			s.projects = append(s.projects[:i:i], s.projects[i+1:]...)
			break
		}
	}
	if s.active == id {
		s.leavePlace()
		s.active, s.browsing, s.fullscreen = "", true, ""
		s.savedLayout = ""
		s.showPlane(nil)
		// The layers without a home belonged to the space of the project that left.
		s.looseLayers = nil
		s.options.Library = ""
		s.options.Located("", "")
		// The project home shows the common settings until another project shows (beginSettings).
		s.failed(s.beginSettings(s.settings.Common()))
		for _, project := range s.projects {
			if s.windowProjects[project.ID] {
				s.activate(project.ID)
				break
			}
		}
	}
	// The views of the project send until the placement without them, so its sessions end after that placement. A placement that
	// failed reported its failure and leaves the views, and the next retain ends their sessions. The command that removed the project
	// waits for the same placement and then for this retain, so it answers after these sessions ended (followCommand).
	s.afterPlacement(func(err error) {
		if err == nil {
			s.retainSessions()
		}
	})
}

// showPlane makes the group tree planes, or none, the layout of the window. A gesture and a layer belong to the plane that they started on, so
// they end here, as settle ends a layer: a question about a tab of a plane that left has nothing to close.
func (s *Shell) showPlane(planes *layout.GroupTree) {
	s.planes, s.plane, s.held, s.dragging = planes, nil, nil, nil
	if planes != nil {
		s.plane = planes.Grid()
	}
	// A stored layout opens with the groups whose owner it does not hold released (docs/spec/groups.md#owned-groups).
	s.releaseGroups()
	s.closePicker()
	// The card notices of the outdated surfaces follow the tabs of the plane that is now shown (docs/spec/persistent-services.md#updates).
	s.reconcileOutdatedNotices()
}

// drawnPlaneShown tells whether the last frame drew the plane of the window. Until the next frame the elements of the last frame
// still take input and a read still finds them, and after a close or a change of space they belong to a plane that left.
func (s *Shell) drawnPlaneShown() bool {
	return s.surfaces.drawnPlane != nil && s.surfaces.drawnPlane == s.plane
}

// activateSpace shows the space id of the project on the screen.
func (s *Shell) activateSpace(id string) error {
	project := s.opened()
	if project == nil {
		return fmt.Errorf("no project is shown")
	}
	if _, err := layout.SpaceIn(&project.Project, id); err != nil {
		return err
	}
	if err := s.keepPlane(project); err != nil {
		return err
	}
	project.ActiveSpaceID = id
	if err := s.loadSpace(project); err != nil {
		return err
	}
	s.storeSpaces(project)
	s.tabsSettled()
	s.options.Invalidate()
	return nil
}

// addSpace adds a space with a new layout and shows it.
func (s *Shell) addSpace() (layout.Space, error) {
	project := s.opened()
	if project == nil {
		return layout.Space{}, fmt.Errorf("no project is shown")
	}
	first, err := s.newLayout()
	if err != nil {
		return layout.Space{}, err
	}
	if err := s.keepPlane(project); err != nil {
		return layout.Space{}, err
	}
	space := layout.AppendSpace(&project.Project, s.newSpaceID(), first)
	if err := s.loadSpace(project); err != nil {
		return layout.Space{}, err
	}
	s.storeSpaces(project)
	s.tabsSettled()
	s.options.Invalidate()
	return space, nil
}

// closeSpace closes the space id. The only space of a project does not close.
func (s *Shell) closeSpace(id string) error {
	project := s.opened()
	if project == nil {
		return fmt.Errorf("no project is shown")
	}
	if err := s.keepPlane(project); err != nil {
		return err
	}
	shown := project.ActiveSpaceID
	removed, err := layout.RemoveSpace(&project.Project, id)
	if err != nil || removed == nil {
		return err
	}
	if project.ActiveSpaceID != shown {
		if err := s.loadSpace(project); err != nil {
			return err
		}
	}
	var dropped []string
	var stored storedLayout
	if err := json.Unmarshal(removed.Layout, &stored); err != nil {
		return fmt.Errorf("space %s: %w", id, err)
	}
	cards, err := stored.State.Cards()
	if err != nil {
		return fmt.Errorf("space %s: %w", id, err)
	}
	drop := func(tab layout.Tab, _ bool) { dropped = append(dropped, tab.ID) }
	eachTab(cards, drop)
	// The close of a space closes its layers without a home with its other tabs (docs/spec/plugins.md#layers).
	eachLooseTab(stored.Layers, drop)
	for surface, held := range s.surfaces.held {
		if held.section != nil && strings.HasPrefix(surface, id+"/") {
			dropped = append(dropped, surface)
		}
	}
	s.storeSpacesThen(project, s.droppedTabs(dropped))
	s.tabsSettled()
	s.options.Invalidate()
	return nil
}

// planeHasTab reports whether the shown plane holds the tab id.
func (s *Shell) planeHasTab(id string) bool {
	return s.cardOfTab(id) != ""
}

// cardOfTab returns the card of the shown plane that holds the tab id.
func (s *Shell) cardOfTab(id string) string {
	if s.plane == nil {
		return ""
	}
	for _, card := range s.contentCards() {
		data, err := layout.DecodeCardData(card.Data)
		if err != nil || data == nil {
			continue
		}
		for _, tab := range data.TabList() {
			if tab.ID == id {
				return card.ID
			}
		}
	}
	return ""
}

// cardRead is the data of a card, kept while the text of the card stays the same.
type cardRead struct {
	text json.RawMessage
	data *layout.CardData
	err  error
}

// readCard returns the data of card for reading. The reads of a text share the data, so that a frame does not decode the cards
// again: a change takes its own copy from DecodeCardData.
func (s *Shell) readCard(card layout.Card) (*layout.CardData, error) {
	read, ok := s.cardReads[card.ID]
	if !ok || !bytes.Equal(read.text, card.Data) {
		data, err := layout.DecodeCardData(card.Data)
		read = cardRead{text: card.Data, data: data, err: err}
		s.cardReads[card.ID] = read
	}
	return read.data, read.err
}

// forgetCardReads lets the reads of the cards that left the layout go.
func (s *Shell) forgetCardReads(cards []layout.Card) {
	if len(s.cardReads) > len(cards) {
		maps.DeleteFunc(s.cardReads, func(id string, _ cardRead) bool {
			return !slices.ContainsFunc(cards, func(card layout.Card) bool { return card.ID == id })
		})
	}
}

// cardData reads the data of the card id.
func (s *Shell) cardData(id string) (*layout.CardData, error) {
	card, ok := s.findCard(id)
	if !ok {
		return nil, fmt.Errorf("no card %s", id)
	}
	if s.isGroup(id) {
		return nil, fmt.Errorf("card %s is a group and holds no tabs", id)
	}
	data, err := layout.DecodeCardData(card.Data)
	if err != nil {
		return nil, fmt.Errorf("card %s: %w", id, err)
	}
	if data == nil {
		return nil, fmt.Errorf("card %s holds no tabs", id)
	}
	return data, nil
}

func (s *Shell) storeCard(id string, data *layout.CardData) error {
	encoded, err := json.Marshal(data)
	if err != nil {
		return err
	}
	if !s.planes.SetData(id, encoded) {
		return fmt.Errorf("no card %s", id)
	}
	return nil
}

// newTabOf returns a new tab of the known plugin, named by its mark and the counter of the project as newTab of plane.js names it. from
// is the source tab, whose reported directory the new tab keeps as its origin, or nil (docs/spec/projects.md#tab-origin). The new tab
// has no agent role, so its member role is null (docs/spec/agent-roles.md#tab-role-state).
func (s *Shell) newTabOf(plugin *LoadedPlugin, from *layout.Tab) (layout.Tab, error) {
	var directory *string
	if from != nil {
		if report := s.surfaces.reports[from.ID]; report != nil {
			directory = optionalText(report.Directory)
		}
	}
	origin, err := json.Marshal(map[string]*string{"directory": directory})
	if err != nil {
		return layout.Tab{}, err
	}
	s.tabsNamed++
	return layout.Tab{ID: s.newTabID(), Plugin: plugin.ID, Title: fmt.Sprintf("탭 %d", s.tabsNamed),
		Rest: map[string]json.RawMessage{"origin": origin, "role": json.RawMessage("null")}}, nil
}

// knownPlugin returns the loaded plugin with a surface, or the refusal of the page.
func (s *Shell) knownPlugin(id string) (*LoadedPlugin, error) {
	if id == "" {
		id = "undefined"
	}
	if plugin := s.loadedPlugin(id); plugin != nil && plugin.Surface {
		return plugin, nil
	}
	return nil, fmt.Errorf("unknown plugin %s", id)
}

// paneCard refuses an id that is no card of the plane or that is a window sidebar.
func (s *Shell) paneCard(id string) error {
	if s.plane == nil {
		return s.requirePlane()
	}
	if _, ok := s.findCard(id); !ok || isPlace(id) {
		return fmt.Errorf("no card %s", id)
	}
	return nil
}

// layoutChangeable refuses a change of the layout while a card covers the plane (docs/spec/example-model.md#card-fullscreen).
func (s *Shell) layoutChangeable(id string) error {
	if s.fullscreen != "" {
		return errors.New(layoutHeld(id, s.fullscreen))
	}
	return nil
}

// layoutHeld is the refusal of a change of the layout of the card id while the card shown is fullscreen
// (docs/spec/example-model.md#card-fullscreen).
func layoutHeld(id, shown string) string {
	return fmt.Sprintf("card %s: the layout does not change while card %s is fullscreen; restore the arrangement first", id, shown)
}

// splitSide tells whether side is a side that a card splits toward.
func splitSide(side string) bool {
	return side == "left" || side == "right" || side == "top" || side == "bottom"
}

// splitCard splits the card id toward side with a new tab of plugin, focuses the new card, and returns the card and its tab. Without
// a plugin the new tab has the plugin of the active tab, as the split tools of the card head ask.
func (s *Shell) splitCard(id, side, plugin string) (map[string]string, error) {
	if err := s.paneCard(id); err != nil {
		return nil, err
	}
	if err := s.layoutChangeable(id); err != nil {
		return nil, err
	}
	known, err := s.knownPlugin(plugin)
	if err != nil {
		return nil, err
	}
	if !splitSide(side) {
		return nil, fmt.Errorf("unknown side %s; use left, right, top or bottom", side)
	}
	return s.splitTab(id, side, known, nil)
}

// splitTab splits the card id toward side into a new card with a new tab of the known plugin with params, nil for none, focuses the
// new card, and returns the card and its tab. A split that the layout refuses names no tab, so it changes nothing.
func (s *Shell) splitTab(id, side string, known *LoadedPlugin, params json.RawMessage) (map[string]string, error) {
	// A split of a group card puts the new card beside it in its parent plane; the group card has no tab to take the origin from.
	var from *layout.Tab
	if !s.isGroup(id) {
		data, err := s.cardData(id)
		if err != nil {
			return nil, err
		}
		from = data.ActiveTab()
	}
	tab, err := s.newTabOf(known, from)
	if err != nil {
		return nil, err
	}
	if params != nil {
		tab.Rest["params"] = params
	}
	encoded, err := json.Marshal(tabData([]layout.Tab{tab}, tab.ID))
	if err != nil {
		return nil, err
	}
	born, err := s.planes.Split(id, side, encoded)
	if err != nil {
		// A refused split changes nothing, so the number of the title of the new tab is not taken.
		s.tabsNamed--
		return nil, err
	}
	s.focusCard(born)
	s.settle()
	return map[string]string{"card": born, "tab": tab.ID}, nil
}

// closeCard closes the card id with its tabs.
func (s *Shell) closeCard(id string) error {
	if err := s.paneCard(id); err != nil {
		return err
	}
	if err := s.layoutChangeable(id); err != nil {
		return err
	}
	// The tabs that the cards draw close with them, and their layers stay without a home (docs/spec/plugins.md#layers).
	var dropped []string
	inside := s.planes.ContentInside(id)
	for _, card := range inside {
		if data, err := s.cardData(card); err == nil && data != nil {
			for _, tab := range data.DrawnTabs() {
				dropped = append(dropped, tab.ID)
			}
		}
	}
	loose := s.looseLayers
	s.keepLayersOf(inside)
	ended, err := s.planes.Close(id)
	if err != nil {
		s.looseLayers = loose
		return err
	}
	delete(s.operated, id)
	// Closing the focused card clears the ring: the workbench chooses no other card for it
	// (docs/spec/exposure.md#the-keyboard-follows-the-focus-ring).
	if slices.Contains(ended, s.focused) {
		s.focusCard("")
	}
	s.settleThen(s.droppedTabs(dropped))
	return nil
}

// addTab adds a new tab of plugin with params to the card id, shows it and focuses the card.
func (s *Shell) addTab(id, plugin string, params json.RawMessage) (string, error) {
	if err := s.layoutChangeable(id); err != nil {
		return "", err
	}
	if s.isGroup(id) {
		return s.addGroupCard(id, plugin, params)
	}
	data, err := s.cardData(id)
	if err != nil {
		return "", err
	}
	known, err := s.knownPlugin(plugin)
	if err != nil {
		return "", err
	}
	checked, err := checkTabParams(known, params)
	if err != nil {
		return "", err
	}
	tab, err := s.newTabOf(known, data.ActiveTab())
	if err != nil {
		return "", err
	}
	if checked != nil {
		tab.Rest["params"] = checked
	}
	data.AppendTab(tab)
	if err := s.storeCard(id, data); err != nil {
		return "", err
	}
	s.focusCard(id)
	s.settle()
	return tab.ID, nil
}

// replaceTabParams replaces the params of the tab id with params, checked as the open of a tab checks them, so core.grid, the stored
// layout and the matching of core.layout.open and of the tab actions read them; null removes them, and equal params change nothing. The
// tab keeps its identifier, its view and the session that it shows (docs/spec/plugins.md#pluginjson).
func (s *Shell) replaceTabParams(id string, params json.RawMessage) error {
	// The tab of a layer without a home is a tab of the space too, which the list of the space holds (docs/spec/plugins.md#layers).
	var data *layout.CardData
	var tab *layout.Tab
	card := s.cardOfTab(id)
	loose := slices.Clone(s.looseLayers)
	if index := s.looseIndex(id); index >= 0 {
		loose[index].Rest = maps.Clone(loose[index].Rest)
		tab = &loose[index]
	} else {
		if card == "" {
			return fmt.Errorf("tab %s is not in the layout of window %s", id, s.options.Name)
		}
		var err error
		if data, err = s.cardData(card); err != nil {
			return err
		}
		index := slices.IndexFunc(data.Tabs, func(tab layout.Tab) bool { return tab.ID == id })
		if index < 0 {
			return fmt.Errorf("tab %s is not in the layout of window %s", id, s.options.Name)
		}
		tab = &data.Tabs[index]
	}
	known, err := s.knownPlugin(tab.Plugin)
	if err != nil {
		return err
	}
	checked, err := checkTabParams(known, params)
	if err != nil {
		return err
	}
	stored, err := jsonValue(tab.Rest["params"])
	if err != nil {
		return fmt.Errorf("the params of tab %s: %w", id, err)
	}
	wanted, err := jsonValue(checked)
	if err != nil {
		return err
	}
	if reflect.DeepEqual(stored, wanted) {
		return nil
	}
	if checked == nil {
		delete(tab.Rest, "params")
	} else {
		if tab.Rest == nil {
			tab.Rest = map[string]json.RawMessage{}
		}
		tab.Rest["params"] = checked
	}
	if data == nil {
		s.looseLayers = loose
	} else if err := s.storeCard(card, data); err != nil {
		return err
	}
	s.settle()
	return nil
}

// checkTabParams returns params of a new tab of plugin, nil without params. They match surface.params of the plugin
// (docs/spec/plugins.md#pluginjson).
func checkTabParams(plugin *LoadedPlugin, params json.RawMessage) (json.RawMessage, error) {
	var value any
	if len(params) > 0 {
		if err := json.Unmarshal(params, &value); err != nil {
			return nil, fmt.Errorf("params of %s: %w", plugin.ID, err)
		}
	}
	if value == nil {
		return nil, nil
	}
	if plugin.Params == nil {
		return nil, fmt.Errorf("plugin %s declares no tab params", plugin.ID)
	}
	matched, err := matchesSchema(plugin.Params, value)
	if err != nil {
		return nil, fmt.Errorf("params of %s: %w", plugin.ID, err)
	}
	if !matched {
		return nil, fmt.Errorf("params do not match %s surface.params", plugin.ID)
	}
	// The first member in code point order that the properties of the declaration do not name is refused, as the parameters of a command
	// are refused (docs/spec/plugins.md#pluginjson).
	// default: a declaration without properties names no parameter.
	declared, _ := plugin.Params.(map[string]any)["properties"].(map[string]any)
	if members, ok := value.(map[string]any); ok {
		for _, key := range slices.Sorted(maps.Keys(members)) {
			if _, named := declared[key]; !named {
				return nil, fmt.Errorf("params do not match %s surface.params: unknown parameter %s", plugin.ID, key)
			}
		}
	}
	return params, nil
}

// selectTab shows the tab id in its card.
func (s *Shell) selectTab(id string) error {
	// The select of the tab of a layer returns it to its home card at its place, and a layer without a home is shown and raised
	// (docs/spec/plugins.md#layers).
	if entry := s.layerOf(id); entry != nil && entry.home == "" {
		return s.showLooseLayer(entry)
	}
	if entry := s.layerOf(id); entry != nil {
		_, err := s.moveLayerTab(entry, layoutMoveParam{Tab: id, Card: entry.home})
		return err
	}
	card := s.cardOfTab(id)
	if card == "" {
		return fmt.Errorf("no tab %s", id)
	}
	data, err := s.cardData(card)
	if err != nil {
		return err
	}
	data.SelectTab(id)
	if err := s.storeCard(card, data); err != nil {
		return err
	}
	s.focusCard(card)
	// Selecting another card restores the arrangement (docs/spec/example-model.md#card-fullscreen).
	if s.fullscreen != card {
		s.fullscreen = ""
	}
	s.settle()
	return nil
}

// closeTab closes the tab id. The last tab of a card closes the card; a card that cannot close stays as an empty card, as closeTab of
// packages/workbench/plane.js does (docs/spec/cli.md#acting-on-a-layout).
func (s *Shell) closeTab(id string) error {
	card := s.cardOfTab(id)
	if card == "" {
		return fmt.Errorf("no tab %s", id)
	}
	data, err := s.cardData(card)
	if err != nil {
		return err
	}
	if len(data.TabList()) == 1 && s.planes.CanClose(card) {
		return s.closeCard(card)
	}
	data.RemoveTab(id)
	data.SettleActiveTab()
	if err := s.storeCard(card, data); err != nil {
		return err
	}
	s.settleThen(s.droppedTabs([]string{id}))
	return nil
}

// sidebarOrder is the order of the window sidebars, the setting sidebarOrder (docs/spec/external-sidebars.md).
func (s *Shell) sidebarOrder() []string {
	order := []string{}
	items, _ := s.settings.Value("sidebarOrder").([]any) // silent: the settings store checks that the value is an order of the sides.
	for _, item := range items {
		side, _ := item.(string) // silent: the settings store checks that the value is an order of the sides.
		order = append(order, side)
	}
	return order
}

// storedFocus reads the stored focusedId of a space layout: absent, a new space, gives the empty card, which focuses the first card;
// null gives nil, no focused card; a string gives that card. Another value is refused.
func storedFocus(raw json.RawMessage) (*string, error) {
	empty := ""
	if len(raw) == 0 {
		return &empty, nil
	}
	if string(raw) == "null" {
		return nil, nil
	}
	var card string
	if err := json.Unmarshal(raw, &card); err != nil {
		return nil, fmt.Errorf("layout stores focusedId %s, which is neither a card nor null", raw)
	}
	return &card, nil
}

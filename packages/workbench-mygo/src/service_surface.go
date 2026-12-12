package workbench

import (
	"encoding/json"
	"fmt"
	"slices"
	"strings"

	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// The service of a plugin (docs/spec/plugins.md#services): a view of the plugin that presents nothing, which the window holds from its
// first screen for each loaded plugin that declares one, as the surface service/<window>/<plugin>. Every placement holds it hidden,
// so the host keeps its view without a frame, and no card, sidebar or memory saver decides anything of it.

// servicePrefix starts the id of every service surface. No space has the id service, so no section surface has the prefix.
const servicePrefix = "service/"

// serviceSurface tells whether a surface id names a service.
func serviceSurface(surface string) bool { return strings.HasPrefix(surface, servicePrefix) }

// serviceID is the surface id of the service of plugin in this window.
func (s *Shell) serviceID(plugin string) string { return servicePrefix + s.options.Name + "/" + plugin }

// serviceErrorPlace is the place of the error display of the service of plugin.
func serviceErrorPlace(plugin string) string { return "service " + plugin }

// presentingCalls are the view calls that present, which a service is refused, beside the calls tab.*.
var presentingCalls = map[string]bool{"surface.menu": true, "runtime.dialog.open": true}

// serviceRefusal is the refusal of a view call that presents, made by a service, and nil for any other call.
func serviceRefusal(command string) error {
	if strings.HasPrefix(command, "tab.") || presentingCalls[command] {
		return fmt.Errorf("view call %s is not served to a service", command)
	}
	return nil
}

// specTabMembers are the members beside surface of the tab calls that a service makes for a spec surface of its plugin
// (docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface).
var specTabMembers = map[string][]string{"tab.state.read": nil, "tab.state.write": {"state"}, "tab.params": {"params"},
	"tab.title": {"title"}, "tab.keep": {"reason", "on"}, "tab.error": {"text"}}

// specFileCalls are the data file calls that a service sends with tab true for a tab file of a spec surface of its plugin when they name it
// (docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface).
var specFileCalls = map[string]bool{"runtime.dataFile.append": true, "runtime.dataFile.read": true, "runtime.dataFile.remove": true}

// specDataCalls are the project data calls that a service sends for the project of a spec surface of its plugin when they name it
// (docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface).
var specDataCalls = map[string]bool{"runtime.data.get": true, "runtime.data.set": true, "runtime.data.replace": true, "runtime.data.on": true}

// isSpecSurface tells whether the window holds surface as the tab of a spec surface of plugin.
func (s *Shell) isSpecSurface(plugin, surface string) bool {
	held := s.surfaces.held[surface]
	if held == nil || held.service || held.section != nil || held.dialog != nil || held.overlay != nil || held.tab.Plugin != plugin {
		return false
	}
	var composition struct {
		Kind string `json:"kind"`
	}
	return json.Unmarshal(held.composition, &composition) == nil && composition.Kind == "spec"
}

// specTabCall returns the call of a service that names a spec surface of its plugin, tab.state.read {surface},
// tab.state.write {surface, state}, tab.params {surface, params}, tab.title {surface, title}, tab.keep {surface, reason, on},
// tab.error {surface, text} or tab.notify {surface, kind, title, text, action, system}, as the call of that surface with the params of a tab view, and
// nil for any other call. A spec surface has no view of its own to call them (docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface).
func (s *Shell) specTabCall(call viewCallEvent) (*viewCallEvent, error) {
	members, known := specTabMembers[call.Command]
	var fields map[string]json.RawMessage
	if !(known || call.Command == "tab.notify" || specDataCalls[call.Command] || specFileCalls[call.Command]) || json.Unmarshal(call.Params, &fields) != nil || fields == nil {
		return nil, nil
	}
	raw, named := fields["surface"]
	if !named {
		return nil, nil
	}
	// A notice of a spec tab takes the notice fields beside surface, which tabNotify checks as it checks those of a view.
	if call.Command == "tab.notify" {
		var surface string
		if json.Unmarshal(raw, &surface) != nil || !s.isSpecSurface(call.Plugin, surface) {
			return nil, fmt.Errorf("ui %s: not a mounted spec surface of %s", strings.Trim(string(raw), `"`), call.Plugin)
		}
		delete(fields, "surface")
		params, err := json.Marshal(fields)
		if err != nil {
			return nil, err
		}
		target := call
		target.Surface, target.Params = surface, params
		return &target, nil
	}
	// A data file call that names a spec surface names a tab file of that surface, so it holds tab true; the files of the plugin belong to
	// no surface.
	if specFileCalls[call.Command] && string(fields["tab"]) != "true" {
		return nil, fmt.Errorf("view call %s takes surface only with tab true", call.Command)
	}
	// A project data call that names a spec surface keeps its other members and reads the project of that surface, and a data file call
	// names the tab file of that surface.
	if specDataCalls[call.Command] || specFileCalls[call.Command] {
		var surface string
		if json.Unmarshal(raw, &surface) != nil || !s.isSpecSurface(call.Plugin, surface) {
			return nil, fmt.Errorf("ui %s: not a mounted spec surface of %s", strings.Trim(string(raw), `"`), call.Plugin)
		}
		delete(fields, "surface")
		params, err := json.Marshal(fields)
		if err != nil {
			return nil, err
		}
		target := call
		target.Surface, target.Params = surface, params
		return &target, nil
	}
	var surface string
	shaped := json.Unmarshal(raw, &surface) == nil && surface != "" && len(fields) == len(members)+1
	for _, member := range members {
		_, has := fields[member]
		shaped = shaped && has
	}
	if !shaped {
		return nil, fmt.Errorf("view call %s takes only %s", call.Command, strings.Join(append([]string{"surface"}, members...), " and "))
	}
	if !s.isSpecSurface(call.Plugin, surface) {
		return nil, fmt.Errorf("ui %s: not a mounted spec surface of %s", surface, call.Plugin)
	}
	target := call
	target.Surface = surface
	switch call.Command {
	case "tab.state.read":
		target.Params = json.RawMessage("null")
	case "tab.state.write":
		target.Params = fields["state"]
	case "tab.params":
		params, err := json.Marshal(map[string]json.RawMessage{"params": fields["params"]})
		if err != nil {
			return nil, err
		}
		target.Params = params
	case "tab.title":
		target.Params = fields["title"]
	case "tab.error":
		target.Params = fields["text"]
	case "tab.keep":
		params, err := json.Marshal(map[string]json.RawMessage{"reason": fields["reason"], "on": fields["on"]})
		if err != nil {
			return nil, err
		}
		target.Params = params
	}
	return &target, nil
}

// followSpecData subscribes the service view to the project data of the spec surface that call names (call.Surface), of its plugin or
// of the dependency that the params name; dataChanged pushes data {key, surface} or data:<plugin> {key, surface} for each change of the
// project of that surface (docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface).
func (s *Shell) followSpecData(call viewCallEvent, unit *installedUnit, view *viewState, answer viewAnswer) error {
	raw, err := onDataPlugin(call)
	if err != nil {
		return err
	}
	event := "data"
	if raw != nil {
		dependency, err := s.dataDependency(call, unit, raw)
		if err != nil {
			return err
		}
		event = "data:" + dependency.ID
	}
	if view.specData == nil {
		view.specData = map[string]map[string]bool{}
	}
	if view.specData[call.Surface] == nil {
		view.specData[call.Surface] = map[string]bool{}
	}
	view.specData[call.Surface][event] = true
	answer(nil, nil)
	return nil
}

// isService tells whether the window holds surface as a service.
func (s *Shell) isService(surface string) bool {
	held := s.surfaces.held[surface]
	return held != nil && held.service
}

// holdServices holds the service of each loaded plugin that declares one, with the start values of the project that the window shows.
// When the window shows another project or holds none any longer, the service is placed with the new start values and then restarted with
// viewReload: a view reads its start values when it is created, and the surface stays, so its owned sessions stay with it.
func (s *Shell) holdServices() {
	if !s.serving {
		return
	}
	var project *projectStart
	if opened := s.opened(); opened != nil {
		project = &projectStart{ID: opened.ID, Root: opened.Root}
	}
	var plugins []string
	for id, unit := range s.units {
		if unit.Service != nil {
			plugins = append(plugins, id)
		}
	}
	slices.Sort(plugins)
	for _, plugin := range plugins {
		id := s.serviceID(plugin)
		held := s.surfaces.held[id]
		if held == nil {
			composition, err := json.Marshal(map[string]string{"kind": "view", "page": s.units[plugin].Service.Page})
			if err != nil {
				s.fail(err)
				return
			}
			s.surfaces.held[id] = &heldSurface{tab: layout.Tab{ID: id, Plugin: plugin}, composition: composition, project: project, service: true}
			s.surfaces.order = append(s.surfaces.order, id)
			continue
		}
		if sameProject(held.project, project) {
			continue
		}
		// A placement line compares the surface by its record, so the new start values are a new record of the same surface.
		moved := *held
		moved.project = project
		s.surfaces.held[id] = &moved
		s.afterPlacement(func(err error) {
			if err != nil || s.surfaces.held[id] != &moved {
				return
			}
			s.reloadService(id, plugin, func(err error) { s.failed(err) })
		})
	}
}

// sameProject tells whether two start projects name the same project.
func sameProject(a, b *projectStart) bool {
	return (a == nil && b == nil) || (a != nil && b != nil && *a == *b)
}

// reloadService restarts the view of the service surface of plugin through the host, which clears its restart stop: the error display
// withdraws the reason of a stop.
func (s *Shell) reloadService(surface, plugin string, done func(err error)) {
	s.calls.CallInOrder("service reload "+surface, "viewReload", map[string]any{"surface": surface}, func(_ any, err error) {
		if err == nil {
			delete(s.surfaces.failed, surface)
			s.errors.Hide(serviceErrorPlace(plugin))
			s.options.Invalidate()
		}
		done(err)
	})
}

// registerServiceReload declares core.service.reload {plugin}: the host restarts the service of the plugin in this window, and the
// command answers {surface} (docs/spec/exposure.md#tab-memory).
func (s *Shell) registerServiceReload() {
	later(s, "core.service.reload", func(value pluginParam, answer func(any, error)) {
		surface := s.serviceID(value.Plugin)
		if !s.isService(surface) {
			answer(nil, fmt.Errorf("plugin %s has no service in this window", value.Plugin))
			return
		}
		s.reloadService(surface, value.Plugin, func(err error) {
			if err != nil {
				answer(nil, err)
				return
			}
			answer(map[string]any{"surface": surface}, nil)
		})
	})
}

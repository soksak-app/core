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

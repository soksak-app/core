package workbench

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"slices"
	"strings"
)

// The requests for the names that surfaces register (docs/spec/exposure.md#relay). The registry of the page holds the declarations
// of the plugins, the surfaces that registered each name and the watches of their statuses, chooses the surface of a request and
// forwards the request to it; this file holds the same steps for a window of the native workbench.

// SurfaceLinks are what the registry asks the window about its surfaces. They run on the main thread.
type SurfaceLinks struct {
	// Plugin returns the id of the plugin of a surface, and an empty string for a surface that the window does not hold. A section
	// surface that a frame left out is not held from that frame on, while its registrations stand until the host ends its view, so
	// the choices that compare the plugin of a surface skip it (docs/spec/plugins.md#sections).
	Plugin func(surface string) string
	// Kind returns the kind of a surface as core.surfaces reports it, `tab`, `section`, `dialog`, `overlay` or `service`, from what
	// the window holds of it and not from the form of its id, and an empty string for a surface that the window does not hold
	// (docs/spec/exposure.md#surface-ids).
	Kind func(surface string) string
	// Preferred returns the order in which the surfaces answer a request that names none (docs/spec/exposure.md#choosing-a-surface).
	Preferred func() []string
	// Unloaded tells whether the memory saver released the tab of a surface.
	Unloaded func(surface string) bool
	// Background tells whether the tab of a surface holds a background session without a mounted surface
	// (docs/spec/plugins.md#background-sessions).
	Background func(surface string) bool
	// Frame returns the origin of a surface in its window, and false when it has no applied frame.
	Frame func(surface string) (x, y float64, ok bool)
	// BehindDialog tells whether an open dialog stands over the document of a surface (docs/spec/exposure.md).
	BehindDialog func(surface string) bool
	// DialogRefusal returns the refusal of a modal of the workbench while the window shows a dialog, and nil when it shows none
	// (docs/spec/plugins.md#dialogs).
	DialogRefusal func() error
	// Forward makes the host call exposureForward and gives answer its reply in a later step.
	Forward func(request map[string]any, answer func(value any, err error))
	// Changed sends the value of a watched status to the host. surface is the surface that the watch names, and nil for none.
	Changed func(name string, surface *string, value any)
	// Failed receives the failure of an observation.
	Failed func(err error)
}

// SurfaceRegistered is the value of the event exposure-registered: an entry that a surface registered, or the end of the surface.
type SurfaceRegistered struct {
	Surface string `json:"surface"`
	Kind    string `json:"kind"`
	Name    string `json:"name"`
	Closed  bool   `json:"closed"`
	// Served is the spec surface on which the service Surface registered the status, which the registry holds on that spec surface
	// (docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface).
	Served string `json:"served,omitempty"`
}

// servedEntry is a status that a service registered on a spec surface: the service and the declaration key.
type servedEntry struct{ service, key string }

// SurfaceChange is a value that a surface sent for a watched status.
type SurfaceChange struct {
	Surface string          `json:"surface"`
	Name    string          `json:"name"`
	Value   json.RawMessage `json:"value"`
	Version int64           `json:"version"`
}

// surfaceWatch is one watch of a status of a surface: the surface that it follows, the surface that the request named, the last
// delivered version, whether a request of the host holds it and the observers of this window that follow it.
type surfaceWatch struct {
	surface   string
	requested *string
	name      string
	version   int64
	external  bool
	local     []*surfaceObserver
}

// surfaceObserver follows a status inside this window. It moves with the registrations: wanted is the surface that it wants, exact
// tells that it follows no other, and surface is the surface that it follows, or nil.
type surfaceObserver struct {
	name   string
	wanted *string
	exact  bool
	// sections is the plugin whose section surface the observer follows while neither the service nor a tab surface registered its
	// status, for a view of another plugin (docs/spec/exposure.md#choosing-a-surface); empty for every other observer.
	sections string
	fn       func(value any)
	placed   bool
	surface  *string
	watch    *surfaceWatch
}

// surfaceTable holds what the registry knows of the plugins and the surfaces of its window.
type surfaceTable struct {
	links SurfaceLinks
	// declared holds the declaration keys of the plugins, and exposes their entries as the plugins wrote them.
	declared map[string]bool
	exposes  map[string][]json.RawMessage
	// owners holds the surfaces that registered each declaration key, in registration order.
	owners map[string][]string
	// watches holds the watches by watchKey, and observers the observers of this window.
	watches   map[string]*surfaceWatch
	observers []*surfaceObserver
	forwards  uint64
	// served holds, for each spec surface, the statuses that a service registered on it.
	served map[string][]servedEntry
}

func newSurfaceTable() surfaceTable {
	return surfaceTable{declared: map[string]bool{}, exposes: map[string][]json.RawMessage{},
		owners: map[string][]string{}, watches: map[string]*surfaceWatch{}, served: map[string][]servedEntry{}}
}

// exposeKinds gives the entry kind of each key of the declaration file.
var exposeKinds = map[string]string{"status": "status", "commands": "command", "element": "element"}

func declarationKey(kind, name string) string { return kind + " " + name }

func ownerOf(name string) string {
	owner := firstPart(name, ".")
	return owner
}

// registeredBySurface tells whether a surface document registers the name: a plugin name or one of the core document entries.
func registeredBySurface(kind, name string) bool {
	return ownerOf(name) != "core" || surfaceNames[name] || (kind == "element" && frameElements[name])
}

// chosenKinds are the kinds of the surfaces that a request without a surface chooses among after the service: the tabs and the tab
// overlays (docs/spec/exposure.md#choosing-a-surface).
var chosenKinds = map[string]bool{"tab": true, "overlay": true}

// kindOf returns the kind of a surface from what the window holds of it, never from the form of its id
// (docs/spec/exposure.md#surface-ids).
func (r *Registry) kindOf(surface string) string { return r.surfaces.links.Kind(surface) }

// sectionOf returns the section surface of the plugin owner that registered the entry first among owners, the surfaces that hold its
// registration in registration order, or "" when none did: a view of another plugin reaches it while no tab surface of owner registered
// the entry. A hidden section counts, as it keeps running while hidden; a section that a drawing or a place left out does not, and
// the plugin link gives it no plugin, as the frame that leaves it out no longer holds it (docs/spec/exposure.md#choosing-a-surface).
func (r *Registry) sectionOf(owners []string, owner string) string {
	for _, candidate := range owners {
		if r.kindOf(candidate) == "section" && r.surfaces.links.Plugin(candidate) == owner {
			return candidate
		}
	}
	return ""
}

// serviceOf returns the service of the plugin owner among owners, the surfaces that hold the registration of an entry, or "" when the
// service did not register it: the service answers a request without a surface for a name of its plugin first
// (docs/spec/exposure.md#choosing-a-surface). The plugin link gives a service that the window no longer holds no plugin.
func (r *Registry) serviceOf(owners []string, owner string) string {
	for _, candidate := range owners {
		if r.kindOf(candidate) == "service" && r.surfaces.links.Plugin(candidate) == owner {
			return candidate
		}
	}
	return ""
}

// Link gives the registry the surfaces of its window.
func (r *Registry) Link(links SurfaceLinks) { r.surfaces.links = links }

// Declare adds the declarations of a plugin. A name of another owner, a name that is declared and a command declaration with
// timeout are refused, and then nothing of exposes is added. A command has no time limit: it ends by its reply or by the end of
// its peer (docs/spec/exposure.md, command timeout).
func (r *Registry) Declare(owner string, exposes Exposes) error {
	type entry struct {
		key, kind, name string
		raw             json.RawMessage
	}
	var read []entry
	seen := map[string]bool{}
	for _, list := range []struct {
		key     string
		entries []json.RawMessage
	}{{"status", exposes.Status}, {"commands", exposes.Commands}, {"element", exposes.Element}} {
		kind := exposeKinds[list.key]
		for _, raw := range list.entries {
			fields, err := exposureFields(raw)
			if err != nil {
				return fmt.Errorf("%s declaration of %s: %w", kind, owner, err)
			}
			name, _ := fields["name"].(string) // silent: an absent name is refused below as an empty one.
			if name == "" {
				return fmt.Errorf("%s declaration of %s has no name", kind, owner)
			}
			key := declarationKey(kind, name)
			if r.surfaces.declared[key] || seen[key] {
				return fmt.Errorf("%s is declared twice", key)
			}
			if ownerOf(name) != owner {
				return fmt.Errorf("%s does not belong to %s", key, owner)
			}
			seen[key] = true
			if _, present := fields["timeout"]; present && kind == "command" {
				return fmt.Errorf("%s exposes %s: timeout is not a member of a command declaration", owner, name)
			}
			read = append(read, entry{key: key, kind: list.key, name: name, raw: raw})
		}
	}
	r.mu.Lock()
	defer r.mu.Unlock()
	for _, each := range read {
		r.surfaces.declared[each.key] = true
		r.surfaces.exposes[each.kind] = append(r.surfaces.exposes[each.kind], each.raw)
	}
	return nil
}

// exposureFields decodes one declaration and keeps its numbers as written.
func exposureFields(raw json.RawMessage) (map[string]any, error) {
	fields := map[string]any{}
	decoder := json.NewDecoder(bytes.NewReader(raw))
	decoder.UseNumber()
	if err := decoder.Decode(&fields); err != nil {
		return nil, err
	}
	return fields, nil
}

// isDeclared tells whether the core or a plugin declares the name of kind. Core registers the elements of a mounted spec surface itself
// from the expose names of its drawn tree, so such a name is a declared element (docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface).
func (r *Registry) isDeclared(kind, name string) bool {
	core := map[string]map[string]bool{"status": r.declared.Statuses, "command": r.declared.Commands, "element": r.declared.Elements}[kind]
	if core[name] || r.surfaces.declared[declarationKey(kind, name)] {
		return true
	}
	return kind == "element" && r.specDeclares != nil && r.specDeclares(name)
}

// Registered applies a registration or the end of a surface. A registration that does not match the declaration is not applied and
// is an error. A surface that the window no longer holds registers nothing, and its end follows.
func (r *Registry) Registered(event SurfaceRegistered) error {
	if err := r.applyRegistration(event); err != nil {
		return err
	}
	r.mu.Lock()
	observers := slices.Clone(r.surfaces.observers)
	r.mu.Unlock()
	for _, observer := range observers {
		r.reattach(observer)
	}
	return nil
}

func (r *Registry) applyRegistration(event SurfaceRegistered) error {
	r.mu.Lock()
	defer r.mu.Unlock()
	table := &r.surfaces
	if event.Closed {
		for key, owners := range table.owners {
			table.owners[key] = slices.DeleteFunc(owners, func(surface string) bool { return surface == event.Surface })
		}
		for key, watched := range table.watches {
			if watched.surface == event.Surface {
				delete(table.watches, key)
			}
		}
		// The statuses that a service registered on spec surfaces end with the service.
		for spec, entries := range table.served {
			for _, entry := range entries {
				if entry.service != event.Surface && spec != event.Surface {
					continue
				}
				table.owners[entry.key] = slices.DeleteFunc(table.owners[entry.key], func(surface string) bool { return surface == spec })
				for key, watched := range table.watches {
					if watched.surface == spec && declarationKey("status", watched.name) == entry.key {
						delete(table.watches, key)
					}
				}
			}
			if kept := slices.DeleteFunc(entries, func(entry servedEntry) bool {
				return entry.service == event.Surface || spec == event.Surface
			}); len(kept) > 0 {
				table.served[spec] = kept
			} else {
				delete(table.served, spec)
			}
		}
		return nil
	}
	if event.Served != "" && (event.Kind != "status" || table.links.Kind(event.Surface) != "service") {
		return fmt.Errorf("only a service registers a status on a served surface")
	}
	// The elements of the layer frame of a view are registered by core, through RegisteredCore (core.exposure.register).
	if event.Kind == "element" && layerFrameElements[event.Name] {
		return fmt.Errorf("core element %s must be registered by core", event.Name)
	}
	if !r.isDeclared(event.Kind, event.Name) || !registeredBySurface(event.Kind, event.Name) {
		return fmt.Errorf("surface %s registered undeclared %s %s", event.Surface, event.Kind, event.Name)
	}
	plugin := table.links.Plugin(event.Surface)
	if plugin == "" {
		return nil
	}
	if owner := ownerOf(event.Name); owner != "core" && owner != plugin {
		return fmt.Errorf("surface %s of plugin %s cannot register %s", event.Surface, plugin, event.Name)
	}
	key := declarationKey(event.Kind, event.Name)
	owner := event.Surface
	if event.Served != "" {
		if table.links.Plugin(event.Served) != plugin {
			return fmt.Errorf("view call registered status %s surface %s is not a spec surface of %s", event.Name, event.Served, plugin)
		}
		owner = event.Served
		entry := servedEntry{service: event.Surface, key: key}
		if !slices.Contains(table.served[owner], entry) {
			table.served[owner] = append(table.served[owner], entry)
		}
	}
	owners := slices.DeleteFunc(table.owners[key], func(surface string) bool { return surface == owner })
	table.owners[key] = append(owners, owner)
	return nil
}

// RegisteredCore records an element of the layer frame of a view, an element of the core declaration that core draws in the document
// of the view, under the surface of that view (core.exposure.register, docs/spec/exposure.md#surface-documents). Any other name is
// refused, so a surface reaches no other core entry this way.
func (r *Registry) RegisteredCore(surface, kind, name string) error {
	if surface == "" {
		return fmt.Errorf("a core registration names its surface")
	}
	if kind != "element" || !layerFrameElements[name] {
		return fmt.Errorf("core does not register %s %s for a surface", kind, name)
	}
	r.mu.Lock()
	if !r.declared.Elements[name] {
		r.mu.Unlock()
		return fmt.Errorf("core registered undeclared %s %s", kind, name)
	}
	key := declarationKey(kind, name)
	owners := slices.DeleteFunc(r.surfaces.owners[key], func(owner string) bool { return owner == surface })
	r.surfaces.owners[key] = append(owners, surface)
	observers := slices.Clone(r.surfaces.observers)
	r.mu.Unlock()
	for _, observer := range observers {
		r.reattach(observer)
	}
	return nil
}

// EntriesOf returns the entries that the surface registered, as "<kind> <name>" in sorted order.
func (r *Registry) EntriesOf(surface string) []string {
	r.mu.Lock()
	defer r.mu.Unlock()
	entries := []string{}
	for key, owners := range r.surfaces.owners {
		if slices.Contains(owners, surface) {
			entries = append(entries, key)
		}
	}
	slices.Sort(entries)
	return entries
}

// ViewEntriesOf returns the entries of surface that its own view registered, in sorted order: the entries of EntriesOf without the
// statuses that a service registered there with served. A spec surface has no view, so a window snapshot asks no document of a
// surface without such entries (docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface).
func (r *Registry) ViewEntriesOf(surface string) []string {
	entries := r.EntriesOf(surface)
	r.mu.Lock()
	defer r.mu.Unlock()
	return slices.DeleteFunc(entries, func(key string) bool {
		return slices.ContainsFunc(r.surfaces.served[surface], func(entry servedEntry) bool { return entry.key == key })
	})
}

// ownersOf returns the surfaces that registered the entry, in registration order.
func (r *Registry) ownersOf(kind, name string) []string {
	r.mu.Lock()
	defer r.mu.Unlock()
	return slices.Clone(r.surfaces.owners[declarationKey(kind, name)])
}

// pick returns the surface that receives a request among the surfaces that registered the entry: the surface that the request
// names, the service of the owner of the entry, the first preferred surface, or the surface registered last. A section answers only a
// request that names it.
func (r *Registry) pick(kind, name string, requested json.RawMessage) (string, error) {
	owners := r.ownersOf(kind, name)
	links := r.surfaces.links
	if requested != nil {
		var surface *string
		if json.Unmarshal(requested, &surface) != nil || surface == nil {
			return "", Refuse(InvalidParams, "surface must be a string")
		}
		if slices.Contains(owners, *surface) {
			return *surface, nil
		}
		if links.Unloaded(*surface) {
			return "", Refuse(Unregistered, "tab %s is unloaded", *surface)
		}
		// A tab that holds a background session has no mounted surface, so nothing of its plugin answers until the tab is shown.
		if links.Background != nil && links.Background(*surface) {
			return "", Refuse(Unregistered, "tab %s holds a background session and has no mounted surface: show the tab to use %s %s", *surface, kind, name)
		}
		return "", Refuse(Unregistered, "surface %s has not registered %s %s", *surface, kind, name)
	}
	if service := r.serviceOf(owners, ownerOf(name)); service != "" {
		return service, nil
	}
	// The kind of a surface comes from what the window holds of it, never from the form of its id (F2060).
	choices := slices.DeleteFunc(slices.Clone(owners), func(surface string) bool { return !chosenKinds[r.kindOf(surface)] })
	if len(choices) == 0 {
		return "", Refuse(Unregistered, "%s %s is not registered", kind, name)
	}
	for _, surface := range links.Preferred() {
		if slices.Contains(choices, surface) {
			return surface, nil
		}
	}
	return choices[len(choices)-1], nil
}

// watchKey is the key of one watch. A watch that names a surface and a watch that does not are different.
func watchKey(name string, requested json.RawMessage) string {
	return name + " " + string(requested)
}

// replySurface answers a request for a name that a surface registers, and tells whether the request is one. origin is the request
// of the host that the forwards serve, 0 for none.
func (r *Registry) replySurface(origin uint64, method string, params json.RawMessage, answer func(result any, err error)) bool {
	kind, known := methodKinds[method]
	if !known {
		return false
	}
	var fields map[string]json.RawMessage
	var name *string
	if json.Unmarshal(params, &fields) != nil || json.Unmarshal(fields["name"], &name) != nil || name == nil {
		return false
	}
	if !r.isDeclared(kind, *name) || !registeredBySurface(kind, *name) {
		return false
	}
	// Core draws the elements of a mounted spec surface and answers their requests itself, as no surface registers them.
	if kind == "element" && r.specDeclares != nil && r.specDeclares(*name) {
		return false
	}
	requested := fields["surface"]
	key := watchKey(*name, requested)
	r.mu.Lock()
	current := r.surfaces.watches[key]
	observed := current != nil && len(current.local) > 0
	switch {
	case method == "status.unwatch" && observed:
		current.external = false
	case method == "status.unwatch":
		delete(r.surfaces.watches, key)
	case method == "status.watch" && current != nil:
		current.external = true
	}
	r.mu.Unlock()
	switch {
	case method == "status.unwatch" && current != nil && !observed:
		r.release(origin, current, answer)
		return true
	case method == "status.unwatch", method == "status.watch" && current != nil:
		answer(nil, nil)
		return true
	}
	surface, err := r.pick(kind, *name, requested)
	if err != nil {
		answer(nil, err)
		return true
	}
	if method == "element.act" && r.surfaces.links.BehindDialog(surface) {
		answer(nil, inertRefusal(*name))
		return true
	}
	if method != "status.watch" {
		r.forward(origin, surface, method, params, answer)
		return true
	}
	// The watch exists before the surface answers, because the surface sends the current value as it starts the watch.
	watched := &surfaceWatch{surface: surface, name: *name, external: true}
	if requested != nil {
		watched.requested = &surface
	}
	r.mu.Lock()
	r.surfaces.watches[key] = watched
	r.mu.Unlock()
	r.forward(origin, surface, method, nameOnly(*name), func(result any, err error) {
		if err != nil {
			r.mu.Lock()
			if r.surfaces.watches[key] == watched {
				delete(r.surfaces.watches, key)
			}
			r.mu.Unlock()
		}
		answer(result, err)
	})
	return true
}

// nameOnly returns the params of a status request.
func nameOnly(name string) json.RawMessage {
	encoded, err := json.Marshal(map[string]string{"name": name})
	if err != nil {
		panic(err) // A map of strings has a JSON form.
	}
	return encoded
}

// release ends the watch of the surface when no other watch follows the same surface. origin is the request that the forward serves,
// 0 for none.
func (r *Registry) release(origin uint64, watched *surfaceWatch, answer func(result any, err error)) {
	r.mu.Lock()
	shared := false
	for _, other := range r.surfaces.watches {
		shared = shared || other.surface == watched.surface && other.name == watched.name
	}
	r.mu.Unlock()
	if shared {
		answer(nil, nil)
		return
	}
	r.forward(origin, watched.surface, "status.unwatch", nameOnly(watched.name), answer)
}

// forward sends a request to a surface. It has no time limit: the reply of the surface ends it, or the end of the request origin
// of the host that it serves; origin 0 names none, for a forward that the workbench starts itself.
func (r *Registry) forward(origin uint64, surface, method string, params json.RawMessage, answer func(result any, err error)) {
	r.mu.Lock()
	r.surfaces.forwards++
	request := map[string]any{"id": r.surfaces.forwards, "surface": surface, "method": method, "params": params}
	// A status of a spec surface is answered by the service that registered it there, which reads the spec surface from served.
	if service := r.servingService(surface, method, params); service != "" {
		request["surface"], request["served"] = service, surface
	}
	r.mu.Unlock()
	if origin != 0 {
		request["origin"] = origin
	}
	r.surfaces.links.Forward(request, func(value any, err error) {
		if err != nil {
			answer(nil, err)
			return
		}
		reply, err := decode[struct {
			Result json.RawMessage `json:"result"`
			Error  *Refusal        `json:"error"`
		}](value)
		if err != nil {
			answer(nil, fmt.Errorf("forward to surface %s: %w", surface, err))
			return
		}
		if reply.Error != nil {
			answer(nil, reply.Error)
			return
		}
		if method == "element.rect" && len(reply.Result) > 0 && string(reply.Result) != "null" {
			answer(r.placedRect(surface, reply.Result))
			return
		}
		if len(reply.Result) == 0 {
			answer(nil, nil)
			return
		}
		answer(reply.Result, nil)
	})
}

// servingService returns the service that registered on the spec surface the status of a status request, and an empty string for
// any other request. The caller holds the lock.
func (r *Registry) servingService(surface, method string, params json.RawMessage) string {
	if !strings.HasPrefix(method, "status.") {
		return ""
	}
	var named struct {
		Name string `json:"name"`
	}
	if json.Unmarshal(params, &named) != nil { // silent: a request without a name has no served status and goes to the surface.
		return ""
	}
	for _, entry := range r.surfaces.served[surface] {
		if entry.key == declarationKey("status", named.Name) {
			return entry.service
		}
	}
	return ""
}

// placedRect moves the rectangle of an element of a view from its document into the window. The zoom of a view page is 1.
func (r *Registry) placedRect(surface string, local json.RawMessage) (any, error) {
	x, y, ok := r.surfaces.links.Frame(surface)
	if !ok {
		return nil, Refuse(Failed, "surface %s has no valid applied frame", surface)
	}
	var rect map[string]any
	if err := json.Unmarshal(local, &rect); err != nil {
		return nil, fmt.Errorf("rectangle of surface %s: %w", surface, err)
	}
	left, okLeft := rect["x"].(float64)
	top, okTop := rect["y"].(float64)
	if !okLeft || !okTop {
		return nil, Refuse(Failed, "surface %s has no valid rectangle", surface)
	}
	rect["x"], rect["y"], rect["document"] = left+x, top+y, map[string]any{"x": 0, "y": 0}
	return rect, nil
}

// Deliver gives a value that a surface sent for a watched status to every watch of that surface and name whose last version is
// older. The host may reorder the calls that carry the values, so an older version is not delivered after a newer one.
func (r *Registry) Deliver(change SurfaceChange) {
	r.mu.Lock()
	var following []*surfaceWatch
	for _, watched := range r.surfaces.watches {
		if watched.surface == change.Surface && watched.name == change.Name && change.Version > watched.version {
			watched.version = change.Version
			following = append(following, watched)
		}
	}
	r.mu.Unlock()
	for _, watched := range following {
		if watched.external {
			r.surfaces.links.Changed(change.Name, watched.requested, change.Value)
		}
		for _, observer := range watched.local {
			observer.fn(change.Value)
		}
	}
}

// Observe follows a status that surfaces register: fn receives its value and each change, and nil when no surface holds it. wanted
// is the surface to follow, and nil for the preferred one; exact follows no other surface than wanted. The returned function ends it.
func (r *Registry) Observe(name string, wanted *string, exact bool, fn func(value any)) (stop func()) {
	return r.observe(name, wanted, exact, fn).stop
}

// ObserveOther follows the status name without a surface for a view of another plugin than owner, the owner of the name: it follows
// the surface that Observe chooses, and a section surface of owner while neither the service nor a tab surface registered the status
// (docs/spec/exposure.md#choosing-a-surface).
func (r *Registry) ObserveOther(name, owner string, fn func(value any)) (stop func()) {
	observer := &surfaceObserver{name: name, sections: owner, fn: fn}
	return r.start(observer).stop
}

// ObserveSurface follows the status name of surface alone, as Observe does with exact. stop ends the observation and releases the
// watch of the surface when no other observer or request holds it. leave ends the observation and keeps that watch, which the close of
// the surface ends (Registered): an observer of a tab that the layouts dropped leaves, because the surface of that tab closes and a
// release would be a request to a surface that the host removes.
func (r *Registry) ObserveSurface(name, surface string, fn func(value any)) (stop, leave func()) {
	ends := r.observe(name, &surface, true, fn)
	return ends.stop, ends.leave
}

// observationEnds are the two ends of an observation (ObserveSurface).
type observationEnds struct{ stop, leave func() }

func (r *Registry) observe(name string, wanted *string, exact bool, fn func(value any)) observationEnds {
	return r.start(&surfaceObserver{name: name, wanted: wanted, exact: exact, fn: fn})
}

// start adds the observer, places it and returns its two ends.
func (r *Registry) start(observer *surfaceObserver) observationEnds {
	r.mu.Lock()
	r.surfaces.observers = append(r.surfaces.observers, observer)
	r.mu.Unlock()
	r.reattach(observer)
	end := func(release bool) func() {
		return func() {
			r.mu.Lock()
			r.surfaces.observers = slices.DeleteFunc(r.surfaces.observers, func(other *surfaceObserver) bool { return other == observer })
			r.mu.Unlock()
			r.detachThen(observer, release)
		}
	}
	return observationEnds{stop: end(true), leave: end(false)}
}

// target returns the surface that an observer follows among the surfaces that registered its status: the surface that it wants, the
// service of the owner of the status, then a tab surface. A surface that the window no longer holds, a closed tab or a section that
// a frame left out, keeps its registrations until the host ends its view, and the plugin link gives it no plugin, so the choice skips
// it: a registration change in that time chooses again (docs/spec/exposure.md#choosing-a-surface).
func (r *Registry) target(observer *surfaceObserver) *string {
	owners := r.ownersOf("status", observer.name)
	held := func(surface string) bool { return r.surfaces.links.Plugin(surface) != "" }
	if observer.wanted != nil && slices.Contains(owners, *observer.wanted) {
		if !held(*observer.wanted) {
			return nil
		}
		return observer.wanted
	}
	if observer.exact {
		return nil
	}
	if service := r.serviceOf(owners, ownerOf(observer.name)); service != "" {
		return &service
	}
	choices := slices.DeleteFunc(slices.Clone(owners), func(surface string) bool { return !chosenKinds[r.kindOf(surface)] || !held(surface) })
	if len(choices) == 0 {
		if section := r.sectionOf(owners, observer.sections); observer.sections != "" && section != "" {
			return &section
		}
		return nil
	}
	for _, surface := range r.surfaces.links.Preferred() {
		if slices.Contains(choices, surface) {
			return &surface
		}
	}
	return &choices[len(choices)-1]
}

// observeKey is the key of the watch of an observer, which is the key of a request that names the same surface.
func observeKey(name, surface string) string {
	return watchKey(name, nameText(surface))
}

// nameText is the JSON of a surface id.
func nameText(surface string) json.RawMessage {
	encoded, err := json.Marshal(surface)
	if err != nil {
		panic(err) // A string has a JSON form.
	}
	return encoded
}

// observeFailed reports the failure of an observation with its name and its surface. A surface that ended is no failure: its end
// decides the observer again.
func (r *Registry) observeFailed(name, surface string, err error) {
	var refusal *Refusal
	if errors.As(err, &refusal) && refusal.Code == Gone {
		return
	}
	r.surfaces.links.Failed(fmt.Errorf("%s on %s: %w", name, surface, err))
}

// reattach decides again which surface an observer follows. When the surface changes, the watch moves.
func (r *Registry) reattach(observer *surfaceObserver) {
	surface := r.target(observer)
	r.mu.Lock()
	live := surface != nil && observer.watch != nil && r.surfaces.watches[observeKey(observer.name, *surface)] == observer.watch
	r.mu.Unlock()
	same := observer.placed && (surface == nil) == (observer.surface == nil) && (surface == nil || *surface == *observer.surface)
	if same && (surface == nil || live) {
		return
	}
	r.detach(observer)
	observer.placed, observer.surface = true, surface
	if surface == nil {
		observer.fn(nil)
		return
	}
	id, name, key := *surface, observer.name, observeKey(observer.name, *surface)
	r.mu.Lock()
	watched := r.surfaces.watches[key]
	if watched != nil {
		watched.local = append(watched.local, observer)
		observer.watch = watched
		r.mu.Unlock()
		r.forward(0, id, "status.get", nameOnly(name), func(value any, err error) {
			switch {
			case err != nil:
				r.observeFailed(name, id, err)
			case observer.watch == watched:
				observer.fn(value)
			}
		})
		return
	}
	watched = &surfaceWatch{surface: id, requested: &id, name: name, local: []*surfaceObserver{observer}}
	r.surfaces.watches[key] = watched
	observer.watch = watched
	r.mu.Unlock()
	r.forward(0, id, "status.watch", nameOnly(name), func(_ any, err error) {
		if err == nil {
			return
		}
		r.mu.Lock()
		if r.surfaces.watches[key] == watched {
			delete(r.surfaces.watches, key)
		}
		r.mu.Unlock()
		r.observeFailed(name, id, err)
	})
}

// detach ends the watch of an observer. When no other observer or request holds the watch, the watch of the surface ends too.
func (r *Registry) detach(observer *surfaceObserver) { r.detachThen(observer, true) }

// detachThen ends the watch of an observer as detach does, and keeps the watch of the surface without observers when release is false,
// for the close of the surface to end it.
func (r *Registry) detachThen(observer *surfaceObserver, release bool) {
	watched := observer.watch
	observer.watch = nil
	if watched == nil {
		return
	}
	r.mu.Lock()
	watched.local = slices.DeleteFunc(watched.local, func(other *surfaceObserver) bool { return other == observer })
	key := observeKey(observer.name, watched.surface)
	ended := release && len(watched.local) == 0 && !watched.external && r.surfaces.watches[key] == watched
	if ended {
		delete(r.surfaces.watches, key)
	}
	r.mu.Unlock()
	if ended {
		r.release(0, watched, func(_ any, err error) {
			if err != nil {
				r.observeFailed(watched.name, watched.surface, err)
			}
		})
	}
}

// commandRequest is the request command.run of a run for its caller. A surface and the cids of the cause are members only when given.
func commandRequest(name string, params json.RawMessage, surface string, cids, caller json.RawMessage) (json.RawMessage, error) {
	if len(params) == 0 || string(params) == "null" {
		params = json.RawMessage(`{}`)
	}
	request := map[string]any{"name": name, "params": params, "caller": caller}
	if surface != "" {
		request["surface"] = surface
	}
	if len(cids) > 0 {
		request["cids"] = cids
	}
	return json.Marshal(request)
}

// RunOn runs the command name on surface and gives answer its result in a later step. It is the path of a control of the workbench
// that belongs to a surface, as an item of its context menu, so core is its caller.
func (r *Registry) RunOn(name string, params json.RawMessage, surface string, answer func(result any, err error)) {
	request, err := commandRequest(name, params, surface, nil, coreCaller)
	if err != nil {
		answer(nil, err)
		return
	}
	r.Reply("command.run", request, nil, answer)
}

// RunOwned runs a command that a surface of the plugin owner registered: on surface when the caller names one, otherwise on caller,
// the surface of the calling view, when it registered the command, otherwise on the service of the owner when it registered the
// command, otherwise on the preferred tab surface of the owner (docs/spec/native-surfaces.md#view-surfaces, view calls,
// docs/spec/exposure.md#choosing-a-surface). An empty surface or caller names none. from is the caller of the command
// (docs/spec/exposure.md#the-caller-of-a-command): the surface of the view that made the call, or core for a press of the workbench.
func (r *Registry) RunOwned(name string, params, cids json.RawMessage, owner, surface, caller string, from json.RawMessage, answer func(result any, err error)) {
	owners := r.ownersOf("command", name)
	links := r.surfaces.links
	held := func(candidate string) bool {
		return slices.Contains(owners, candidate) && links.Plugin(candidate) == owner
	}
	chosen := ""
	switch {
	case surface != "" && !held(surface):
		answer(nil, Refuse(Unregistered, "surface %s has not registered command %s", surface, name))
		return
	case surface != "":
		chosen = surface
	case caller != "" && held(caller):
		chosen = caller
	case r.serviceOf(owners, owner) != "":
		chosen = r.serviceOf(owners, owner)
	default:
		choices := slices.DeleteFunc(slices.Clone(owners), func(candidate string) bool { return !chosenKinds[r.kindOf(candidate)] || !held(candidate) })
		for _, candidate := range links.Preferred() {
			if slices.Contains(choices, candidate) {
				chosen = candidate
				break
			}
		}
		if chosen == "" && len(choices) > 0 {
			chosen = choices[len(choices)-1]
		}
		// A view of another plugin, a dependent or a plugin whose category setting names owner, reaches a section surface of owner when
		// neither the service nor a tab surface of owner registered the command (docs/spec/exposure.md#choosing-a-surface).
		if chosen == "" && caller != "" && links.Plugin(caller) != owner {
			chosen = r.sectionOf(owners, owner)
		}
		if chosen == "" {
			answer(nil, Refuse(Unregistered, "owner %s has not registered command %s", owner, name))
			return
		}
	}
	request, err := commandRequest(name, params, chosen, cids, from)
	if err != nil {
		answer(nil, err)
		return
	}
	r.Reply("command.run", request, nil, answer)
}

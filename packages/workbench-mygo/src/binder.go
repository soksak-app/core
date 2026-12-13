package workbench

import (
	"encoding/json"
	"fmt"
	"strings"

	"github.com/egoist/mygo/ui"
)

// Exposed is the key of an element that the binder made: its element name and its command. Item tells the elements of one name
// apart, as the tabs of a card, so each keeps its own state among its siblings.
type Exposed struct {
	Name, Command, Item string
}

// Binder connects each interactive element of the workbench to a declared command and gives it its element name when it creates
// the element (docs/spec/hosts.md#workbench).
type Binder struct {
	registry *Registry
	failed   func(command string, err error)
	// pointer takes the clicks of the elements, and focus holds the elements that a command can focus, when the binder belongs to a window.
	pointer *PointerSequence
	focus   *Focus
	// spec routes the elements of the spec surfaces of the window: their presses run through the surface, which keeps the drawn
	// revision and runs nothing while it is inert (docs/spec/plugin-ui.md#events-of-the-tree).
	spec specRoute
}

// NewBinder returns the binder of registry. failed receives each command of an element that fails.
func NewBinder(registry *Registry, failed func(command string, err error)) *Binder {
	return &Binder{registry: registry, failed: failed}
}

// Attach gives the binder the pointer sequence and the focus of its window.
func (b *Binder) Attach(pointer *PointerSequence, focus *Focus) { b.pointer, b.focus = pointer, focus }

// Route gives the binder the spec surfaces of its window.
func (b *Binder) Route(spec specRoute) { b.spec = spec }

// specElement reports whether name is an element of a spec surface of the window.
func (b *Binder) specElement(name string) bool { return b.spec != nil && b.spec.specDeclares(name) }

// drawing is the spec surface or the region whose tree the window draws now, "" outside of one. An element keeps it, so that its press
// runs on the surface that drew it when two surfaces declare its name.
func (b *Binder) drawing() string {
	if b.spec == nil {
		return ""
	}
	return b.spec.specDrawing()
}

// specPress runs the event of the element name in the row item that the surface from drew, and tells whether a surface holds it.
func (b *Binder) specPress(from, name, item string, params any) bool {
	return (from != "" || b.specElement(name)) && b.spec.specPress(from, name, item, params)
}

// specInvalidName reports whether name belongs to a spec surface but is not declared by it.
func (b *Binder) specInvalidName(name string) bool { return b.spec != nil && b.spec.specInvalidName(name) }

// Watched gives the presses in element, a root of the workbench or an overlay, to the pointer sequence of the window.
func (b *Binder) Watched(element ui.Element) ui.Element {
	if b.pointer == nil {
		return element
	}
	return b.pointer.Watch(element)
}

// Bound gives a widget of the element name name to the keyboard focus of the window, which reaches it by that name.
func (b *Binder) Bound(element ui.Element, name string) ui.Element {
	if b.focus == nil {
		return element
	}
	return b.focus.Bind(element, name)
}

// Press creates a button without a look that runs command with params, and gives it the element name name. item tells it from
// the elements of the same name. Add its look and its children to the element that it returns. An empty command binds none: the
// press reaches the pointer sequence and runs nothing (F1987-7.121).
func (b *Binder) Press(c *ui.Context, name, command, item string, params any) ui.Element {
	from := b.drawing()
	return b.Bound(pressElement(b.next(c, name, command, item, params)).OnClick(func() {
		if b.pointer != nil {
			b.pointer.Click(name)
		}
		if b.specPress(from, name, item, params) {
			return
		}
		if command != "" {
			if read, ok := params.(func() map[string]any); ok {
				b.run(command, read())
			} else {
				b.run(command, params)
			}
		}
	}), name)
}

// PressWith is Press with the parameters that params returns at the press, so a button sends what the page holds at that moment.
func (b *Binder) PressWith(c *ui.Context, name, command, item string, params func() map[string]any) ui.Element {
	from := b.drawing()
	return b.Bound(pressElement(b.next(c, name, command, item, nil)).OnClick(func() {
		if b.pointer != nil {
			b.pointer.Click(name)
		}
		if b.specPress(from, name, item, params()) {
			return
		}
		b.run(command, params())
	}), name)
}

// PressOn creates a button without a look that runs the plugin command command with no parameter on surface, and gives it the element
// name name, as a section action does (docs/spec/plugins.md#sections). A failure goes to the binder.
func (b *Binder) PressOn(c *ui.Context, name, command, item, surface string) ui.Element {
	if !b.registry.declared.Elements[name] {
		panic(fmt.Sprintf("element name %s is not declared", name))
	}
	return b.Bound(pressElement(c.Key(Exposed{Name: name, Command: command, Item: item})).OnClick(func() {
		if b.pointer != nil {
			b.pointer.Click(name)
		}
		b.registry.RunOn(command, json.RawMessage(`{}`), surface, func(_ any, err error) {
			if err != nil {
				b.fail(command, err)
			}
		})
	}), name)
}

// Absent creates an element that the window holds but does not show, as the page holds an element under display:none. It keeps the
// index of its name and takes the press of a request, and it has no size, so neither the pointer nor the keyboard stops at it.
func (b *Binder) Absent(c *ui.Context, name, command, item string, params any) ui.Element {
	if b.focus != nil {
		b.focus.Hold(name)
	}
	return b.drawAbsent(c, name, command, item, params)
}

// Control gives the next widget of c its element name and command, for a widget that takes its input as it is created. It returns
// the function that runs the command with the value of the widget.
func (b *Binder) Control(c *ui.Context, name, command, item string) func(params any) {
	b.next(c, name, command, item, nil)
	from := b.drawing()
	return func(params any) {
		if b.specPress(from, name, item, params) {
			return
		}
		b.run(command, params)
	}
}

// Frame starts the elements of a frame: the params of the elements of the last frame are dropped, and each element that the frame keys
// records its own. The window calls it at the start of each frame.
func (b *Binder) Frame() { clear(b.registry.params) }

// next keys the next element of c with the params of its command, for the window snapshot (docs/spec/exposure.md#window-snapshot),
// and refuses a name or a command that is not declared. A command is declared by core or by a plugin, whose settings page names its own
// commands (docs/spec/settings.md#declarations).
func (b *Binder) next(c *ui.Context, name, command, item string, params any) *ui.Context {
	// An element of a spec surface is declared by its spec, and its command is a command of its plugin, none while the surface is inert.
	if b.specElement(name) {
		key := Exposed{Name: name, Command: command, Item: item}
		b.registry.params[key] = params
		return c.Key(key)
	}
	if !b.registry.declared.Elements[name] {
		panic(fmt.Sprintf("element name %s is not declared", name))
	}
	// An empty command binds none (Press), so only a named command must be declared.
	if command != "" && !b.registry.isDeclared("command", command) {
		panic(fmt.Sprintf("command %s is not declared", command))
	}
	key := Exposed{Name: name, Command: command, Item: item}
	b.registry.params[key] = params
	return c.Key(key)
}

// run runs command with params and hands a failure to the binder.
func (b *Binder) run(command string, params any) {
	var raw json.RawMessage
	if params != nil {
		encoded, err := json.Marshal(params)
		if err != nil {
			b.fail(command, err)
			return
		}
		raw = encoded
	}
	answer := func(_ any, err error) {
		if err != nil {
			b.fail(command, err)
		}
	}
	// A command of a plugin runs on a surface of the plugin that registered it, as a run of the exposure does.
	if !b.registry.declared.Commands[command] {
		b.registry.RunOwned(command, raw, nil, ownerOf(command), "", "", coreCaller, answer)
		return
	}
	b.registry.RunLater(command, raw, answer)
}

func (b *Binder) fail(command string, err error) {
	if b.failed != nil {
		b.failed(command, err)
	}
}

// interactive are the actions that make an element of the element tree interactive (docs/spec/hosts.md#workbench).
const interactive = ui.ActionPress | ui.ActionIncrement | ui.ActionDecrement | ui.ActionSetValue | ui.ActionExpand

// Unbound is an interactive element that has no command or no element name, in the form that core.workbench.audit gives on every host.
type Unbound struct {
	Role    string `json:"role"`
	Expose  string `json:"expose"`
	Command string `json:"command"`
	Text    string `json:"text"`
}

// auditTextLength is the number of characters to which the label of an unbound element is cut (docs/spec/exposure.md#user-interface).
const auditTextLength = 40

// auditText is the label of an unbound element, trimmed and cut to its first auditTextLength characters, a character being a Unicode
// scalar value.
func auditText(label string) string {
	runes := []rune(strings.TrimSpace(label))
	if len(runes) > auditTextLength {
		runes = runes[:auditTextLength]
	}
	return string(runes)
}

// Audit lists each interactive element of tree that has no command or no element name.
func Audit(tree []ui.ElementNode) []Unbound {
	unbound := []Unbound{}
	var walk func(nodes []ui.ElementNode)
	walk = func(nodes []ui.ElementNode) {
		for _, node := range nodes {
			// The list box of a select and its options are parts of the select, whose trigger holds the name and the command,
			// as the options of a select of the page are no controls of their own.
			if node.Role == ui.RoleListBox {
				continue
			}
			exposed, _ := node.Key.(Exposed) // silent: an element without this key is unbound, which the zero value reports.
			// The panel of a popup catches the presses on it, and it is no control.
			if node.Actions&interactive != 0 && node.Role != ui.RolePopup && (exposed.Name == "" || exposed.Command == "") {
				unbound = append(unbound, Unbound{Role: AriaRole(node.Role), Expose: exposed.Name, Command: exposed.Command, Text: auditText(node.Label)})
			}
			walk(node.Children)
		}
	}
	walk(tree)
	return unbound
}

// Declares reports whether command is a command that core or a plugin declares; an action of a notice whose command is not declared is not
// drawn, and the action of a plugin notice names a command of the plugin (docs/spec/notifications.md#plugin-notices).
func (b *Binder) Declares(command string) bool { return b.registry.isDeclared("command", command) }

// PressStep is one command that a press runs, with its parameters.
type PressStep struct {
	Command string
	Params  any
}

// PressAll is a press that runs its steps in order, as a press of a notice entry reads it and, for a card entry, focuses the card
// (docs/spec/notifications.md#notice-center). Each step must be a declared command.
func (b *Binder) PressAll(c *ui.Context, name, item string, steps ...PressStep) ui.Element {
	for _, step := range steps {
		if !b.registry.declared.Commands[step.Command] {
			panic(fmt.Sprintf("command %s is not declared", step.Command))
		}
	}
	first := steps[0]
	return b.Bound(pressElement(b.next(c, name, first.Command, item, first.Params)).OnClick(func() {
		if b.pointer != nil {
			b.pointer.Click(name)
		}
		for _, step := range steps {
			b.run(step.Command, step.Params)
		}
	}), name)
}

//go:build windows

package windows

// The page channel of a document region on Windows (docs/spec/native-surfaces.md#document-regions-on-windows, the bullet Script): the
// script of the region, which runs in the script world soksak-document that the DevTools protocol of its WebView2 makes, and the state
// of its channel, which turns what the script posts through the binding of that world into the reports, the messages, the events and the
// streams of the region, as the page channel of Linux (packages/native/src/platform/linux/document_page.c) does.

import (
	"encoding/json"
	"errors"
	"fmt"
	"strings"
	"unsafe"

	sys "golang.org/x/sys/windows"
)

// documentWorld is the script world of the host in a document.
const documentWorld = "soksak-document"

// documentBinding is the binding of the script world, which Runtime.bindingCalled delivers.
const documentBinding = "soksakDocument"

// captureScript is the capture script of the page world, in every frame document at its creation before the scripts of the page:
// WebView2 exposes no capture state, so it keeps the live camera and microphone tracks that getUserMedia gave the page and dispatches
// soksak-capture-on on the window when the first one starts and soksak-capture-off when the last one ends, which the script of the world
// hears.
const captureScript = `(() => {
const devices = globalThis.MediaDevices?.prototype;
const tracks = globalThis.MediaStreamTrack?.prototype;
if (!devices?.getUserMedia || !tracks) return;
const live = new Set();
const report = () => dispatchEvent(new Event(live.size ? 'soksak-capture-on' : 'soksak-capture-off'));
const drop = (track) => { if (live.delete(track) && live.size === 0) report(); };
const add = (track) => {
  if (track.readyState !== 'live' || live.has(track)) return;
  live.add(track);
  track.addEventListener('ended', () => drop(track), { once: true });
  if (live.size === 1) report();
};
const ask = devices.getUserMedia;
devices.getUserMedia = function getUserMedia(...values) {
  return ask.apply(this, values).then((stream) => { for (const track of stream.getTracks()) add(track); return stream; });
};
const stop = tracks.stop;
tracks.stop = function () { stop.call(this); drop(this); };
const clone = tracks.clone;
tracks.clone = function () { const copy = clone.call(this); if (live.has(this)) add(copy); return copy; };
})();`

// boxesScript is the box script of Linux (packages/native/src/platform/linux/document_page.c), the body of a function of selector and
// properties, which returns the JSON text of the reply of the box query.
const boxesScript = `const measure = () => {let names; try { names = JSON.parse(properties); } catch (error) { return { error: 'properties must be a JSON array' }; }if (!Array.isArray(names)) return { error: 'properties must be an array' };for (const name of names) { if (typeof name !== 'string') return { error: 'property must be a string' }; if (!/^[a-z][a-z0-9-]*$/.test(name) || !CSS.supports(name, 'inherit')) return { error: 'unknown style property ' + name };}let found; try { found = document.querySelectorAll(selector); } catch (error) { return { error: 'invalid selector ' + selector + ': ' + error.message }; }const boxes = [];for (const element of Array.prototype.slice.call(found, 0, 500)) { const rect = element.getBoundingClientRect(); const computed = getComputedStyle(element); const style = {}; for (const name of names) style[name] = computed.getPropertyValue(name); boxes.push({ x: rect.x, y: rect.y, width: rect.width, height: rect.height, style });}return { total: found.length, truncated: found.length > 500, boxes };};return JSON.stringify(measure());`

// documentScript is the script of a region, in every frame document at its creation. Each frame posts its form flag, its capture flag
// and the press of the primary button; the main frame posts its scroll position, the link under the pointer, the messages of its streams and, in a plugin
// document, its messages. The binding is read at each post, so the script does not depend on the order in which the world receives it.
const documentScript = `(() => {
const post = (value) => { const send = globalThis.soksakDocument; if (typeof send === 'function') send(JSON.stringify(value)); };
const bytes = crypto.getRandomValues(new Uint8Array(16));
const frame = Array.from(bytes, (byte) => byte.toString(16).padStart(2, '0')).join('');
let edited = false;
addEventListener('input', (event) => {
  if (edited || !event.isTrusted) return;
  const target = event.composedPath()[0];
  if (!(target instanceof Element) || !(target.matches('input, textarea, select') || target.isContentEditable)) return;
  edited = true; post({ kind: 'form', frame, edited: true });
}, true);
const clear = () => { if (!edited) return; edited = false; post({ kind: 'form', frame, edited: false }); };
addEventListener('submit', clear, true);
addEventListener('pagehide', clear);
addEventListener('pointerdown', (event) => {
  if (event.isTrusted && event.isPrimary && event.button === 0) post({ kind: 'click' });
}, true);
let captured = false;
const capture = (on) => { if (captured === on) return; captured = on; post({ kind: 'capture', frame, capture: on }); };
addEventListener('soksak-capture-on', (event) => { if (event.target === window) capture(true); });
addEventListener('soksak-capture-off', (event) => { if (event.target === window) capture(false); });
addEventListener('pagehide', () => capture(false));
if (window !== window.top) return;
const scroll = () => post({ kind: 'scroll', x: window.scrollX, y: window.scrollY });
addEventListener('scroll', scroll, { capture: true, passive: true });
addEventListener('load', scroll);
scroll();
if (location.protocol === 'soksak:') {
  const refusal = (value, ancestors) => {
    if (value === null || typeof value === 'string' || typeof value === 'boolean') return '';
    if (typeof value === 'number') return Number.isFinite(value) ? '' : 'the message holds a number that is not finite, which is not JSON';
    if (typeof value !== 'object') return 'the message holds ' + (value === undefined ? 'undefined' : 'a ' + typeof value) + ', which is not JSON';
    const array = Array.isArray(value);
    const proto = Object.getPrototypeOf(value);
    if (proto !== null && proto !== (array ? Array.prototype : Object.prototype)) {
      const type = proto.constructor?.name || 'object';
      return 'the message holds ' + (/^[AEIO]/.test(type) ? 'an ' : 'a ') + type + ', which is not JSON';
    }
    if (ancestors.includes(value)) return 'the message holds a cycle, which is not JSON';
    const keys = Reflect.ownKeys(value).filter((key) => !(array && key === 'length'));
    if (keys.length !== Object.keys(value).length) return 'the message holds a property that JSON does not keep, which is not JSON';
    for (const item of array ? value : Object.values(value)) {
      const reason = refusal(item, [...ancestors, value]);
      if (reason) return reason;
    }
    return '';
  };
  addEventListener('message', (event) => {
    if (event.source !== window) return;
    let reason = '';
    try { reason = refusal(event.data, []); } catch (error) { reason = 'the message could not be read: ' + String(error); }
    post(reason ? { kind: 'message', error: reason } : { kind: 'message', message: JSON.stringify(event.data) });
  });
}
const page = () => {
  const send = (value) => post({ kind: 'page', ...value });
  let elements = false; let marked = false;
  const identities = new WeakMap(); let identity = 0;
  const identityOf = (element) => { let value = identities.get(element); if (value === undefined) { value = ++identity; identities.set(element, value); } return value; };
  const tree = new MutationObserver(() => { if (marked) return; marked = true; send({ changed: true }); });
  globalThis.soksakSnapshot = (seq) => {
    marked = false; const nodes = []; let total = 0;
    const walk = (element, depth) => {
      total++;
      if (nodes.length < 500) nodes.push({ node: identityOf(element), depth, tag: element.localName, id: element.getAttribute('id') ?? '',
        class: element.getAttribute('class') ?? '' });
      for (const child of element.children) walk(child, depth + 1);
    };
    if (document.documentElement) walk(document.documentElement, 0);
    return JSON.stringify({ type: 'snapshot', seq, nodes, total, truncated: total > 500 });
  };
  let resources = null;
  const entry = (item) => ({ url: item.name, type: item.entryType === 'navigation' ? 'navigation' : (item.initiatorType || 'other'),
    start: item.startTime, duration: item.duration });
  globalThis.soksakStream = (name, on) => {
    if (name === 'elements') {
      if (on === elements) return null;
      elements = on;
      if (on) { tree.observe(document, { childList: true, subtree: true, attributes: true, attributeFilter: ['id', 'class'] });
        marked = true; send({ changed: true }); }
      else { tree.disconnect(); marked = false; }
      return null;
    }
    if (name === 'requests') {
      if (on === (resources !== null)) return null;
      if (on) {
        send({ requests: JSON.stringify({ type: 'entries', entries: performance.getEntriesByType('navigation').map(entry) }) });
        resources = new PerformanceObserver((list) => send({ requests: JSON.stringify({ type: 'entries', entries: list.getEntries().map(entry) }) }));
        resources.observe({ type: 'resource', buffered: true });
      } else { resources.disconnect(); resources = null; }
      return null;
    }
    throw new Error('unknown stream ' + name);
  };
  let link = null;
  const point = (target) => {
    const anchor = target instanceof Element ? target.closest('a[href]') : null;
    const next = anchor ? anchor.href : null;
    if (next !== link) { link = next; send({ link: link ?? '' }); }
  };
  addEventListener('mouseover', (event) => point(event.target), true);
  addEventListener('mouseout', (event) => { if (!event.relatedTarget) point(null); }, true);
  addEventListener('pagehide', () => point(null));
  addEventListener('pageshow', (event) => {
    if (!event.persisted) return;
    if (elements) { tree.disconnect(); elements = false; marked = false; }
    if (resources !== null) { resources.disconnect(); resources = null; }
    send({ ready: true });
  });
  send({ ready: true });
};
if (document.readyState === 'loading') addEventListener('DOMContentLoaded', page, { once: true }); else page();
})();`

// channelCall is a call of the host into the script of the main frame, which runs with Runtime.evaluate in the context of the world of
// that frame: the switch of the stream "elements" or "requests" when stream is set, else the snapshot seq of the element tree.
type channelCall struct {
	stream   string
	on       bool
	snapshot uint64
}

// expression is the expression of the call.
func (c channelCall) expression() string {
	if c.stream != "" {
		return fmt.Sprintf("soksakStream(%q, %t)", c.stream, c.on)
	}
	return fmt.Sprintf("soksakSnapshot(%d)", c.snapshot)
}

// The kinds of what a change of the channel asks of its region.
const (
	// effectStream sends {"stream": name, "message": text} to the receiver of the streams.
	effectStream = iota + 1
	// effectMessage sends text, {"message": value} or {"error": reason}, to the receiver of the messages of a plugin document.
	effectMessage
	// effectEvent sends the event text, such as {"type":"click"}, to the receiver of the events.
	effectEvent
	// effectScroll reports the scroll position x, y of the main frame.
	effectScroll
	// effectLink reports text, the address of the link under the pointer, empty for none.
	effectLink
	// effectEvaluate runs call in the script of the main frame.
	effectEvaluate
)

// channelEffect is what a change of the channel asks of its region.
type channelEffect struct {
	kind int
	name string
	text string
	x, y float64
	call channelCall
}

// documentChannel is the state of the channel of a region, the fields of the page channel of Linux: whether the script of the document
// is ready, whether each stream is on, whether the element tree changed since the last snapshot, the last snapshot seq that was sent and
// the one that waits for its acknowledgement (0 for none), whether a snapshot is being taken and whether a new document replaced the one
// that it is taken of, the frames whose form is edited, the frames that capture the camera or the microphone, and whether the main frame
// committed a document.
type documentChannel struct {
	ready, elements, requests, dirty, taking, replaced, shownPage bool
	lastSeq, unacknowledged                                       uint64
	forms, captures                                               map[string]bool
}

// edited is whether a frame of the document has an edited form.
func (c *documentChannel) edited() bool { return len(c.forms) > 0 }

// shown is whether the main frame committed a document, which the box query reads.
func (c *documentChannel) shown() bool { return c.shownPage }

// captured is whether a frame of the document captures the camera or the microphone.
func (c *documentChannel) captured() bool { return len(c.captures) > 0 }

// channelPost is a post of the script.
type channelPost struct {
	Kind     string   `json:"kind"`
	Message  *string  `json:"message"`
	Error    *string  `json:"error"`
	Ready    bool     `json:"ready"`
	Changed  bool     `json:"changed"`
	Requests *string  `json:"requests"`
	Link     *string  `json:"link"`
	X        *float64 `json:"x"`
	Y        *float64 `json:"y"`
	Frame    *string  `json:"frame"`
	Edited   *bool    `json:"edited"`
	Capture  *bool    `json:"capture"`
}

// received returns the effects of the JSON text that the script posted through the binding; the error names a post that is not one of
// the script.
func (c *documentChannel) received(payload string) ([]channelEffect, error) {
	var post channelPost
	if err := json.Unmarshal([]byte(payload), &post); err != nil {
		return nil, fmt.Errorf("a post of the region script is not a JSON object: %w", err)
	}
	switch post.Kind {
	case "message":
		if post.Message != nil {
			if !json.Valid([]byte(*post.Message)) {
				return nil, errors.New("a message of the region script is not JSON")
			}
			return []channelEffect{{kind: effectMessage, text: `{"message":` + *post.Message + `}`}}, nil
		}
		reason := "the message has no data"
		if post.Error != nil {
			reason = *post.Error
		}
		text, err := json.Marshal(map[string]string{"error": reason})
		if err != nil {
			return nil, err
		}
		return []channelEffect{{kind: effectMessage, text: string(text)}}, nil
	case "page":
		return c.page(post), nil
	case "scroll":
		if post.X == nil || post.Y == nil {
			return nil, errors.New("a scroll post without its position")
		}
		return []channelEffect{{kind: effectScroll, x: *post.X, y: *post.Y}}, nil
	case "form":
		if post.Frame == nil || post.Edited == nil {
			return nil, errors.New("form message without frame or flag")
		}
		if *post.Edited {
			if c.forms == nil {
				c.forms = map[string]bool{}
			}
			c.forms[*post.Frame] = true
		} else {
			delete(c.forms, *post.Frame)
		}
		return nil, nil
	case "capture":
		if post.Frame == nil || post.Capture == nil {
			return nil, errors.New("capture message without frame or flag")
		}
		if *post.Capture {
			if c.captures == nil {
				c.captures = map[string]bool{}
			}
			c.captures[*post.Frame] = true
		} else {
			delete(c.captures, *post.Frame)
		}
		return nil, nil
	case "click":
		return []channelEffect{{kind: effectEvent, text: `{"type":"click"}`}}, nil
	}
	return nil, fmt.Errorf("a post of the region script of an unknown kind: %s", payload)
}

// page returns the effects of the page messages: the script is ready, the element tree changed, entries of the request stream, the link
// under the pointer.
func (c *documentChannel) page(post channelPost) []channelEffect {
	var effects []channelEffect
	if post.Ready {
		c.ready = true
		effects = append(effects, channelEffect{kind: effectEvaluate, call: channelCall{stream: "elements", on: c.elements}},
			channelEffect{kind: effectEvaluate, call: channelCall{stream: "requests", on: c.requests}})
	}
	if post.Changed {
		c.dirty = true
		effects = append(effects, c.takeSnapshot()...)
	}
	if post.Requests != nil && c.requests {
		effects = append(effects, channelEffect{kind: effectStream, name: "requests", text: *post.Requests})
	}
	if post.Link != nil {
		effects = append(effects, channelEffect{kind: effectLink, text: *post.Link})
	}
	return effects
}

// takeSnapshot takes a snapshot of the element tree when the stream is on, the tree changed and no snapshot is unacknowledged, so the
// walk runs once per acknowledged snapshot and not once per change.
func (c *documentChannel) takeSnapshot() []channelEffect {
	if !c.ready || !c.elements || !c.dirty || c.unacknowledged != 0 || c.taking {
		return nil
	}
	c.taking = true
	c.dirty = false
	return []channelEffect{{kind: effectEvaluate, call: channelCall{snapshot: c.lastSeq + 1}}}
}

// snapshotTaken takes the snapshot seq, the JSON text of the script or its failure. A snapshot of a document that a new document
// replaced meanwhile, or of a stream that turned off, is dropped, and a change of the new document that came while it was taken takes its
// own snapshot. The error is the failure of the snapshot.
func (c *documentChannel) snapshotTaken(seq uint64, text string, failure error) ([]channelEffect, error) {
	c.taking = false
	if !c.elements || !c.ready || c.replaced {
		c.replaced = false
		return c.takeSnapshot(), nil
	}
	if failure != nil {
		return nil, fmt.Errorf("elements snapshot: %w", failure)
	}
	c.lastSeq = seq
	c.unacknowledged = seq
	return []channelEffect{{kind: effectStream, name: "elements", text: text}}, nil
}

// committed is the replacement of the earlier document by a new one: each stream that is on sends reset, an unacknowledged snapshot is
// dropped, the script of the new document asks for its streams again when it is ready, and every form flag is cleared.
func (c *documentChannel) committed() []channelEffect {
	c.forms = nil
	c.captures = nil
	c.shownPage = true
	c.replaced = c.taking
	c.ready = false
	c.dirty = false
	c.unacknowledged = 0
	const reset = `{"type":"reset"}`
	var effects []channelEffect
	if c.elements {
		effects = append(effects, channelEffect{kind: effectStream, name: "elements", text: reset})
	}
	if c.requests {
		effects = append(effects, channelEffect{kind: effectStream, name: "requests", text: reset})
	}
	return effects
}

// switchStream turns the stream on or off; false for another stream.
func (c *documentChannel) switchStream(stream string, on bool) ([]channelEffect, bool) {
	switch stream {
	case "elements":
		if c.elements == on {
			return nil, true
		}
		c.elements = on
		c.dirty = false
		c.unacknowledged = 0
	case "requests":
		if c.requests == on {
			return nil, true
		}
		c.requests = on
	default:
		return nil, false
	}
	// Before the script is ready there is nothing to tell; its ready message applies the streams.
	if !c.ready {
		return nil, true
	}
	return []channelEffect{{kind: effectEvaluate, call: channelCall{stream: stream, on: on}}}, true
}

// acknowledge acknowledges the element snapshot seq. An acknowledgement of a snapshot sent before a reset releases nothing; one of a seq
// that was never sent is the error.
func (c *documentChannel) acknowledge(seq uint64) ([]channelEffect, error) {
	if seq == 0 || seq > c.lastSeq {
		return nil, fmt.Errorf("the elements snapshot %d is not sent", seq)
	}
	if seq != c.unacknowledged {
		return nil, nil
	}
	c.unacknowledged = 0
	return c.takeSnapshot(), nil
}

// pluginDocument is whether address is a soksak address of plugin, the only document to which the host posts.
func pluginDocument(address, plugin string) bool {
	scheme, rest, found := strings.Cut(address, "://")
	if !found || plugin == "" || !strings.EqualFold(scheme, "soksak") {
		return false
	}
	host := rest
	if end := strings.IndexAny(rest, "/?#"); end >= 0 {
		host = rest[:end]
	}
	return host == plugin
}

// postScript is the script of a post: the page world parses the JSON text, so the host converts no value.
func postScript(value string) (string, error) {
	if !json.Valid([]byte(value)) {
		return "", errors.New("document post: the value is not JSON")
	}
	text, err := json.Marshal(value)
	if err != nil {
		return "", err
	}
	return "window.postMessage(JSON.parse(" + string(text) + "), location.origin);", nil
}

// protocolCall is a call of the DevTools protocol with its parameters as JSON.
type protocolCall struct {
	method     string
	parameters string
}

// worldCalls are the calls of the DevTools protocol that make the world of a session before its documents load: the runtime events, the
// binding of the world, the script of the region in the world, the capture script in the world of the page, and the attachment of the frames of other processes (only frames, so no
// worker waits), which wait until their session made the same world. A session of such a frame then runs
// (Runtime.runIfWaitingForDebugger).
func worldCalls(frameSession bool) []protocolCall {
	encode := func(value any) string {
		// default: maps of strings, booleans and lists of them always marshal.
		text, _ := json.Marshal(value)
		return string(text)
	}
	calls := []protocolCall{
		{"Runtime.enable", "{}"},
		{"Runtime.addBinding", encode(map[string]any{"name": documentBinding, "executionContextName": documentWorld})},
		{"Page.addScriptToEvaluateOnNewDocument", encode(map[string]any{"source": documentScript, "worldName": documentWorld})},
		{"Page.addScriptToEvaluateOnNewDocument", encode(map[string]any{"source": captureScript})},
		{"Target.setAutoAttach", encode(map[string]any{"autoAttach": true, "waitForDebuggerOnStart": true, "flatten": true,
			"filter": []any{map[string]any{"type": "iframe", "exclude": false}}})},
	}
	if frameSession {
		calls = append(calls, protocolCall{"Runtime.runIfWaitingForDebugger", "{}"})
	}
	return calls
}

// worldContext is the execution context of the world in the main frame, in which the calls of the host run: the id of the main frame
// from Page.getFrameTree, and the context that Runtime.executionContextCreated named for the world in that frame, until
// Runtime.executionContextDestroyed or Runtime.executionContextsCleared ends it.
type worldContext struct {
	frame string
	id    int64
	has   bool
}

// context is the context of the world in the main frame, false before it exists.
func (w *worldContext) context() (int64, bool) { return w.id, w.has }

// frameTree takes the result of Page.getFrameTree, which names the main frame.
func (w *worldContext) frameTree(result string) error {
	var tree struct {
		FrameTree struct {
			Frame struct {
				ID string `json:"id"`
			} `json:"frame"`
		} `json:"frameTree"`
	}
	if err := json.Unmarshal([]byte(result), &tree); err != nil {
		return fmt.Errorf("frame tree: %w", err)
	}
	if tree.FrameTree.Frame.ID == "" {
		return errors.New("frame tree: no main frame id")
	}
	w.frame = tree.FrameTree.Frame.ID
	return nil
}

// event takes an event of the runtime of the main session, with its parameters as JSON.
func (w *worldContext) event(name, parameters string) error {
	var value struct {
		Context *struct {
			ID      int64  `json:"id"`
			Name    string `json:"name"`
			AuxData struct {
				FrameID string `json:"frameId"`
			} `json:"auxData"`
		} `json:"context"`
		ExecutionContextID *int64 `json:"executionContextId"`
	}
	if err := json.Unmarshal([]byte(parameters), &value); err != nil {
		return fmt.Errorf("%s: %w", name, err)
	}
	switch name {
	case "Runtime.executionContextCreated":
		if context := value.Context; context != nil && context.Name == documentWorld && w.frame != "" && context.AuxData.FrameID == w.frame {
			w.id, w.has = context.ID, true
		}
	case "Runtime.executionContextDestroyed":
		if value.ExecutionContextID != nil && w.has && *value.ExecutionContextID == w.id {
			w.has = false
		}
	case "Runtime.executionContextsCleared":
		w.has = false
	}
	return nil
}

// evaluation is the parameters of Runtime.evaluate of call in context: the value comes back as JSON.
func evaluation(call channelCall, context int64) string {
	// default: a map of a string, a number and a flag always marshals.
	text, _ := json.Marshal(map[string]any{"expression": call.expression(), "contextId": context, "returnByValue": true})
	return string(text)
}

// errNoText is the result of an evaluation whose value is not a string, such as the null of a stream call.
var errNoText = errors.New("the result is not a JSON text")

// evaluatedText is the value of the result of Runtime.evaluate as a string, or the error of its exception.
func evaluatedText(result string) (string, error) {
	var value struct {
		Result struct {
			Value any `json:"value"`
		} `json:"result"`
		ExceptionDetails *struct {
			Text      string `json:"text"`
			Exception struct {
				Description string `json:"description"`
			} `json:"exception"`
		} `json:"exceptionDetails"`
	}
	if err := json.Unmarshal([]byte(result), &value); err != nil {
		return "", fmt.Errorf("evaluation result: %w", err)
	}
	if details := value.ExceptionDetails; details != nil {
		switch {
		case details.Exception.Description != "":
			return "", errors.New(details.Exception.Description)
		case details.Text != "":
			return "", errors.New(details.Text)
		}
		return "", errors.New("the script threw")
	}
	text, ok := value.Result.Value.(string)
	if !ok {
		return "", errNoText
	}
	return text, nil
}

// The vtable slots and the interfaces of the DevTools protocol of the regions (WebView2.h, checked with the bindings of webview2-com-sys
// 0.39.1).
const (
	webviewGetDevToolsProtocolEventReceiver       = 42
	webview11CallDevToolsProtocolMethodForSession = 99
	devToolsReceiverAddEvent                      = 3
	devToolsArgsGetParameterObjectAsJSON          = 3
	devToolsArgs2GetSessionID                     = 4
)

var (
	iidWebview11     = sys.GUID{Data1: 0x0be78e56, Data2: 0xc193, Data3: 0x4051, Data4: [8]byte{0xb9, 0x43, 0x23, 0xb4, 0x60, 0xc0, 0x8b, 0xdb}}
	iidDevToolsArgs2 = sys.GUID{Data1: 0x2dc4959d, Data2: 0x1494, Data3: 0x4393, Data4: [8]byte{0x95, 0xba, 0xbe, 0xa4, 0xcb, 0x9e, 0xbd, 0x1b}}
)

// callProtocol calls method of the DevTools protocol in session (the main session when empty) of core; done receives the result as
// JSON on the UI thread.
func callProtocol(core uintptr, session, method, parameters string, done func(string, error)) error {
	name, err := sys.UTF16PtrFromString(method)
	if err != nil {
		return err
	}
	text, err := sys.UTF16PtrFromString(parameters)
	if err != nil {
		return err
	}
	handler := newHandler(handlerVtables().valued, func(result, value uintptr) {
		if failedResult(result) {
			done("", resultError(method, result))
			return
		}
		done(sys.UTF16ToString(wideAt(value)), nil)
	})
	defer comCall(handler, slotRelease)
	if session == "" {
		if result := comCall(core, webviewCallDevToolsProtocolMethod, uintptr(unsafe.Pointer(name)), uintptr(unsafe.Pointer(text)),
			handler); failedResult(result) {
			return resultError(method, result)
		}
		return nil
	}
	id, err := sys.UTF16PtrFromString(session)
	if err != nil {
		return err
	}
	core11, err := queryInterface(core, &iidWebview11, "ICoreWebView2_11")
	if err != nil {
		return err
	}
	defer comCall(core11, slotRelease)
	if result := comCall(core11, webview11CallDevToolsProtocolMethodForSession, uintptr(unsafe.Pointer(id)), uintptr(unsafe.Pointer(name)),
		uintptr(unsafe.Pointer(text)), handler); failedResult(result) {
		return resultError(method, result)
	}
	return nil
}

// loggedCall writes the failure of a call of the world to the application log.
func loggedCall(_ string, err error) {
	if err != nil {
		logError("document script", err.Error())
	}
}

// openSession makes the world of a session: the calls of worldCalls in their order, which one session runs in the order of their
// sending; then runs after the last one.
func openSession(core uintptr, session string, then func()) error {
	calls := worldCalls(session != "")
	for index, call := range calls {
		done := loggedCall
		if index == len(calls)-1 {
			done = func(result string, err error) {
				loggedCall(result, err)
				then()
			}
		}
		if err := callProtocol(core, session, call.method, call.parameters, done); err != nil {
			return err
		}
	}
	return nil
}

// protocolEvent reads the parameters and the session of an event of the DevTools protocol; the session of the main target is empty.
func protocolEvent(args uintptr) (string, string, bool) {
	parameters, read := comText(args, devToolsArgsGetParameterObjectAsJSON)
	if !read {
		return "", "", false
	}
	args2, err := queryInterface(args, &iidDevToolsArgs2, "ICoreWebView2DevToolsProtocolEventReceivedEventArgs2")
	if err != nil {
		// default: a runtime without the session of an event delivers only the events of the main target.
		return parameters, "", true
	}
	defer comCall(args2, slotRelease)
	session, read := comText(args2, devToolsArgs2GetSessionID)
	return parameters, session, read
}

// subscribeWorld subscribes document to the events of the DevTools protocol of core that its world needs. The close of the controller
// ends them.
func subscribeWorld(document, core uintptr) error {
	for _, event := range []struct {
		name   string
		handle func(document, core uintptr, name, parameters, session string)
	}{
		{"Runtime.bindingCalled", bindingCalled},
		{"Runtime.executionContextCreated", contextChanged},
		{"Runtime.executionContextDestroyed", contextChanged},
		{"Runtime.executionContextsCleared", contextChanged},
		{"Target.attachedToTarget", targetAttached},
	} {
		name, err := sys.UTF16PtrFromString(event.name)
		if err != nil {
			return err
		}
		var receiver uintptr
		if result := comCall(core, webviewGetDevToolsProtocolEventReceiver, uintptr(unsafe.Pointer(name)),
			uintptr(unsafe.Pointer(&receiver))); failedResult(result) || receiver == 0 {
			return resultError(event.name, result)
		}
		handle, eventName := event.handle, event.name
		handler := newHandler(handlerVtables().valued, func(sender, args uintptr) {
			parameters, session, read := protocolEvent(args)
			if !read {
				logError("document script", eventName+": the event could not be read")
				return
			}
			handle(document, sender, eventName, parameters, session)
		})
		var token int64
		result := comCall(receiver, devToolsReceiverAddEvent, handler, uintptr(unsafe.Pointer(&token)))
		comCall(handler, slotRelease)
		comCall(receiver, slotRelease)
		if failedResult(result) {
			return resultError(event.name, result)
		}
	}
	return nil
}

// bindingCalled takes a post of the script through the binding of the world, from any session.
func bindingCalled(document, _ uintptr, _, parameters, _ string) {
	var call struct {
		Name    string  `json:"name"`
		Payload *string `json:"payload"`
	}
	if err := json.Unmarshal([]byte(parameters), &call); err != nil {
		logError("document script", "binding call: "+err.Error())
		return
	}
	if call.Name != documentBinding {
		return
	}
	if call.Payload == nil {
		logError("document script", "binding call without payload")
		return
	}
	region, err := regionOf(document, "document script")
	if err != nil {
		return
	}
	documentRegions.Lock()
	effects, err := region.channel.received(*call.Payload)
	documentRegions.Unlock()
	if err != nil {
		logError("document script", err.Error())
		return
	}
	applyChannel(document, effects)
}

// contextChanged takes a change of the execution contexts of the main session.
func contextChanged(document, _ uintptr, name, parameters, session string) {
	if session != "" {
		return
	}
	region, err := regionOf(document, "document script")
	if err != nil {
		return
	}
	documentRegions.Lock()
	err = region.world.event(name, parameters)
	documentRegions.Unlock()
	if err != nil {
		logError("document script", err.Error())
	}
}

// targetAttached takes a frame of another process that attached in its own session, which waits until the session made its world.
func targetAttached(_, core uintptr, _, parameters, _ string) {
	var attached struct {
		SessionID string `json:"sessionId"`
	}
	if err := json.Unmarshal([]byte(parameters), &attached); err != nil || attached.SessionID == "" {
		logError("document script", "attached target without session")
		return
	}
	if err := openSession(core, attached.SessionID, func() {}); err != nil {
		logError("document script", err.Error())
	}
}

// openWorld opens the world of the region of document in core before it loads: the events, the main frame, and the world of the main
// session; then runs after the world exists.
func openWorld(document, core uintptr, then func()) error {
	if err := subscribeWorld(document, core); err != nil {
		return fmt.Errorf("document script: %w", err)
	}
	err := callProtocol(core, "", "Page.getFrameTree", "{}", func(tree string, err error) {
		region, found := regionOf(document, "document script")
		if found != nil {
			return
		}
		if err == nil {
			documentRegions.Lock()
			err = region.world.frameTree(tree)
			documentRegions.Unlock()
		}
		if err != nil {
			logError("document script", err.Error())
		}
	})
	if err != nil {
		return fmt.Errorf("document script: %w", err)
	}
	return openSession(core, "", then)
}

// deliverChannel hands text to receive, when one is set.
func deliverChannel(receive func(string), text string) {
	if receive != nil {
		receive(text)
	}
}

// applyChannel runs effects of the channel of document in their order, outside the lock of the regions, so a receiver may call into the
// region.
func applyChannel(document uintptr, effects []channelEffect) {
	for _, effect := range effects {
		region, err := regionOf(document, "document channel")
		if err != nil {
			return
		}
		documentRegions.Lock()
		message, stream, event := region.message, region.stream, region.event
		documentRegions.Unlock()
		switch effect.kind {
		case effectStream:
			deliverChannel(stream, `{"stream":"`+effect.name+`","message":`+effect.text+`}`)
		case effectMessage:
			deliverChannel(message, effect.text)
		case effectEvent:
			deliverChannel(event, effect.text)
		case effectScroll:
			reportState(document, func(state *documentState) bool { return state.scrolled(effect.x, effect.y) })
		case effectLink:
			reportState(document, func(state *documentState) bool { return state.pointed(effect.text) })
		case effectEvaluate:
			if err := evaluateChannel(document, region, effect.call); err != nil {
				logError("document stream", err.Error())
			}
		}
	}
}

// changeChannel changes the channel of document under the lock of the regions and runs the effects of the change.
func changeChannel(document uintptr, change func(*documentChannel) []channelEffect) {
	region, err := regionOf(document, "document channel")
	if err != nil {
		return
	}
	documentRegions.Lock()
	effects := change(&region.channel)
	documentRegions.Unlock()
	applyChannel(document, effects)
}

// evaluateChannel runs call in the world of the main frame of region, the region of document. A snapshot without that world fails at
// once, so the channel takes the next one.
func evaluateChannel(document uintptr, region *documentRegion, call channelCall) error {
	documentRegions.Lock()
	context, has := region.world.context()
	documentRegions.Unlock()
	core, err := documentCore(region)
	if err != nil {
		return err
	}
	if !has || core == 0 {
		if core != 0 {
			comCall(core, slotRelease)
		}
		if call.stream == "" {
			channelSnapshot(document, call.snapshot, "", errors.New("the script world of the main frame does not exist"))
		}
		return nil
	}
	defer comCall(core, slotRelease)
	return callProtocol(core, "", "Runtime.evaluate", evaluation(call, context), func(result string, err error) {
		text := ""
		if err == nil {
			text, err = evaluatedText(result)
		}
		if call.stream == "" {
			channelSnapshot(document, call.snapshot, text, err)
			return
		}
		// A stream call returns null, which is no text; only its failure counts.
		if err != nil && !errors.Is(err, errNoText) {
			logError("document stream", fmt.Sprintf("%s %t: %v", call.stream, call.on, err))
		}
	})
}

// channelSnapshot takes the snapshot seq, text or its failure.
func channelSnapshot(document uintptr, seq uint64, text string, failure error) {
	region, err := regionOf(document, "document stream")
	if err != nil {
		return
	}
	documentRegions.Lock()
	effects, err := region.channel.snapshotTaken(seq, text, failure)
	documentRegions.Unlock()
	if err != nil {
		logError("document stream", err.Error())
		return
	}
	applyChannel(document, effects)
}

// SetDocumentMessage sets the receiver of the messages of a plugin document of document.
func (implementation) SetDocumentMessage(document unsafe.Pointer, message func(string)) error {
	region, err := regionOf(pointerWindow(document), "the message receiver")
	if err != nil {
		return err
	}
	documentRegions.Lock()
	region.message = message
	documentRegions.Unlock()
	return nil
}

// SetDocumentStream sets the receiver of the streams of document.
func (implementation) SetDocumentStream(document unsafe.Pointer, stream func(string)) error {
	region, err := regionOf(pointerWindow(document), "the stream receiver")
	if err != nil {
		return err
	}
	documentRegions.Lock()
	region.stream = stream
	documentRegions.Unlock()
	return nil
}

// SetDocumentEvent sets the receiver of the events of document.
func (implementation) SetDocumentEvent(document unsafe.Pointer, event func(string)) error {
	region, err := regionOf(pointerWindow(document), "the event receiver")
	if err != nil {
		return err
	}
	documentRegions.Lock()
	region.event = event
	documentRegions.Unlock()
	return nil
}

// SetDocumentStreamOn turns the stream "elements" or "requests" of document on or off; false for another stream or a closed region.
func (implementation) SetDocumentStreamOn(document unsafe.Pointer, stream string, on bool) bool {
	window := pointerWindow(document)
	region, err := regionOf(window, "the stream switch")
	if err != nil {
		return false
	}
	documentRegions.Lock()
	effects, known := region.channel.switchStream(stream, on)
	documentRegions.Unlock()
	if known {
		applyChannel(window, effects)
	}
	return known
}

// AckDocumentStream acknowledges the element snapshot seq of document; false for a seq that was not sent or a closed region.
func (implementation) AckDocumentStream(document unsafe.Pointer, seq uint64) bool {
	window := pointerWindow(document)
	region, err := regionOf(window, "the stream acknowledgement")
	if err != nil {
		return false
	}
	documentRegions.Lock()
	effects, err := region.channel.acknowledge(seq)
	url := region.state.url
	documentRegions.Unlock()
	if err != nil {
		logError("document stream", fmt.Sprintf("%v of %s", err, url))
		return false
	}
	applyChannel(window, effects)
	return true
}

// postDocument posts the JSON value text to the plugin document of document, false when its current document is none.
func postDocument(document unsafe.Pointer, value string) (bool, error) {
	window := pointerWindow(document)
	region, err := regionOf(window, "the post")
	if err != nil {
		return false, err
	}
	documentRegions.Lock()
	url, plugin := region.state.url, region.plugin
	documentRegions.Unlock()
	if !pluginDocument(url, plugin) {
		return false, nil
	}
	core, err := documentCore(region)
	if err != nil || core == 0 {
		return false, err
	}
	defer comCall(core, slotRelease)
	text, err := postScript(value)
	if err != nil {
		return false, err
	}
	script, err := sys.UTF16PtrFromString(text)
	if err != nil {
		return false, err
	}
	handler := newHandler(handlerVtables().valued, func(result, _ uintptr) {
		if failedResult(result) {
			reason, err := json.Marshal(map[string]string{"error": "post failed: " + resultError("ExecuteScript", result).Error()})
			if err == nil {
				applyChannel(window, []channelEffect{{kind: effectMessage, text: string(reason)}})
			}
		}
	})
	defer comCall(handler, slotRelease)
	if result := comCall(core, webviewExecuteScript, uintptr(unsafe.Pointer(script)), handler); failedResult(result) {
		return false, resultError("document post", result)
	}
	return true, nil
}

// PostDocument posts the JSON value text to the plugin document of document; a refusal writes its reason to standard error.
func (implementation) PostDocument(document unsafe.Pointer, value string) bool {
	posted, err := postDocument(document, value)
	if err != nil {
		reportDocument(err)
		return false
	}
	return posted
}

// The vtable slots of ICoreWebView2_8 (WebView2.h, verified with webview2-com-sys 0.39.1).
const (
	webview8GetIsMuted                = 83
	webview8GetIsDocumentPlayingAudio = 87
)

var iidWebview8 = sys.GUID{Data1: 0xe9632730, Data2: 0x6e1e, Data3: 0x43ab, Data4: [8]byte{0xb7, 0xb8, 0x7b, 0x2c, 0x9e, 0x62, 0xe0, 0x94}}

// queryReply is the reply of the query of the memory saver: whether the web view plays audible sound, whether a frame captures, and
// whether a frame holds a form flag.
func queryReply(media bool, channel *documentChannel) string {
	return fmt.Sprintf(`{"media":%t,"capture":%t,"form":%t}`, media, channel.captured(), channel.edited())
}

// documentPlaying is whether core plays audible sound and is not muted (ICoreWebView2_8).
func documentPlaying(core uintptr) (bool, error) {
	core8, err := queryInterface(core, &iidWebview8, "ICoreWebView2_8")
	if err != nil {
		return false, err
	}
	defer comCall(core8, slotRelease)
	audio, audioRead := comFlag(core8, webview8GetIsDocumentPlayingAudio)
	muted, mutedRead := comFlag(core8, webview8GetIsMuted)
	if !audioRead || !mutedRead {
		return false, errors.New("document audio: the audio state could not be read")
	}
	return audio && !muted, nil
}

// QueryDocument answers the query of the memory saver of document with {media, capture, form}, or {error} for a closed region or a web
// view that does not answer.
func (implementation) QueryDocument(document unsafe.Pointer, reply func(value string)) {
	region, err := regionOf(pointerWindow(document), "document query")
	if err != nil {
		reply(`{"error":"the document region is closed"}`)
		return
	}
	core, err := documentCore(region)
	media := false
	if err == nil && core != 0 {
		media, err = documentPlaying(core)
		comCall(core, slotRelease)
	}
	if err != nil {
		// default: a map of one string always marshals.
		text, _ := json.Marshal(map[string]string{"error": err.Error()})
		reply(string(text))
		return
	}
	documentRegions.Lock()
	text := queryReply(media, &region.channel)
	documentRegions.Unlock()
	reply(text)
}

// boxesEvaluation returns the parameters of Runtime.evaluate of the box query in the context of the world of the main frame: the box
// script with selector and properties as JSON literals, so the plugin passes no code.
func boxesEvaluation(selector, properties string, context int64) string {
	literal := func(text string) string {
		// default: a string always marshals.
		value, _ := json.Marshal(text)
		return string(value)
	}
	expression := "(() => { const selector = " + literal(selector) + "; const properties = " + literal(properties) + "; " + boxesScript +
		" })()"
	// default: a map of a string, a number and a boolean always marshals.
	text, _ := json.Marshal(map[string]any{"expression": expression, "contextId": context, "returnByValue": true})
	return string(text)
}

// errorReply is the reply of an error.
func errorReply(failure string) string {
	// default: a map of one string always marshals.
	text, _ := json.Marshal(map[string]string{"error": failure})
	return string(text)
}

// BoxDocument measures the elements of the main frame of document that match selector with the named CSS properties; reply receives the
// JSON text of the box script, or {error}.
func (implementation) BoxDocument(document unsafe.Pointer, selector, properties string, reply func(value string)) {
	region, err := regionOf(pointerWindow(document), "document boxes")
	if err != nil {
		reply(errorReply("the document region is closed"))
		return
	}
	if selector == "" {
		reply(errorReply("selector must not be empty"))
		return
	}
	documentRegions.Lock()
	context, has := region.world.context()
	shown := region.channel.shown()
	documentRegions.Unlock()
	core, err := documentCore(region)
	if err != nil {
		reply(errorReply(err.Error()))
		return
	}
	if core == 0 || !has || !shown {
		if core != 0 {
			comCall(core, slotRelease)
		}
		reply(errorReply("the document region shows no page"))
		return
	}
	defer comCall(core, slotRelease)
	answered := false
	answer := func(text string) {
		if !answered {
			answered = true
			reply(text)
		}
	}
	err = callProtocol(core, "", "Runtime.evaluate", boxesEvaluation(selector, properties, context), func(result string, failure error) {
		if failure != nil {
			answer(errorReply(failure.Error()))
			return
		}
		text, err := evaluatedText(result)
		switch {
		case errors.Is(err, errNoText):
			answer(errorReply("box query returned a value that is not JSON text"))
		case err != nil:
			answer(errorReply(err.Error()))
		default:
			answer(text)
		}
	})
	if err != nil {
		answer(errorReply(err.Error()))
	}
}

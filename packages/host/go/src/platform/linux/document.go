//go:build linux

package linux

// The document regions and the views of the surfaces, the core root and the view import map of the native view handler
// (host_api_document.h). The library runs each operation on the main thread and answers through the callbacks of
// callback_handlers.go with the handle that the call took.

import (
	"errors"
	"fmt"
	"os"
	"sync"
	"unsafe"

	handles "github.com/soksak-app/core/packages/host/go/src/callback"
	"github.com/soksak-app/core/packages/host/go/src/platform"
)

var (
	coreRootSet                    func(context uintptr)
	coreRootBufferCreate           func(length uintptr) unsafe.Pointer
	mainSpViewImportMapSet         func(text string)
	documentCreate                 func(surface unsafe.Pointer, store, folder, plugin, label string, channel *byte, sharesProcess bool, context uintptr) unsafe.Pointer
	mainSpDocumentLastError        func() *byte
	documentSetMessage             func(document unsafe.Pointer, context uintptr)
	documentSetStream              func(document unsafe.Pointer, context uintptr)
	documentSetEvent               func(document unsafe.Pointer, context uintptr)
	documentSetViewMessage         func(document unsafe.Pointer, context uintptr)
	documentSetViewEnded           func(document unsafe.Pointer, context uintptr)
	documentSetViewResponsiveness  func(document unsafe.Pointer, context uintptr)
	documentAddScript              func(document unsafe.Pointer, source string)
	documentQuery                  func(document unsafe.Pointer, context uintptr)
	documentBoxes                  func(document unsafe.Pointer, selector, properties string, context uintptr)
	documentCapture                func(document unsafe.Pointer, options, path string, context uintptr)
	documentBinaryTake             func(document unsafe.Pointer, id string, bytes *unsafe.Pointer, length *uintptr) *byte
	documentBinaryPut              func(document unsafe.Pointer, bytes *byte, length uintptr, contentType string, id *byte) *byte
	mainSpDocumentLoad             func(document unsafe.Pointer, url string) bool
	mainSpDocumentZoom             func(document unsafe.Pointer, zoom float64) bool
	mainSpDocumentGo               func(document unsafe.Pointer, action, offset int32) bool
	mainSpDocumentStreamOn         func(document unsafe.Pointer, stream string, on bool) bool
	mainSpDocumentStreamAck        func(document unsafe.Pointer, seq uint64) bool
	mainSpDocumentPost             func(document unsafe.Pointer, json string) bool
	mainSpDocumentPlace            func(document unsafe.Pointer, left, top, right, bottom float64, visible bool)
	mainSpDocumentBackground       func(document unsafe.Pointer, enabled bool)
	mainSpDocumentAppearance       func(document unsafe.Pointer, dark bool)
	mainSpDocumentClose            func(document unsafe.Pointer)
	mainSpDocumentInteractionState func(document unsafe.Pointer) *byte
	mainSpDocumentRestore          func(document unsafe.Pointer, state string) *byte
)

func init() {
	bind("coreRootSet", &coreRootSet)
	bind("coreRootBufferCreate", &coreRootBufferCreate)
	bind("main_sp_view_import_map_set", &mainSpViewImportMapSet)
	bind("documentCreate", &documentCreate)
	bind("main_sp_document_last_error", &mainSpDocumentLastError)
	bind("documentSetMessage", &documentSetMessage)
	bind("documentSetStream", &documentSetStream)
	bind("documentSetEvent", &documentSetEvent)
	bind("documentSetViewMessage", &documentSetViewMessage)
	bind("documentSetViewEnded", &documentSetViewEnded)
	bind("documentSetViewResponsiveness", &documentSetViewResponsiveness)
	bind("documentAddScript", &documentAddScript)
	bind("documentQuery", &documentQuery)
	bind("documentBoxes", &documentBoxes)
	bind("documentCapture", &documentCapture)
	bind("documentBinaryTake", &documentBinaryTake)
	bind("documentBinaryPut", &documentBinaryPut)
	bind("main_sp_document_load", &mainSpDocumentLoad)
	bind("main_sp_document_zoom", &mainSpDocumentZoom)
	bind("main_sp_document_go", &mainSpDocumentGo)
	bind("main_sp_document_stream_on", &mainSpDocumentStreamOn)
	bind("main_sp_document_stream_ack", &mainSpDocumentStreamAck)
	bind("main_sp_document_post", &mainSpDocumentPost)
	bind("main_sp_document_place", &mainSpDocumentPlace)
	bind("main_sp_document_background", &mainSpDocumentBackground)
	bind("main_sp_document_appearance", &mainSpDocumentAppearance)
	bind("main_sp_document_close", &mainSpDocumentClose)
	bind("main_sp_document_interaction_state", &mainSpDocumentInteractionState)
	bind("main_sp_document_restore", &mainSpDocumentRestore)
}

// The kinds of the receivers of a region: the state receiver of CreateDocument, the message, stream and event receivers, and the
// view message, view end and view responsiveness receivers of a view.
const (
	receiverChanged = iota
	receiverMessage
	receiverStream
	receiverEvent
	receiverViewMessage
	receiverViewEnded
	receiverViewResponsiveness
	receiverKinds
)

// documentReceivers holds the receiver handles of each region by kind. The library calls each receiver through the handle that its
// call passed, and CloseDocument deletes the handles of the region.
var documentReceivers = struct {
	sync.Mutex
	kept map[unsafe.Pointer]*[receiverKinds]handles.Handle
}{kept: map[unsafe.Pointer]*[receiverKinds]handles.Handle{}}

// keepReceiver records the receiver handle of kind for the region and deletes the handle that it replaces, which the library no
// longer calls.
func keepReceiver(document unsafe.Pointer, kind int, receiver handles.Handle) {
	documentReceivers.Lock()
	defer documentReceivers.Unlock()
	kept := documentReceivers.kept[document]
	if kept == nil {
		kept = &[receiverKinds]handles.Handle{}
		documentReceivers.kept[document] = kept
	}
	if kept[kind] != 0 {
		kept[kind].Delete()
	}
	kept[kind] = receiver
}

// releaseReceivers deletes the receiver handles of the region. A callback that runs holds its function, so a close during the
// callback does not end it.
func releaseReceivers(document unsafe.Pointer) {
	documentReceivers.Lock()
	defer documentReceivers.Unlock()
	kept := documentReceivers.kept[document]
	if kept == nil {
		return
	}
	for _, receiver := range kept {
		if receiver != 0 {
			receiver.Delete()
		}
	}
	delete(documentReceivers.kept, document)
}

// documentDelivered is the callback document_changed, document_message, document_stream, document_event and view_message: it
// gives the text of a region or a view to the receiver of the handle. The library holds the text during the call.
func documentDelivered(context uintptr, text *byte) {
	receive := handles.Handle(context).Value().(func(string))
	receive(goString(text))
}

// viewEnded is the callback view_ended: it tells the receiver of the handle that the WebContent process of its view ended.
func viewEnded(context uintptr) {
	ended := handles.Handle(context).Value().(func())
	ended()
}

// viewResponsiveness is the callback view_responsiveness: it gives the responsiveness notice of a view to the receiver of the
// handle.
func viewResponsiveness(context uintptr, responsive bool) {
	receive := handles.Handle(context).Value().(func(bool))
	receive(responsive)
}

// documentReplied is the callback document_queried, document_boxed and document_captured: it gives the one reply of a call to its
// receiver and deletes the handle of the call.
func documentReplied(context uintptr, text *byte) {
	handle := handles.Handle(context)
	reply := handle.Value().(func(string))
	handle.Delete()
	reply(goString(text))
}

// missingNativeCause is the cause that an error states when the native layer failed a creation without a cause.
const missingNativeCause = "the native layer stated no cause"

// CreateDocument creates a hidden document region in the surface, or a view when the options carry a view channel.
func (implementation) CreateDocument(surface unsafe.Pointer, options platform.DocumentOptions, changed func(state string)) (unsafe.Pointer, error) {
	for _, text := range []struct{ what, value string }{
		{"the data store directory", options.Directory},
		{"the plugin folder", options.Folder},
		{"the plugin id", options.Plugin},
		{"the process label", options.Label},
		{"the view channel", options.Channel},
	} {
		if err := withoutNul(text.what, text.value); err != nil {
			return nil, err
		}
	}
	var channel *byte
	if options.Channel != "" {
		// documentCreate copies the channel during the call, so the copy is freed after it.
		channel = strdup(options.Channel)
		if channel == nil {
			return nil, errors.New("no memory for the copy of the view channel")
		}
		defer free(unsafe.Pointer(channel))
	}
	receiver := handles.NewHandle(changed)
	document := documentCreate(surface, options.Directory, options.Folder, options.Plugin, options.Label, channel, options.SharesProcess, uintptr(receiver))
	if document == nil {
		// The library keeps no receiver of a region that it did not create.
		receiver.Delete()
		cause := goString(mainSpDocumentLastError())
		if cause == "" {
			cause = missingNativeCause
		}
		return nil, fmt.Errorf("cannot create a document view in this surface: %s", cause)
	}
	keepReceiver(document, receiverChanged, receiver)
	return document, nil
}

// refusedText writes the refusal of a text that a C text cannot carry to the application log, for an operation whose result is
// only a flag, and returns that flag.
func refusedText(err error) bool {
	fmt.Fprintf(os.Stderr, "error: document region: %v\n", err)
	return false
}

// LoadDocument opens an http, https, file or soksak address; it returns false for another address.
func (implementation) LoadDocument(document unsafe.Pointer, url string) bool {
	if err := withoutNul("the document address", url); err != nil {
		return refusedText(err)
	}
	return mainSpDocumentLoad(document, url)
}

// ZoomDocument sets the page zoom of the document. It returns false when the value is not a finite positive number.
func (implementation) ZoomDocument(document unsafe.Pointer, zoom float64) bool {
	return mainSpDocumentZoom(document, zoom)
}

// GoDocument runs back 0, forward 1, reload 2, stop 3 and the history entry 4, and returns whether it ran.
func (implementation) GoDocument(document unsafe.Pointer, action, offset int) bool {
	return mainSpDocumentGo(document, int32(action), int32(offset))
}

// TakeDocumentBinary takes the bytes that the binary store of the document keeps under id, and releases the id. The copy that the
// native layer makes is freed here. The error is the text of the native layer.
func (implementation) TakeDocumentBinary(document unsafe.Pointer, id string) ([]byte, error) {
	if err := withoutNul("the binary id", id); err != nil {
		return nil, err
	}
	var bytes unsafe.Pointer
	var length uintptr
	if refusal := documentBinaryTake(document, id, &bytes, &length); refusal != nil {
		return nil, errors.New(goString(refusal))
	}
	defer free(bytes)
	if length == 0 {
		return []byte{}, nil
	}
	return append([]byte(nil), unsafe.Slice((*byte)(bytes), length)...), nil
}

// PutDocumentBinary stores bytes with their content type in the binary store of the document under an id that the native layer
// mints, and returns the id. The error is the text of the native layer, whose copy is freed here.
func (implementation) PutDocumentBinary(document unsafe.Pointer, bytes []byte, contentType string) (string, error) {
	if err := withoutNul("the content type", contentType); err != nil {
		return "", err
	}
	var data *byte
	if len(bytes) > 0 {
		data = &bytes[0]
	}
	var id [33]byte
	if refusal := documentBinaryPut(document, data, uintptr(len(bytes)), contentType, &id[0]); refusal != nil {
		return "", errors.New(ownedText(refusal))
	}
	return goString(&id[0]), nil
}

// SetViewMessage receives the messages of the sok-view handler of a view as {"message": value} or {"error": reason}.
func (implementation) SetViewMessage(document unsafe.Pointer, message func(value string)) error {
	receiver := handles.NewHandle(message)
	documentSetViewMessage(document, uintptr(receiver))
	keepReceiver(document, receiverViewMessage, receiver)
	return nil
}

// SetViewEnded receives the end of the WebContent process of a view.
func (implementation) SetViewEnded(document unsafe.Pointer, ended func()) error {
	receiver := handles.NewHandle(ended)
	documentSetViewEnded(document, uintptr(receiver))
	keepReceiver(document, receiverViewEnded, receiver)
	return nil
}

// SetViewResponsiveness receives the responsiveness notices of the WebContent process of a view.
func (implementation) SetViewResponsiveness(document unsafe.Pointer, responsiveness func(responsive bool)) error {
	receiver := handles.NewHandle(responsiveness)
	documentSetViewResponsiveness(document, uintptr(receiver))
	keepReceiver(document, receiverViewResponsiveness, receiver)
	return nil
}

// AddDocumentScript adds a script that runs at document start in the page world of the main frame of the document, for each load
// from now on. The library copies the source.
func (implementation) AddDocumentScript(document unsafe.Pointer, source string) error {
	if err := withoutNul("the document script", source); err != nil {
		return err
	}
	documentAddScript(document, source)
	return nil
}

// SetDocumentEvent receives the native events of the region.
func (implementation) SetDocumentEvent(document unsafe.Pointer, event func(value string)) error {
	receiver := handles.NewHandle(event)
	documentSetEvent(document, uintptr(receiver))
	keepReceiver(document, receiverEvent, receiver)
	return nil
}

// SetDocumentMessage receives the messages of plugin documents as {"message": value} or {"error": reason}.
func (implementation) SetDocumentMessage(document unsafe.Pointer, message func(value string)) error {
	receiver := handles.NewHandle(message)
	documentSetMessage(document, uintptr(receiver))
	keepReceiver(document, receiverMessage, receiver)
	return nil
}

// SetDocumentStream receives the stream messages of the document as {"stream", "message"}.
func (implementation) SetDocumentStream(document unsafe.Pointer, stream func(value string)) error {
	receiver := handles.NewHandle(stream)
	documentSetStream(document, uintptr(receiver))
	keepReceiver(document, receiverStream, receiver)
	return nil
}

// SetDocumentStreamOn turns the stream elements or requests on or off. It returns false for another stream or a closed document.
func (implementation) SetDocumentStreamOn(document unsafe.Pointer, stream string, on bool) bool {
	if err := withoutNul("the stream name", stream); err != nil {
		return refusedText(err)
	}
	return mainSpDocumentStreamOn(document, stream, on)
}

// AckDocumentStream acknowledges the element snapshot seq. It returns false for a seq that native has not sent.
func (implementation) AckDocumentStream(document unsafe.Pointer, seq uint64) bool {
	return mainSpDocumentStreamAck(document, seq)
}

// PostDocument posts the JSON value json to the committed plugin document; false when there is none.
func (implementation) PostDocument(document unsafe.Pointer, json string) bool {
	if err := withoutNul("the posted JSON value", json); err != nil {
		return refusedText(err)
	}
	return mainSpDocumentPost(document, json)
}

// QueryDocument asks the region for its media, capture and form state; reply receives the JSON reply of native once.
func (implementation) QueryDocument(document unsafe.Pointer, reply func(value string)) {
	documentQuery(document, uintptr(handles.NewHandle(reply)))
}

// BoxDocument measures the elements of the region that match selector with the named CSS properties; reply receives the JSON
// reply of native once. A text that a C text cannot carry is refused in the reply form of native.
func (implementation) BoxDocument(document unsafe.Pointer, selector, properties string, reply func(value string)) {
	for _, text := range []struct{ what, value string }{{"selector", selector}, {"properties", properties}} {
		if err := withoutNul(text.what, text.value); err != nil {
			// default: a map of texts always writes; a refusal answers the fixed form of native, and nothing panics
			// (docs/spec/hosts.md#rules).
			refusal, marshalErr := platform.WriteJSON(map[string]string{"error": err.Error()})
			if marshalErr != nil {
				refusal = []byte(`{"error":"document boxes: the refusal is not JSON"}`)
			}
			reply(string(refusal))
			return
		}
	}
	documentBoxes(document, selector, properties, uintptr(handles.NewHandle(reply)))
}

// CaptureDocument writes the capture of the region as a PNG file at path, with options the JSON object of the capture options;
// reply receives the JSON reply of native once, as {path}, {frames, count} or {error}. A text that a C text cannot carry is
// refused with its error, and the native layer receives no call.
func (implementation) CaptureDocument(document unsafe.Pointer, options, path string, reply func(value string)) error {
	for _, text := range []struct{ what, value string }{{"the capture options", options}, {"the capture path", path}} {
		if err := withoutNul(text.what, text.value); err != nil {
			return err
		}
	}
	documentCapture(document, options, path, uintptr(handles.NewHandle(reply)))
	return nil
}

// DocumentInteractionState returns the session state of the region as base64, empty when the region has loaded nothing; ok is
// false for a closed region.
func (implementation) DocumentInteractionState(document unsafe.Pointer) (string, bool) {
	state := mainSpDocumentInteractionState(document)
	if state == nil {
		return "", false
	}
	return ownedText(state), true
}

// RestoreDocument restores the base64 session state into a region that has loaded nothing; the error is the refusal of native.
func (implementation) RestoreDocument(document unsafe.Pointer, state string) error {
	if err := withoutNul("the interactionState", state); err != nil {
		return err
	}
	if refusal := mainSpDocumentRestore(document, state); refusal != nil {
		return errors.New(goString(refusal))
	}
	return nil
}

// PlaceDocument sets the document region with the CSS pixel insets of the native plane of its surface.
func (implementation) PlaceDocument(document unsafe.Pointer, left, top, right, bottom float64, visible bool) {
	mainSpDocumentPlace(document, left, top, right, bottom, visible)
}

// SetDocumentBackground blurs the document while a dialog is open.
func (implementation) SetDocumentBackground(document unsafe.Pointer, enabled bool) {
	mainSpDocumentBackground(document, enabled)
}

// SetDocumentAppearance sets the appearance that the document uses.
func (implementation) SetDocumentAppearance(document unsafe.Pointer, dark bool) {
	mainSpDocumentAppearance(document, dark)
}

// CloseDocument removes the document region and deletes the handles of its receivers.
func (implementation) CloseDocument(document unsafe.Pointer) {
	mainSpDocumentClose(document)
	releaseReceivers(document)
}

// coreRoot is the resolver of the core root. The application sets one at its start, and it stays for the process.
var coreRoot struct {
	sync.Mutex
	resolve platform.CoreRootResolver
}

// SetCoreRoot registers the resolver of the core root; a second registration is refused.
func (implementation) SetCoreRoot(resolve platform.CoreRootResolver) error {
	coreRoot.Lock()
	defer coreRoot.Unlock()
	if coreRoot.resolve != nil {
		return errors.New("the core root resolver is already set")
	}
	coreRoot.resolve = resolve
	// The callback reads the one resolver of the process, so the context names nothing.
	coreRootSet(0)
	return nil
}

// SetViewImportMap sets the view import map of the native view handler, which copies the text.
func (implementation) SetViewImportMap(text string) error {
	if err := withoutNul("the view import map", text); err != nil {
		return err
	}
	mainSpViewImportMapSet(text)
	return nil
}

// coreRootServe is the callback core_root_serve: it answers one request of the core root of a view with the resolver of
// SetCoreRoot. It copies the file into a core root buffer (coreRootBufferCreate), which the native scheme releases while it sends
// the file, and gives a copy of the content type that native code frees. It returns false for a path that the resolver does not
// serve.
func coreRootServe(_ uintptr, plugin, urlPath *byte, bytes *unsafe.Pointer, length *uintptr, contentType **byte) bool {
	coreRoot.Lock()
	resolve := coreRoot.resolve
	coreRoot.Unlock()
	if resolve == nil {
		fmt.Fprintln(os.Stderr, "error: core root: a view requested the core root before the resolver was set")
		return false
	}
	path := goString(urlPath)
	data, kind, found := resolve(goString(plugin), path)
	if !found {
		return false
	}
	if err := withoutNul("the content type of "+path, kind); err != nil {
		fmt.Fprintf(os.Stderr, "error: core root: %v\n", err)
		return false
	}
	kindCopy := strdup(kind)
	if kindCopy == nil {
		fmt.Fprintf(os.Stderr, "error: core root: %s: the content type cannot be copied\n", path)
		return false
	}
	// The library writes a buffer that it cannot allocate to the application log.
	buffer := coreRootBufferCreate(uintptr(len(data)))
	if buffer == nil {
		free(unsafe.Pointer(kindCopy))
		return false
	}
	copy(unsafe.Slice((*byte)(buffer), len(data)), data)
	*bytes = buffer
	*length = uintptr(len(data))
	*contentType = kindCopy
	return true
}

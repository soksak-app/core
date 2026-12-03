//go:build linux

package linux

// The callback tables of the host (host_callbacks.h): one function for each entry of `SP_HOST_CALLBACKS` and
// `SP_HOST_DIAGNOSTIC_CALLBACKS`, in the order of the header, which callback_handlers_test checks against the header. purego makes
// a C function of each Go function once; the library copies the table.
//
// An entry whose operation this package calls is handled by that operation. Every other entry belongs to an operation that
// returns "not implemented on linux" before it calls the library, so the library never delivers it; an arrival is a defect of the
// binding, and its function ends the process with the name of the entry, as the library ends it for a call of an operation that
// it does not implement.

import (
	"unsafe"

	"github.com/ebitengine/purego"
)

// callback is one entry of a callback table: its name in the header and the Go function with the C signature of the entry.
type callback struct {
	name     string
	function any
}

// callbacks are the entries of SP_HOST_CALLBACKS in the order of the header.
var callbacks = []callback{
	{"native_committed", func(uint64, *byte) { abortArrival("native_committed") }},
	{"native_terminated", func(uint64) { abortArrival("native_terminated") }},
	{"native_message", func(uint64, *byte) { abortArrival("native_message") }},
	{"file_dropped", fileDropped},
	{"file_drop_released", fileDropReleased},
	{"image_released", func(uintptr, uint64, uint64, int32) { abortArrival("image_released") }},
	{"image_changed", func(uintptr, *byte) { abortArrival("image_changed") }},
	{"native_start_page_ready", startPageReady},
	{"native_layout_ready", layoutReady},
	{"native_presentation_done", presentationDone},
	{"native_join_ended", joinEnded},
	{"native_drawn_done", drawnDone},
	{"native_settled_present", settledPresent},
	{"native_settled_present_ended", settledPresentEnded},
	{"native_layout_started", layoutStartedCallback},
	{"native_layout_ended", layoutEndedCallback},
	{"native_settled_done", settledDone},
	{"notification_event", notificationEvent},
	{"quit_request", quitRequested},
	{"native_ui_run", uiRun},
	{"native_responder_changed", observationChanged},
	{"native_cursor_changed", observationChanged},
	{"native_sheet_changed", observationChanged},
	{"native_dialog_requested", func(uintptr, uint64, *byte) { abortArrival("native_dialog_requested") }},
	{"native_dialog_answered", func(uintptr, *byte) { abortArrival("native_dialog_answered") }},
	{"native_fullscreen_done", func(uintptr, int32, *byte) { abortArrival("native_fullscreen_done") }},
	{"surface_pressed", func(uintptr, unsafe.Pointer) { abortArrival("surface_pressed") }},
	{"surface_point", func(uintptr, int32, float64, float64) { abortArrival("surface_point") }},
	{"input_delivered", inputDelivered},
	{"input_activated", inputActivated},
	{"document_changed", func(uintptr, *byte) { abortArrival("document_changed") }},
	{"document_message", func(uintptr, *byte) { abortArrival("document_message") }},
	{"view_message", func(uintptr, *byte) { abortArrival("view_message") }},
	{"view_ended", func(uintptr) { abortArrival("view_ended") }},
	{"view_responsiveness", func(uintptr, bool) { abortArrival("view_responsiveness") }},
	{"document_stream", func(uintptr, *byte) { abortArrival("document_stream") }},
	{"core_root_serve", coreRootServe},
	{"document_queried", func(uintptr, *byte) { abortArrival("document_queried") }},
	{"document_boxed", func(uintptr, *byte) { abortArrival("document_boxed") }},
	{"document_captured", func(uintptr, *byte) { abortArrival("document_captured") }},
	{"document_event", func(uintptr, *byte) { abortArrival("document_event") }},
	{"memory_pressure", memoryPressureReported},
	{"dock_new_window", func() { abortArrival("dock_new_window") }},
	{"mouse_buttons_changed", mouseButtonsChanged},
	{"appearance_changed", appearanceChanged},
}

// table makes the C function of each entry and returns their addresses in the order of the entries. purego keeps each function
// for the life of the process, as the library requires.
func table(entries []callback) []uintptr {
	addresses := make([]uintptr, len(entries))
	for index, entry := range entries {
		addresses[index] = purego.NewCallback(entry.function)
	}
	return addresses
}

// installCallbacks installs the table of SP_HOST_CALLBACKS.
func installCallbacks() error {
	addresses := table(callbacks)
	return installed("native callbacks", callbacksInstall(unsafe.Pointer(&addresses[0])))
}

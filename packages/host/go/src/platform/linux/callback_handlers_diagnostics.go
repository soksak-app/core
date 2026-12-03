//go:build linux && diagnostics

package linux

// The diagnostic callback table of the host (SP_HOST_DIAGNOSTIC_CALLBACKS of host_callbacks.h), which a diagnostic build installs
// at the start of the library after the table of callback_handlers.go.

import "unsafe"

var diagnosticCallbacksInstall func(table unsafe.Pointer) *byte

func init() {
	bind("sp_host_diagnostic_callbacks_install", &diagnosticCallbacksInstall)
	nativeProfiles = append(nativeProfiles, installDiagnosticCallbacks)
}

// diagnosticCallbacks are the entries of SP_HOST_DIAGNOSTIC_CALLBACKS in the order of the header.
var diagnosticCallbacks = []callback{
	{"native_input_source_adopted", func(uintptr, *byte) { abortArrival("native_input_source_adopted") }},
	{"window_objects_counted", func(uintptr, int64, int64, int64, bool) { abortArrival("window_objects_counted") }},
	{"page_objects_counted", func(uintptr, int64, int64, *byte) { abortArrival("page_objects_counted") }},
	{"delivered_notifications", func(uintptr, *byte) { abortArrival("delivered_notifications") }},
	{"input_reference_reply", func(uintptr, *byte, *byte) { abortArrival("input_reference_reply") }},
	{"process_exit_answered", func(uintptr, bool) { abortArrival("process_exit_answered") }},
	{"capture_answered", captureAnswered},
}

// installDiagnosticCallbacks installs the table of SP_HOST_DIAGNOSTIC_CALLBACKS.
func installDiagnosticCallbacks() error {
	addresses := table(diagnosticCallbacks)
	return installed("native diagnostic callbacks", diagnosticCallbacksInstall(unsafe.Pointer(&addresses[0])))
}

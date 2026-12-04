//go:build windows

package windows

// The records of the Windows platform. Windows has no native library, so the platform code of the host is the native layer of
// Windows (docs/spec/logging.md#writers): it stores a failure or a note as the event `native.record.<level>` with `where` and
// `text`, as the native library of macOS and Linux stores them (sp_log_error and sp_log_info), so the event log holds them with the
// same name on every system.

import "github.com/soksak-app/core/packages/host/go/src/platform"

// logError stores a failure of the platform as native.record.error of where.
func logError(where, text string) {
	platform.RecordNative("error", "native.record.error", map[string]any{"where": where, "text": text})
}

// logInfo stores a note of the platform as native.record.info of where.
func logInfo(where, text string) {
	platform.RecordNative("info", "native.record.info", map[string]any{"where": where, "text": text})
}

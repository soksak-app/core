# Windows 58 classification (main bd02b6c1a7, 2026-12-09)

Total 58 = Rust hosts 52 + Go hosts 6. The Windows session's claim that all 58 are tauriv2/gpuikit is wrong.

## A. Rust hosts (52): the case is declared only in tests/support/platform/{darwin,linux}; no Windows test declares it
Both tauriv2 and gpuikit (24 cases x2):
- cli.process-wait.signal-ends-the-wait
- cli.setup.refuses-a-read-only-volume
- clipboard.view.persist-png-takes-binary
- clipboard.view.read-png-puts-binary
- diagnostics.input-reference.rejects-nul
- diagnostics.layout-trace.native-record-names-its-commit
- diagnostics.layout-trace.unknown-commit-path-fails
- documents.binary.view-errors
- documents.binary.view-put-mints-id
- documents.binary.view-take-releases-id
- endpoint.input.interruption
- endpoint.input.resize-edge-refusal
- host.document.creation-error-states-the-cause
- host.stall.recorded-without-a-check
- host.stall.waiting-run-loop-takes-no-heartbeat
- input.pointer.attributes-the-press-to-the-view-it-reached
- platform.process.exit-signal-names-the-signal
- platform.process.output-end-ends-the-reads
- platform.process.started-program-receives-its-name
- platform.windows.watch.change-creation-removal-is-delivered
- sidecars.end.names-the-system-error-by-its-number
- sidecars.end.refuses-a-group-id-out-of-range
- view.overlays.native-mask-values
- window-close.layout.cancelled-in-close-step
tauriv2 only: document-callback.retirement-keeps-active-callback-alive, endpoint.transport.closing-a-disconnected-connection-succeeds
gpuikit only: application.framework.window-events-are-port-events, gpuikit.service.main-thread-step-opens-a-window

## B. Go hosts (6)
- wailsv3+mygo: platform/windows/child_process_test.go:23 TestGroupChild declares no contract case
- wailsv3+mygo: platform/windows/surface_test.go:441 TestTheTestExecutableMakesLayeredChildWindows declares no contract case
- wailsv3+mygo: platform.windows.file-mode.access-list-mapping is declared only in Rust src/platform/windows/file_mode_test.rs; no Go test

## Note on the script defect
Counting a darwin-only Go test as a Windows declaration hides missing Windows declarations; it cannot create any of these 58. After the fix the count can only stay or grow (Go side).

## Verification (on origin/main)
All 28 Rust case names were searched with git grep. Each is declared only under platform/darwin or platform/linux folders
(host/rust tests/support, host/gpuikit tests, sok/rust), or not in Rust at all:
platform.windows.watch.change-creation-removal-is-delivered is declared only in Go
(host/go/tests/platform/windows/system/file_watch_test.go). check-host-files.mjs:2017 already records this gap.
So group A is a real gap in the Windows Rust tests, not a miscount by the checker.

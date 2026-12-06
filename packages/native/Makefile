# Shared native library for macOS and Linux.
#
# On Linux, make builds the sources in src/platform/linux/ into the shared object build/libsoksak-linux.so on GTK 3, WebKitGTK 4.1
# and X11, and generates build/soksak-linux.pc in the same way as soksak-darwin.pc (the Linux rules at the end of this file):
#
#   make          build/libsoksak-linux.so, build/soksak-linux.pc
#   make test     runs the checks of tests/platform/linux/ one at a time on one Xvfb display that the display run starts and ends
#   make repeat TEST=<name>_test COUNT=<n> [PARALLEL=<copies>]
#   make repeat-suite COUNT=<n>
#                 repeat one check or all checks on one Xvfb display, as the macOS targets of the same names do
#
# The rest of this comment describes the macOS targets.
#
# Builds the shared sources in src/platform/darwin/ into one static library and generates soksak-darwin.pc so that the applications
# that use it find the header and library locations through pkg-config. The locations are absolute paths of the build
# directory. Every build regenerates the content and rewrites the file only when the content changes, so moving the
# workspace points the file at the new location and leaving it in place keeps the file unchanged.
#
#   make          build/libsoksak-darwin.a, build/soksak-darwin.pc, build/sok-swap-bundle
#   make build-swap-bundle  build/sok-swap-bundle, which installs an application bundle with one rename
#   make test             runs the checks for input injection, the emulated activation, mouse button observation, window state, window button layout,
#                         title bar height display inside a layout transaction, the start transaction of a re-read, display wait,
#                         webview focus, the web inspector, overlapping webview input, view focus,
#                         document region, image region, release of a closed window, and window object count.
#                         It does not activate the application
#   make test-app-activation  runs the overlapping webview input check through the local monitor of an application that is
#                         really active, the fullscreen check, the Korean input method composition check of the image region and the
#                         input source restoration on the system.
#                         It activates the application and takes the focus
#   make benchmark        measures the calling thread cost of one record (the current text record and the event ring). It prints numbers and asserts nothing
#   make benchmark-document
#                         measures the WebContent footprint and the state report bytes of a document region whose page changes a tree of 2000
#                         elements, at 0, 1000, 5000 and 10000 changes. It prints numbers and asserts nothing
#   make benchmark-page-layers
#                         measures the graphics footprint of the WebContent process of the main web view for six layer variants of
#                         the workbench page in a 1200×760 window (opaque, transparent with the fixed background, the paint clip, the
#                         rail overlay, a spinner, and no isolation), the median of three loads of each, and the difference of each
#                         to the baseline in window buffers.
#                         It prints numbers and asserts nothing
#   make benchmark-occlusion
#                         prints the occlusion state and document.visibilityState of a window A with a web view that a
#                         window B covers fully: A at the top-left corner of the visible frame or away from it, B titled or
#                         borderless, with or without shadows, B the visible frame, the frame of A, or A grown by 20 to 96
#                         points. It orders both windows front without activating the application and asserts nothing
#   make test-pressure    runs the memory pressure check of the document region and of a plain web view. It raises the memory pressure
#                         of the system through memory_pressure, which needs the sudoers rule for /usr/bin/memory_pressure. It asserts
#                         the response of the region and refuses to judge when the 1-minute load is above 20. It prints the footprint
#                         and vmmap malloc zone rows and the collection state of the released array before and after the pressure
#   make benchmark-view-processes [COUNT=<n,n,...>]
#                         measures N plugin views of one window (default N = 1,5,10,20,40), each loading the same local page, in two
#                         variants: the default WebKit process assignment, and each view forced into its own WebContent process by
#                         _WKNavigationActionPolicyAllowInNewProcess. It prints the distinct process count, the total and the
#                         per-process footprint, and the time until every navigation finishes. After the views close, it prints
#                         the processes that exit within 10 seconds and the retained processes that stay alive, with their
#                         footprint, and then the reuse of the retained processes by a fresh set of views. It sends no signal to
#                         a WebContent process. It fails when a navigation does not finish within its limit, or when a WebContent
#                         process that the benchmark retained still exists after the benchmark exits
#   make benchmark-site-cost [RUNS=<count>]
#                         measures each site of the fixed list of tests/platform/darwin/support/site_cost.m in a document region, with RUNS (at
#                         least 5, the default) runs of each site, each run in its own process. It prints each run and, per site, the
#                         median, quartiles and interquartile range of the memory increase of the WebContent, GPU and network processes
#                         over a baseline without the tab, the CPU at rest and in the background, the load time and the input delay. It
#                         needs the network and a window on the visible screen, takes about two minutes per run, prints numbers and
#                         asserts nothing
#   make benchmark-region-cost [URL=<address>] [LONG=<minutes>] [VARIANTS=<name,name>] [RELOAD=<count>] [COLLECTION=<minutes>] [PRESSURE=<level>]
#                         loads an address (default https://www.google.com/) in a 1200×760 window with a 1180×400 region in the
#                         variants of tests/platform/darwin/region_cost_benchmark.m (plain web views with one setting each, a document region with no
#                         stream, and a document region with the element and request streams acknowledged). It prints the footprint
#                         total, WebKit malloc, graphics and JS JIT of each WebContent process at 10 and 60 seconds, the differences
#                         of each variant to U (the plain web view with the region's user agent), and the footprint and vmmap rows of
#                         the graphics and malloc allocations of R and U. It prints numbers and asserts nothing.
#                         With LONG (at least 6 minutes) it runs only U and S at the same time, each in its own window, both
#                         ordered front without activating the application. Each minute after the loads it prints a line per
#                         variant with the footprint total, the MALLOC dirty bytes, the WebKit malloc dirty bytes, and the graphics
#                         and JS JIT dirty bytes. At the end it prints the least-squares slope of the total in megabytes per minute
#                         over minutes 5 to LONG for U and S, and the difference S-U. It prints numbers and asserts nothing.
#                         VARIANTS (for example U,V1,V2,V3) measures only the named variants of the table. With RELOAD it runs U
#                         and then S, or the variants of VARIANTS, reloads the address RELOAD times in each (15 seconds apart), and
#                         prints the footprint total, MALLOC_SMALL, WebKit malloc, the load times and the heap counts of Text, HTMLDocument, CSSFontAccessor and NSCTFont after the first load,
#                         after the reloads, and after a simulated memory pressure level PRESSURE (warn, the default, or critical)
#                         set with sudo -n memory_pressure -S for 10 seconds
#                         With COLLECTION (at least 2 minutes) it runs U, R and S at the same time, each in a window ordered front
#                         without activating the application, and prints the load averages and, per variant, the footprint total,
#                         WebKit malloc and the heap counts of Text, HTMLDocument and the JSC:: classes every 2 minutes, and again
#                         after a simulated warn memory pressure of 10 seconds
#   make benchmark-webview-resize-cadence
#                         measures source ResizeObserver-to-next-rAF cadence during 48 display-paced root-view resizes
#                         from an observed 300×200 source baseline, and gates intervals after the first pulse response
#                         at 35 ms; the baseline interval and first-pulse response latency are not gated
#   make repeat TEST=<name>_test COUNT=<n>
#                         runs one check of the test target n times in a row and reports the run number and the system load at the first failure
#   make test-app-activation-backspace-repeat COUNT=<n>
#                         runs the focused ABC-baseline eight-k, Backspace and Space activation target in separate processes, stopping at the first failure
#   make test-ime-source-restoration
#                         checks the input-source baseline setup and cleanup ordering with controlled callbacks; it does not activate
#   make repeat-suite COUNT=<n>
#                         runs the whole test target n times in a row and reports the run number and the system load at the first failure

SHELL := /bin/sh

SOURCES    := $(wildcard src/platform/darwin/*.m)
BUILD      := $(CURDIR)/build
# The process identity package, a sibling package of packages/, which the tests link.
PROCESS_IDENTITY := $(abspath $(CURDIR)/../process-identity)
PROCESS_IDENTITY_LIBRARY := $(PROCESS_IDENTITY)/lib/libsoksak-process-identity.a
OBJECTS    := $(SOURCES:src/platform/darwin/%.m=$(BUILD)/%.o)
LIBRARY    := $(BUILD)/libsoksak-darwin.a
MYGO_LIBRARY := $(BUILD)/mygo/libsoksak-darwin.dylib
HOST_CALLBACK_ABI_LIBRARY := $(BUILD)/libhost_callback_abi.dylib
HOST_CALLBACK_WORKER_LIBRARY := $(BUILD)/libhost_callback_worker.dylib
PKGCONFIG  := $(BUILD)/soksak-darwin.pc
# The tool that installs an application bundle with one rename (src/platform/darwin/tools/swap_bundle.m, docs/spec/hosts.md).
SWAP_BUNDLE := $(BUILD)/sok-swap-bundle
FRAMEWORKS := -framework Cocoa -framework WebKit -framework QuartzCore -framework CoreImage -framework IOSurface -framework Carbon -framework UserNotifications -lcompression -lz
# The minimum macOS version is 14.4; the newest API that the sources call, the display link of a window or a view
# (displayLinkWithTarget:selector: in capture.m and surface_layout.m), needs macOS 14.0. MACOS_MINIMUM of the Makefile of
# the repository declares that version once: that Makefile passes it, a make in this folder alone reads it, and this
# Makefile passes it to the process identity package.
# The same minimum version is also put in Cflags and Libs of the .pc so that the builds that use it compile and link
# with it.
ifeq ($(origin MACOS_MINIMUM),undefined)
MACOS_MINIMUM := $(shell sed -n 's/^MACOS_MINIMUM = //p' $(CURDIR)/../../Makefile)
endif
ifeq ($(MACOS_MINIMUM),)
$(error $(abspath $(CURDIR)/../../Makefile) declares no MACOS_MINIMUM = <macOS version>)
endif
MINIMUM    := -mmacosx-version-min=$(MACOS_MINIMUM)
# The architecture of the release platform darwin-arm64. Every clang call names it, so a make that runs as a translated
# process builds no part for another architecture.
ARCH       := arm64

CFLAGS     := -arch $(ARCH) -fblocks -fmodules -Wall -Werror -O2 $(MINIMUM)

.PHONY: build-host-callback-worker build-host-callback-abi build build-swap-bundle test test-app benchmark-site-cost test-capture-stop-intake test-app-activation test-app-virtual-ime test-app-input-reference-readiness test-app-activation-backspace test-app-activation-backspace-repeat build-ime-activation-target test-ime-cli test-app-activation-backspace-reference test-ime-source-restoration test-ime-wire-document benchmark benchmark-document benchmark-page-layers benchmark-occlusion benchmark-view-processes benchmark-region-cost benchmark-webview-resize-cadence build-test repeat repeat-suite clean pkgconfig-current

# The build and test targets build and run the implementation of the system that runs make; the Linux rules are at the end.
SYSTEM := $(shell uname -s)
.DEFAULT_GOAL := build

ifneq ($(SYSTEM),Linux)
build: $(LIBRARY) $(PKGCONFIG) $(SWAP_BUNDLE)
endif

build-swap-bundle: $(SWAP_BUNDLE)

$(SWAP_BUNDLE): src/platform/darwin/tools/swap_bundle.m Makefile | $(BUILD)
	@clang $(CFLAGS) $< -o $@

# Keep the dynamic artifact in its own directory so existing static consumers
# never change link mode through the linker's -l search order.
.PHONY: build-mygo
build-mygo: build $(MYGO_LIBRARY)

$(MYGO_LIBRARY): $(OBJECTS)
	@mkdir -p $(@D)
	@clang $(CFLAGS) -dynamiclib -install_name @rpath/libsoksak-darwin.dylib $(OBJECTS) $(FRAMEWORKS) -framework Network -o $@

$(BUILD)/%.o: src/platform/darwin/%.m $(wildcard include/*.h src/platform/darwin/*.h src/platform/darwin/private/*.h) Makefile | $(BUILD)
	@clang $(CFLAGS) -c $< -o $@

$(LIBRARY): $(OBJECTS)
	@rm -f $@
	@libtool -static -o $@ $(OBJECTS)

# The file content depends on the current location, so every build compares it. pkgconfig-current marks that this
# comparison is required.
$(PKGCONFIG): pkgconfig-current | $(BUILD)
	@printf '%s\n' \
	  'static_library=$(LIBRARY)' \
	  'dynamic_library=$(MYGO_LIBRARY)' \
	  'Name: soksak-darwin' \
	  'Description: Shared macOS window, webview, and surface layout code' \
	  'Version: 0.0.76' \
	  'Cflags: -I$(CURDIR)/include $(MINIMUM)' \
	  'Libs: -L$(BUILD) -lsoksak-darwin $(FRAMEWORKS) $(MINIMUM)' > $@.next
	@if cmp -s $@.next $@; then rm $@.next; else mv $@.next $@; fi

$(BUILD):
	@mkdir -p $@

# Every check links tests/platform/darwin/support/no_activation.m. A check that does not declare activation fails if the application
# is active when it exits.
$(PROCESS_IDENTITY_LIBRARY):
	@$(MAKE) -C $(CURDIR)/../process-identity MACOS_MINIMUM=$(MACOS_MINIMUM) build

# The worker consumer loads its own native state and uses the real framework lifecycle.
$(HOST_CALLBACK_WORKER_LIBRARY): tests/platform/darwin/host_callback_worker.m src/platform/darwin/host_callbacks.m src/platform/darwin/main_thread.m src/platform/darwin/signals.m $(wildcard include/*.h src/platform/darwin/*.h) Makefile | $(BUILD)
	@clang $(CFLAGS) -dynamiclib -I$(CURDIR)/include -I$(CURDIR)/src/platform/darwin tests/platform/darwin/host_callback_worker.m src/platform/darwin/host_callbacks.m src/platform/darwin/main_thread.m src/platform/darwin/signals.m -lobjc -o $@

build-host-callback-worker: $(HOST_CALLBACK_WORKER_LIBRARY)

# Isolated ABI fixture: no application bundle or production library is changed.
$(HOST_CALLBACK_ABI_LIBRARY): tests/platform/darwin/host_callback_abi.m src/platform/darwin/host_callbacks.m include/host_callbacks.h include/input_inject.h Makefile | $(BUILD)
	@clang $(CFLAGS) -dynamiclib -I$(CURDIR)/include -I$(CURDIR)/src/platform/darwin tests/platform/darwin/host_callback_abi.m src/platform/darwin/host_callbacks.m -o $@

build-host-callback-abi: $(HOST_CALLBACK_ABI_LIBRARY)

$(BUILD)/%_test: tests/platform/darwin/%_test.m tests/platform/darwin/support/no_activation.m $(LIBRARY) $(PROCESS_IDENTITY_LIBRARY) $(wildcard include/*.h src/platform/darwin/*.h src/platform/darwin/private/*.h tests/platform/darwin/support/*.h tests/platform/darwin/support/*.m)
	@clang $(CFLAGS) -I$(PROCESS_IDENTITY)/include -DVIEW_PAGE_CASES='"$(VIEW_PAGE_CASES)"' -I$(CURDIR)/include -I$(CURDIR)/src/platform/darwin -I$(CURDIR)/tests/platform/darwin $< tests/platform/darwin/support/event_wait.m tests/platform/darwin/support/no_activation.m tests/platform/darwin/support/records.m tests/platform/darwin/support/temporary_folder.m tests/platform/darwin/support/view_import_map.m -L$(BUILD) -lsoksak-darwin -L$(PROCESS_IDENTITY)/lib -lsoksak-process-identity $(FRAMEWORKS) -framework Network $(MINIMUM) -o $@

$(BUILD)/site_cost_test: tests/platform/darwin/site_cost_test.m tests/platform/darwin/support/site_cost.m tests/platform/darwin/support/site_cost.h tests/platform/darwin/support/no_activation.m | $(BUILD)
	@clang $(CFLAGS) -I$(CURDIR)/tests/platform/darwin $< tests/platform/darwin/support/site_cost.m tests/platform/darwin/support/no_activation.m -framework Foundation -framework AppKit -o $@

# A measurement tool is not a test. It prints numbers, asserts nothing, and is not part of the test target.
$(BUILD)/%_benchmark: tests/platform/darwin/%_benchmark.m tests/platform/darwin/support/event_wait.m tests/platform/darwin/support/event_wait.h tests/platform/darwin/support/temporary_folder.m tests/platform/darwin/support/temporary_folder.h $(LIBRARY) $(wildcard include/*.h src/platform/darwin/*.h src/platform/darwin/private/*.h)
	@clang $(CFLAGS) -I$(CURDIR)/include -I$(CURDIR)/src/platform/darwin -I$(CURDIR)/tests/platform/darwin $< tests/platform/darwin/support/event_wait.m tests/platform/darwin/support/temporary_folder.m -L$(BUILD) -lsoksak-darwin $(FRAMEWORKS) -framework Network $(MINIMUM) -o $@

$(BUILD)/site_cost_benchmark: tests/platform/darwin/site_cost_benchmark.m tests/platform/darwin/support/event_wait.m tests/platform/darwin/support/event_wait.h tests/platform/darwin/support/site_cost.m tests/platform/darwin/support/site_cost.h tests/platform/darwin/support/temporary_folder.m tests/platform/darwin/support/temporary_folder.h $(LIBRARY) $(wildcard include/*.h src/platform/darwin/*.h src/platform/darwin/private/*.h)
	@clang $(CFLAGS) -I$(CURDIR)/include -I$(CURDIR)/src/platform/darwin -I$(CURDIR)/tests/platform/darwin $< tests/platform/darwin/support/site_cost.m tests/platform/darwin/support/event_wait.m tests/platform/darwin/support/temporary_folder.m -L$(BUILD) -lsoksak-darwin $(FRAMEWORKS) -framework Network $(MINIMUM) -o $@

benchmark: $(BUILD)/event_ring_benchmark
	@$(BUILD)/event_ring_benchmark

benchmark-document: $(BUILD)/document_script_benchmark
	@$(BUILD)/document_script_benchmark

benchmark-page-layers: $(BUILD)/page_layers_benchmark
	@$(BUILD)/page_layers_benchmark

# The WebContent processes of document regions and their footprints (F196.9.3); ARGS passes --stall-record-after=<s> or
# --unanswered-region=<n>.
benchmark-document-processes: $(BUILD)/document_processes_benchmark
	@$(BUILD)/document_processes_benchmark $(ARGS)

benchmark-occlusion: $(BUILD)/occlusion_corner_benchmark
	@$(BUILD)/occlusion_corner_benchmark

benchmark-view-processes: $(BUILD)/view_processes_benchmark
	@rm -f $(BUILD)/view-processes.pids
	@$(BUILD)/view_processes_benchmark --pid-file $(BUILD)/view-processes.pids $(if $(COUNT),--counts $(COUNT))
	@leftover=0; while read pid; do if kill -0 $$pid 2>/dev/null; then echo "FAIL: WebContent process $$pid remains after the benchmark exits"; leftover=1; fi; done < $(BUILD)/view-processes.pids; test $$leftover -eq 0

# The address of the region cost benchmark: make benchmark-region-cost URL=https://example.com/
URL ?= https://www.google.com/
benchmark-region-cost: $(BUILD)/region_cost_benchmark
	@$(BUILD)/region_cost_benchmark $(if $(URL),"$(URL)") $(if $(LONG),--long $(LONG)) $(if $(VARIANTS),--variants $(VARIANTS)) $(if $(RELOAD),--reload $(RELOAD)) $(if $(COLLECTION),--collection $(COLLECTION)) $(if $(PRESSURE),--pressure $(PRESSURE))

# The cost of each site of the fixed list of tests/platform/darwin/support/site_cost.m: make benchmark-site-cost RUNS=5
RUNS ?= 5
benchmark-site-cost: $(BUILD)/site_cost_benchmark
	@$(BUILD)/site_cost_benchmark --runs $(RUNS)

# A check that includes the acceptance check body is rebuilt when that body changes.
$(BUILD)/capture_checker_test $(BUILD)/capture_file_checker_test $(BUILD)/capture_directory_checker_test: tests/platform/darwin/capture_test.m

# Notification Center accepts only processes started from a bundle, so the notification check also runs inside a
# bundle.
$(BUILD)/notifications_test.app/Contents/MacOS/notifications_test: $(BUILD)/notifications_test tests/platform/darwin/support/notifications_test.plist
	@mkdir -p $(dir $@)
	@cp tests/platform/darwin/support/notifications_test.plist $(BUILD)/notifications_test.app/Contents/Info.plist
	@cp $< $@

$(BUILD)/capture_file_checker_test: tests/platform/darwin/capture_test.m

$(BUILD)/capture_checker_test: tests/platform/darwin/capture_test.m

$(BUILD)/capture_stop_intake_test: src/platform/darwin/capture.m

$(BUILD)/capture_cleanup_test: src/platform/darwin/capture.m

$(BUILD)/capture_preparation_test: src/platform/darwin/capture.m

$(BUILD)/window_show_hold_test: src/platform/darwin/capture.m src/platform/darwin/window_reveal.m

$(BUILD)/capture_hold_error_test: src/platform/darwin/capture.m src/platform/darwin/window_reveal.m

$(BUILD)/capture_pressure_test: src/platform/darwin/capture.m src/platform/darwin/host_api_capture.m

$(BUILD)/capture_storage_test: src/platform/darwin/capture.m

$(BUILD)/capture_metadata_test: src/platform/darwin/capture.m

$(BUILD)/capture_resize_test: src/platform/darwin/capture.m

$(BUILD)/capture_covered_test: tests/platform/darwin/capture_covered_test.m tests/platform/darwin/support/event_wait.m tests/platform/darwin/support/temporary_folder.m $(BUILD)/libsoksak-darwin.a $(wildcard include/*.h src/platform/darwin/*.h src/platform/darwin/private/*.h tests/platform/darwin/support/*.h)
	@clang $(CFLAGS) -I$(CURDIR)/include -I$(CURDIR)/src/platform/darwin -I$(CURDIR)/tests/platform/darwin $< tests/platform/darwin/support/no_activation.m tests/platform/darwin/support/event_wait.m tests/platform/darwin/support/temporary_folder.m -L$(BUILD) -lsoksak-darwin $(FRAMEWORKS) -framework Metal -framework Network $(MINIMUM) -o $@

# The hidden page check prints the WebKit records of the throttle of its processes when the suspension does not come, so it links
# OSLog, which reads the log of its own process.
$(BUILD)/input_hidden_page_test: tests/platform/darwin/input_hidden_page_test.m tests/platform/darwin/support/no_activation.m $(LIBRARY) $(PROCESS_IDENTITY_LIBRARY) $(wildcard include/*.h src/platform/darwin/*.h src/platform/darwin/private/*.h tests/platform/darwin/support/*.h tests/platform/darwin/support/*.m)
	@clang $(CFLAGS) -I$(PROCESS_IDENTITY)/include -I$(CURDIR)/include -I$(CURDIR)/src/platform/darwin -I$(CURDIR)/tests/platform/darwin $< tests/platform/darwin/support/event_wait.m tests/platform/darwin/support/no_activation.m tests/platform/darwin/support/records.m tests/platform/darwin/support/temporary_folder.m -L$(BUILD) -lsoksak-darwin -L$(PROCESS_IDENTITY)/lib -lsoksak-process-identity $(FRAMEWORKS) -framework Network -framework OSLog $(MINIMUM) -o $@

$(BUILD)/capture_presentation_test: tests/platform/darwin/capture_presentation_test.m tests/platform/darwin/support/event_wait.m tests/platform/darwin/support/no_activation.m tests/platform/darwin/support/temporary_folder.m $(BUILD)/libsoksak-darwin.a $(wildcard include/*.h src/platform/darwin/*.h src/platform/darwin/private/*.h tests/platform/darwin/support/*.h)
	@clang $(CFLAGS) -I$(CURDIR)/include -I$(CURDIR)/src/platform/darwin -I$(CURDIR)/tests/platform/darwin $< tests/platform/darwin/support/no_activation.m tests/platform/darwin/support/event_wait.m tests/platform/darwin/support/temporary_folder.m -L$(BUILD) -lsoksak-darwin $(FRAMEWORKS) -framework Metal -framework Network $(MINIMUM) -o $@

# The native tests in the order they run: executables of the build folder, with an argument after a comma. They run one at a time
# through the test runner (scripts/native-tests.mjs), which writes the start, the end and the elapsed time of each; NATIVE_TEST_ONLY=<text>
# runs only the entries that contain the text.
NATIVE_TESTS = observe_test \
  event_wait_test \
  ime_cli_test \
  image_region_input_transaction_test \
  image_region_hangul_test \
  image_region_virtual_typing_test \
  webview_virtual_typing_test \
  image_region_input_document_test \
  activity_observers_test \
  activity_observers_allocation_test \
  application_log_test \
  application_log_fatal_test \
  event_ring_test \
  event_gate_wait_test \
  event_wake_early_test \
  site_cost_test \
  surface_host_test \
  surface_keyboard_test \
  press_tracking_test \
  surface_container_test \
  surface_layout_observe_test \
  surface_monitor_test \
  ui_queue_test \
  main_thread_test \
  signals_test \
  host_callbacks_test \
  host_test_api_test \
  host_api_bundle_location_test \
  host_api_process_footprint_test \
  window_motion_test \
  input_inject_test \
  input_resize_edge_test \
  input_person_press_test \
  input_person_page_test \
  input_hidden_page_test \
  input_person_test \
  input_virtual_test \
  input_activate_test \
  input_virtual_key_equivalent_test \
  input_key_time_test \
  input_pointers_test \
  input_panels_test \
  input_reference_test \
  mouse_buttons_test \
  webview_input_receipts_test \
  webview_input_late_drain_test \
  webview_input_records_test \
  window_facts_test \
  window_occlusion_test \
  webview_render_occluded_test \
  window_responder_test \
  window_reveal_test \
  window_show_test \
  window_show_order_test \
  window_order_test \
  window_release_test \
  modal_release_test \
  main_webview_input_test \
  window_objects_test \
  page_objects_test \
  process_exit_test \
  quit_request_test \
  memory_pressure_test \
  stall_watch_test \
  connection_activity_test \
  webview_navigation_test \
  webview_dialogs_test \
  window_controls_test \
  window_cursor_rects_test \
  presentation_order_test \
  webview_focus_test \
  webview_inspector_test \
  webview_input_test \
  webview_geometry_test \
  webview_geometry_test,-AppleShowScrollBars,Always \
  webview_process_test \
  process_label_test \
  view_process_test \
  webview_process_end_test \
  application_end_processes_test \
  webview_responsiveness_test \
  document_view_test \
  document_view_test,--activation \
  document_viewport_marker_test \
  document_menu_key_equivalent_test \
  document_throttle_test \
  document_draw_covered_test \
  document_caches_test \
  document_backforward_test \
  document_page_cache_test \
  document_form_state_test \
  document_boxes_test \
  document_capture_test \
  document_report_test \
  document_cause_test \
  document_plugin_test \
  document_response_memory_test \
  core_root_cors_test \
  view_import_map_test \
  document_view_import_map_test \
  document_core_root_test \
  document_view_load_test \
  document_view_held_close_test \
  view_shared_load_test \
  view_channel_test \
  view_focus_test \
  view_focus_test,--activation \
  window_facts_blur_test \
  document_binary_test \
  document_surface_lifetime_test \
  document_hidden_keyboard_release_test \
  document_typing_test \
  document_press_test \
  image_nonce_ownership_test \
  image_region_background_test \
  image_region_test \
  image_region_test,--activation \
  press_release_test \
  image_region_decoration_test \
  iosurface_use_count_test \
  image_region_lease_test \
  image_region_frame_test \
  host_test_regions_test \
  image_region_spare_test \
  image_region_scale_test \
  ime_reference_state_test \
  ime_source_restore_test \
  ime_wire_document_test \
  input_source_test \
  clipboard_test \
  link_test \
  function_block_test \
  framework_window_test \
  framework_menu_test \
  framework_link_test \
  framework_panel_test \
  diagnostic_reports_test \
  capture_boundary_test \
  temporary_folder_test \
  document_store_end_test \
  capture_cleanup_test \
  capture_preparation_test \
  capture_hold_error_test \
  capture_storage_test \
  capture_metadata_test \
  capture_display_link_test \
  capture_frame_test \
  capture_sequence_test \
  dock_menu_test \
  appearance_test \
  notifications_test \
  notifications_test.app/Contents/MacOS/notifications_test,--bundled \
  notifications_authorization_test

# The native end-to-end tests: they need the presentation times and the window server images of a display, so they run only
# locally through e2e (docs/operations/examples.md#test-kinds). test runs the unit tests of NATIVE_TESTS.
NATIVE_E2E_TESTS = input_cursor_rect_test \
  window_titlebar_layout_test \
  window_titlebar_reload_test \
  surface_layout_test \
  capture_presentation_test \
  capture_resize_test \
  capture_test \
  window_facts_test \
  capture_covered_test \
  capture_checker_test \
  capture_file_checker_test \
  capture_directory_checker_test \
  capture_cycles_test \
  capture_stop_intake_test \
  capture_pressure_test \
  window_show_hold_test

comma := ,
executables = $(foreach entry,$(1),$(firstword $(subst $(comma), ,$(entry))))
NATIVE_TEST_EXECUTABLES := $(call executables,$(NATIVE_TESTS))
NATIVE_TEST_RUNNER := $(abspath $(dir $(lastword $(MAKEFILE_LIST)))../../scripts/native-tests.mjs)
# A check keeps the temporary folders that hold the evidence of its failure (keepTemporaryFolder of tests/platform/darwin/support/temporary_folder.h),
# and its exit moves them into NATIVE_TEST_EVIDENCE, by default target/native-test-evidence of the repository, and not into the
# temporary folder, which the test runner removes (docs/operations/examples.md#temporary-folders).
NATIVE_TEST_EVIDENCE ?= $(abspath $(dir $(lastword $(MAKEFILE_LIST)))../../target/native-test-evidence)
export NATIVE_TEST_EVIDENCE
# The shared cases of the view page insertion, which the plugin-api test and the native tests run (docs/spec/plugin-processes.md, rule 4).
VIEW_PAGE_CASES := $(abspath $(dir $(lastword $(MAKEFILE_LIST)))../../packages/plugin-api/contract/view-page.json)

ifneq ($(SYSTEM),Linux)
test: $(addprefix $(BUILD)/,$(NATIVE_TEST_EXECUTABLES))
	@node $(NATIVE_TEST_RUNNER) $(abspath $(BUILD)) $(NATIVE_TESTS)
endif

test-app: $(addprefix $(BUILD)/,$(call executables,$(NATIVE_E2E_TESTS)))
	@node $(NATIVE_TEST_RUNNER) $(abspath $(BUILD)) $(NATIVE_E2E_TESTS)

benchmark-webview-resize-cadence: $(BUILD)/webview_resize_cadence_test
	@node $(NATIVE_TEST_RUNNER) $(abspath $(BUILD)) webview_resize_cadence_test

test-capture-stop-intake: $(BUILD)/capture_stop_intake_test
	@node $(NATIVE_TEST_RUNNER) $(abspath $(BUILD)) capture_stop_intake_test

test-pressure: $(BUILD)/document_pressure_test
	@$(BUILD)/document_pressure_test

test-app-activation: $(BUILD)/webview_input_test $(BUILD)/window_fullscreen_test $(BUILD)/image_region_ime_test $(BUILD)/input_virtual_ime_test $(BUILD)/ime_source_restore_system_test $(BUILD)/ime_person_app
	@SOKSAK_IME_PERSON_APP="$(BUILD)/ime_person_app" node $(NATIVE_TEST_RUNNER) $(abspath $(BUILD)) window_fullscreen_test webview_input_test,--monitor image_region_ime_test input_virtual_ime_test ime_source_restore_system_test

# Runs only the input method check of the virtual key window, which selects Korean 2-Set for its run and starts the person's
# application in front (tests/platform/darwin/input_virtual_ime_test.m).
test-app-virtual-ime: $(BUILD)/input_virtual_ime_test $(BUILD)/ime_person_app
	@SOKSAK_IME_PERSON_APP="$(BUILD)/ime_person_app" node $(NATIVE_TEST_RUNNER) $(abspath $(BUILD)) input_virtual_ime_test

# Runs only the focused AppKit reference input-context readiness case and restores the outer input source and application.
test-app-input-reference-readiness: $(BUILD)/input_reference_test
	@node $(NATIVE_TEST_RUNNER) $(abspath $(BUILD)) input_reference_test,--activation-readiness

# Focused Korean IME comparison. This records the outer input source and frontmost application, establishes ABC,
# activates the test application, selects Korean 2-set, and sends eight k keys, Backspace, and Space to an AppKit reference and an image region.
# Run only with approval for an activation-tier input check.
test-app-activation-backspace: $(BUILD)/image_region_ime_test $(BUILD)/ime_source_probe
	@SOKSAK_IME_SOURCE_PROBE="$(BUILD)/ime_source_probe" node $(NATIVE_TEST_RUNNER) $(abspath $(BUILD)) image_region_ime_test,--backspace-trace-abc-baseline

# Build the activation executable without running it; the absolute prerequisite is the only supported build target.
build-ime-activation-target: $(BUILD)/image_region_ime_test $(BUILD)/ime_source_probe

test-ime-cli: $(BUILD)/ime_cli_test
	@node $(NATIVE_TEST_RUNNER) $(abspath $(BUILD)) ime_cli_test

$(BUILD)/ime_cli_test: tests/platform/darwin/ime_cli_test.m tests/platform/darwin/support/ime_cli.m tests/platform/darwin/support/ime_cli.h Makefile | $(BUILD)
	@clang $(CFLAGS) -I$(CURDIR)/tests/platform/darwin $< tests/platform/darwin/support/ime_cli.m -o $@

# Repeat the focused activation variant and preserve each child output plus an independent source read after process exit. The evidence
# is kept on purpose, so each repeat writes it to a new folder under ACTIVATION_REPEAT_EVIDENCE, by default target/activation-repeat of
# the repository, and not to the temporary folder (docs/operations/examples.md#temporary-folders).
ACTIVATION_REPEAT_EVIDENCE ?= $(abspath $(CURDIR)/../../target/activation-repeat)
test-app-activation-backspace-repeat: $(BUILD)/image_region_ime_test $(BUILD)/ime_source_probe
	@case "$(COUNT)" in ''|*[!0-9]*|0) echo "test-app-activation-backspace-repeat requires COUNT=<n> with n >= 1" >&2; exit 2;; esac
	@set -eu; \
	  mkdir -p "$(ACTIVATION_REPEAT_EVIDENCE)"; \
	  evidence_root=$$(mktemp -d "$(ACTIVATION_REPEAT_EVIDENCE)/F239-47-8.XXXXXX"); \
	  echo "EVIDENCE: $$evidence_root"; \
	  i=1; while [ $$i -le $(COUNT) ]; do \
	  run_dir="$$evidence_root/run-$$i"; mkdir -p "$$run_dir"; \
	  probe_folder="$$run_dir/source-probe-before"; mkdir -p "$$probe_folder"; \
	  SOKSAK_NATIVE_TEST_RUN_FOLDER="$$probe_folder" node $(NATIVE_TEST_RUNNER) $(abspath $(BUILD)) ime_source_probe > "$$run_dir/source-probe-before-runner.log" 2>&1; \
	  node -e 'const fs=require("node:fs"); const path=require("node:path"); const root=process.argv[1]; const manifest=JSON.parse(fs.readFileSync(path.join(root,"manifest.json"),"utf8")); if(manifest.tests.length!==1||manifest.tests[0].status!=="pass") throw Error("source probe test did not pass"); const snapshot=JSON.parse(fs.readFileSync(path.join(root,manifest.tests[0].output),"utf8")); if(typeof snapshot.source!=="string"||!Number.isSafeInteger(snapshot.frontmostPID)||snapshot.frontmostPID<=0) throw Error("source probe returned invalid state"); process.stdout.write(JSON.stringify(snapshot)+"\n")' "$$probe_folder" > "$$run_dir/pre-run.json"; \
	  expected_source=$$(node -e 'const x=JSON.parse(require("node:fs").readFileSync(process.argv[1],"utf8")); process.stdout.write(x.source)' "$$run_dir/pre-run.json"); \
	  expected_pid=$$(node -e 'const x=JSON.parse(require("node:fs").readFileSync(process.argv[1],"utf8")); process.stdout.write(String(x.frontmostPID))' "$$run_dir/pre-run.json"); \
	  if [ -z "$$expected_source" ] || [ "$$expected_pid" = "0" ]; then echo "FAIL: run $$i source or frontmost process is unavailable; evidence $$run_dir" >&2; exit 1; fi; \
	  echo "START: image_region_ime_test --backspace-trace-abc-baseline run $$i of $(COUNT)"; \
	  test_status=0; \
	  SOKSAK_NATIVE_TEST_RUN_FOLDER="$$run_dir/native" SOKSAK_IME_SOURCE_PROBE="$(BUILD)/ime_source_probe" SOKSAK_IME_EXPECTED_OUTER_SOURCE="$$expected_source" SOKSAK_IME_EXPECTED_OUTER_FRONTMOST_PID="$$expected_pid" node $(NATIVE_TEST_RUNNER) $(abspath $(BUILD)) image_region_ime_test,--backspace-trace-abc-baseline || test_status=$$?; \
	  post_probe_folder="$$run_dir/source-probe-after"; mkdir -p "$$post_probe_folder"; \
	  probe_status=0; SOKSAK_NATIVE_TEST_RUN_FOLDER="$$post_probe_folder" node $(NATIVE_TEST_RUNNER) $(abspath $(BUILD)) ime_source_probe > "$$run_dir/source-probe-after-runner.log" 2>&1 || probe_status=$$?; \
	  if [ $$probe_status -eq 0 ]; then node -e 'const fs=require("node:fs"); const path=require("node:path"); const root=process.argv[1]; const manifest=JSON.parse(fs.readFileSync(path.join(root,"manifest.json"),"utf8")); if(manifest.tests.length!==1||manifest.tests[0].status!=="pass") throw Error("source probe test did not pass"); const snapshot=JSON.parse(fs.readFileSync(path.join(root,manifest.tests[0].output),"utf8")); if(typeof snapshot.source!=="string"||!Number.isSafeInteger(snapshot.frontmostPID)||snapshot.frontmostPID<=0) throw Error("source probe returned invalid state"); process.stdout.write(JSON.stringify(snapshot)+"\n")' "$$post_probe_folder" > "$$run_dir/post-exit.json" || probe_status=$$?; else cat "$$run_dir/source-probe-after-runner.log"; fi; \
	  comparison_status=0; if [ $$probe_status -eq 0 ]; then node -e 'const fs=require("node:fs"); const before=JSON.parse(fs.readFileSync(process.argv[1],"utf8")); const after=JSON.parse(fs.readFileSync(process.argv[2],"utf8")); const same=before.source===after.source && before.frontmostPID===after.frontmostPID; console.log((same?"PASS":"FAIL")+": post-exit source/app "+JSON.stringify(after)+" "+(same?"matches":"does not match")+" pre-run "+JSON.stringify(before)); process.exitCode=same?0:1' "$$run_dir/pre-run.json" "$$run_dir/post-exit.json" || comparison_status=$$?; else comparison_status=1; fi; \
	  if [ $$test_status -ne 0 ] || [ $$probe_status -ne 0 ] || [ $$comparison_status -ne 0 ]; then echo "FAIL: image_region_ime_test --backspace-trace-abc-baseline run $$i of $(COUNT); test=$$test_status probe=$$probe_status baseline=$$comparison_status evidence $$run_dir; load $$(uptime)" >&2; exit 1; fi; \
	  i=$$((i + 1)); \
	done; echo "PASS: image_region_ime_test --backspace-trace-abc-baseline passed $(COUNT) consecutive runs"

test-app-activation-backspace-reference: $(BUILD)/ime_reference_state_test
	@$(BUILD)/ime_reference_state_test

test-ime-source-restoration: $(BUILD)/ime_source_restore_test
	@$(BUILD)/ime_source_restore_test

$(BUILD)/image_region_ime_test: tests/platform/darwin/image_region_ime_test.m tests/platform/darwin/support/ime_cli.m tests/platform/darwin/support/ime_cli.h tests/platform/darwin/support/ime_source_restore.m tests/platform/darwin/support/ime_source_restore.h Makefile $(LIBRARY) $(PROCESS_IDENTITY_LIBRARY) $(wildcard include/*.h src/platform/darwin/*.h src/platform/darwin/private/*.h tests/platform/darwin/support/*.h tests/platform/darwin/support/*.m)
	@clang $(CFLAGS) -DVIEW_PAGE_CASES='"$(VIEW_PAGE_CASES)"' -I$(PROCESS_IDENTITY)/include -I$(CURDIR)/include -I$(CURDIR)/src/platform/darwin -I$(CURDIR)/tests/platform/darwin $< tests/platform/darwin/support/ime_cli.m tests/platform/darwin/support/ime_source_restore.m tests/platform/darwin/support/event_wait.m tests/platform/darwin/support/no_activation.m tests/platform/darwin/support/records.m tests/platform/darwin/support/temporary_folder.m tests/platform/darwin/support/view_import_map.m -L$(BUILD) -lsoksak-darwin -L$(PROCESS_IDENTITY)/lib -lsoksak-process-identity $(FRAMEWORKS) -framework Network $(MINIMUM) -o $@

$(BUILD)/ime_source_probe: tests/platform/darwin/ime_source_probe.m Makefile | $(BUILD)
	@clang $(CFLAGS) $< $(FRAMEWORKS) -o $@

$(BUILD)/ime_person_app: tests/platform/darwin/ime_person_app.m Makefile | $(BUILD)
	@clang $(CFLAGS) $< $(FRAMEWORKS) -o $@

$(BUILD)/ime_source_restore_test: tests/platform/darwin/ime_source_restore_test.m tests/platform/darwin/support/ime_source_restore.m tests/platform/darwin/support/ime_source_restore.h $(LIBRARY) $(PROCESS_IDENTITY_LIBRARY) $(wildcard include/*.h src/platform/darwin/*.h src/platform/darwin/private/*.h tests/platform/darwin/support/*.h tests/platform/darwin/support/*.m)
	@clang $(CFLAGS) -I$(PROCESS_IDENTITY)/include -I$(CURDIR)/include -I$(CURDIR)/src/platform/darwin -I$(CURDIR)/tests/platform/darwin $< tests/platform/darwin/support/ime_source_restore.m tests/platform/darwin/support/event_wait.m tests/platform/darwin/support/no_activation.m -L$(BUILD) -lsoksak-darwin -L$(PROCESS_IDENTITY)/lib -lsoksak-process-identity $(FRAMEWORKS) -framework Network $(MINIMUM) -o $@

# Runs the operations of the restoration on the system; only make test-app-activation runs it.
$(BUILD)/ime_source_restore_system_test: tests/platform/darwin/ime_source_restore_system_test.m tests/platform/darwin/support/ime_source_restore.m tests/platform/darwin/support/ime_source_restore.h $(LIBRARY) $(PROCESS_IDENTITY_LIBRARY) $(wildcard include/*.h src/platform/darwin/*.h src/platform/darwin/private/*.h tests/platform/darwin/support/*.h tests/platform/darwin/support/*.m)
	@clang $(CFLAGS) -I$(PROCESS_IDENTITY)/include -I$(CURDIR)/include -I$(CURDIR)/src/platform/darwin -I$(CURDIR)/tests/platform/darwin $< tests/platform/darwin/support/ime_source_restore.m tests/platform/darwin/support/event_wait.m tests/platform/darwin/support/no_activation.m -L$(BUILD) -lsoksak-darwin -L$(PROCESS_IDENTITY)/lib -lsoksak-process-identity $(FRAMEWORKS) -framework Network $(MINIMUM) -o $@

test-ime-wire-document: $(BUILD)/ime_wire_document_test
	@$(BUILD)/ime_wire_document_test

# Builds the one test executable TEST=<name>_test for a caller that runs it under a limit of its own (scripts/language-test-cases.json).
ifneq ($(SYSTEM),Linux)
build-test: $(BUILD)/$(TEST)
	@case "$(TEST)" in *_test) ;; *) echo "build-test requires TEST=<name>_test" >&2; exit 2;; esac
endif

# PARALLEL starts that many copies of the test in each run, so a failure that appears only under load is repeated through
# this target; a run fails when one of its copies fails.
PARALLEL ?= 1

# TEST may name a variant with its arguments, as the suite lists it (image_region_test,--activation); the build target is the executable.
# The runs of repeat in the test folder $(1): each run starts PARALLEL copies of TEST and fails when one copy fails. The text holds
# no single quote, so the Linux rules pass it to the shell that the display run starts.
repeat_runs = i=1; while [ $$i -le $(COUNT) ]; do \
	  echo "START: $(TEST) run $$i of $(COUNT) with $(PARALLEL) copies"; \
	  pids=""; c=1; while [ $$c -le $(PARALLEL) ]; do \
	    node $(NATIVE_TEST_RUNNER) $(abspath $(1)) $(TEST) & pids="$$pids $$!"; c=$$((c + 1)); \
	  done; \
	  failed=0; for pid in $$pids; do wait $$pid || failed=$$((failed + 1)); done; \
	  [ $$failed -eq 0 ] || { echo "FAIL: $(TEST) run $$i of $(COUNT); $$failed of $(PARALLEL) copies failed; load $$(uptime)" >&2; exit 1; }; \
	  i=$$((i + 1)); \
	done; echo "PASS: $(TEST) passed $(COUNT) consecutive runs of $(PARALLEL) copies"

# The runs of repeat-suite of the tests $(2) in the test folder $(1). Each run of the suite is one run of scripts/native-tests.mjs over
# the suite, so every test is named, timed and limited as in test.
repeat_suite_runs = i=1; while [ $$i -le $(COUNT) ]; do \
	  echo "START: test suite run $$i of $(COUNT)"; \
	  node $(NATIVE_TEST_RUNNER) $(abspath $(1)) $(2) || { echo "FAIL: test suite run $$i of $(COUNT) ($$(uptime))" >&2; exit 1; }; \
	  i=$$((i + 1)); \
	done; echo "PASS: test suite passed $(COUNT) consecutive runs"

repeat_arguments = case "$(COUNT)" in ''|*[!0-9]*|0) echo "repeat requires TEST=<name>_test and a positive COUNT" >&2; exit 2;; esac; \
	case "$(PARALLEL)" in ''|*[!0-9]*|0) echo "repeat requires a positive PARALLEL" >&2; exit 2;; esac
repeat_suite_arguments = case "$(COUNT)" in ''|*[!0-9]*|0) echo "repeat-suite requires a positive COUNT" >&2; exit 2;; esac

# NATIVE_TEST_FOLDER holds the test executables of this system and NATIVE_SUITE lists its unit suite; repeat and repeat-suite run
# them, and scripts/test/native-repeat.test.mjs reads both through make.
ifneq ($(SYSTEM),Linux)
NATIVE_TEST_FOLDER = $(BUILD)
NATIVE_SUITE = $(NATIVE_TESTS)

repeat: $(BUILD)/$(firstword $(subst $(comma), ,$(TEST)))
	@$(repeat_arguments)
	@$(call repeat_runs,$(BUILD))

repeat-suite: $(addprefix $(BUILD)/,$(NATIVE_TEST_EXECUTABLES))
	@$(repeat_suite_arguments)
	@$(call repeat_suite_runs,$(BUILD),$(NATIVE_TESTS))
endif

clean:
	@rm -rf $(BUILD)

# Test support owns its native state and depends only on system frameworks.
# Dynamic output stays outside the static -l search directory. The Linux test support is built by the Linux rules below.
ifneq ($(SYSTEM),Linux)
HOST_TEST_BUILD := $(BUILD)/host-tests
HOST_TEST_LIBRARY := $(HOST_TEST_BUILD)/libhost_test.a
HOST_TEST_DYNAMIC := $(HOST_TEST_BUILD)/dynamic/libhost_test.dylib
HOST_TEST_PKGCONFIG := $(BUILD)/soksak-host-test.pc
HOST_TEST_FRAMEWORKS := -framework CoreFoundation -framework IOSurface -framework AppKit -framework WebKit

.PHONY: build-host-test test-host-test
build-host-test: $(HOST_TEST_LIBRARY) $(HOST_TEST_DYNAMIC) $(HOST_TEST_PKGCONFIG)

$(HOST_TEST_BUILD)/host_test_api.o: tests/platform/darwin/support/host_test_api.m tests/platform/darwin/support/host_test_api.h src/platform/darwin/view_presentation_fault.h tests/platform/darwin/fixtures/main-page.html Makefile
	@mkdir -p $(@D)
	@clang $(CFLAGS) -DSP_HOST_TEST_FIXTURES='"$(CURDIR)/tests/platform/darwin/fixtures"' -c $< -o $@

$(HOST_TEST_LIBRARY): $(HOST_TEST_BUILD)/host_test_api.o
	@libtool -static -o $@ $<

$(HOST_TEST_DYNAMIC): $(HOST_TEST_BUILD)/host_test_api.o
	@mkdir -p $(@D)
	@clang $(CFLAGS) -dynamiclib $< $(HOST_TEST_FRAMEWORKS) -Wl,-undefined,dynamic_lookup -Wl,-install_name,@rpath/libhost_test.dylib -o $@

$(HOST_TEST_PKGCONFIG): pkgconfig-current Makefile | $(BUILD)
	@printf '%s\n' \
	  'static_library=$(HOST_TEST_LIBRARY)' \
	  'dynamic_library=$(HOST_TEST_DYNAMIC)' \
	  'callback_abi_library=$(HOST_CALLBACK_ABI_LIBRARY)' \
	  'callback_worker_library=$(HOST_CALLBACK_WORKER_LIBRARY)' \
	  'Name: soksak-host-test' \
	  'Description: Native-only test sampler, recorder, dispatcher and transfer frame support' \
	  'Version: 0.0.76' \
	  'Cflags: -I$(CURDIR)/tests/platform/darwin/support $(MINIMUM)' \
	  'Libs: -L$(HOST_TEST_BUILD) -lhost_test $(HOST_TEST_FRAMEWORKS) $(MINIMUM)' > $@.next
	@if cmp -s $@.next $@; then rm $@.next; else mv $@.next $@; fi

# The reads of the production library of the host test API run in one process with the production library.
$(BUILD)/host_test_regions_test: tests/platform/darwin/host_test_regions_test.m tests/platform/darwin/support/host_test_api.m tests/platform/darwin/support/host_test_api.h tests/platform/darwin/support/no_activation.m $(LIBRARY) $(PROCESS_IDENTITY_LIBRARY) $(wildcard include/*.h src/platform/darwin/*.h src/platform/darwin/private/*.h tests/platform/darwin/support/*.h tests/platform/darwin/support/*.m) Makefile
	@clang $(CFLAGS) -DSP_HOST_TEST_FIXTURES='"$(CURDIR)/tests/platform/darwin/fixtures"' -I$(PROCESS_IDENTITY)/include -I$(CURDIR)/include -I$(CURDIR)/src/platform/darwin -I$(CURDIR)/tests/platform/darwin $< tests/platform/darwin/support/host_test_api.m tests/platform/darwin/support/no_activation.m -L$(BUILD) -lsoksak-darwin -L$(PROCESS_IDENTITY)/lib -lsoksak-process-identity $(FRAMEWORKS) -framework Network $(MINIMUM) -o $@

$(BUILD)/host_test_api_test: tests/platform/darwin/host_test_api_test.m $(HOST_TEST_LIBRARY) tests/platform/darwin/support/host_test_api.h src/platform/darwin/view_presentation_fault.h tests/platform/darwin/support/run_until.h Makefile | $(BUILD)
	@clang $(CFLAGS) -I$(CURDIR)/tests/platform/darwin $< $(HOST_TEST_LIBRARY) $(HOST_TEST_FRAMEWORKS) -Wl,-undefined,dynamic_lookup -o $@

test-host-test: build-host-test $(BUILD)/host_test_api_test
	@$(BUILD)/host_test_api_test
endif

# The Linux implementation (docs/spec/hosts.md#linux-state). It builds a shared object, because the mygo adapter loads it through
# purego; the Rust and Go host libraries link it through pkg-config. pkg-config provides the flags of GTK 3, WebKitGTK 4.1,
# Xlib, XInput2, XRandR, whose monitors number the colour profiles of the monitors, the XCB extensions, json-glib, and LZ4, zlib
# and lcms2, which encode the frames of a recording and the colour profile of its stills and read the colour profile of a monitor,
# libsecret, which reaches the Secret Service of the secret store, and libdw of elfutils, which unwinds and names the stacks of a
# thread sample, and its failure ends make with its message.
ifeq ($(SYSTEM),Linux)
LINUX_PACKAGES  := gtk+-3.0 webkit2gtk-4.1 x11 xi xrandr x11-xcb xcb xcb-composite xcb-res json-glib-1.0 liblz4 zlib lcms2 libsecret-1 libdw
LINUX_FLAGS     := $(shell pkg-config --cflags $(LINUX_PACKAGES))
ifneq ($(.SHELLSTATUS),0)
$(error pkg-config finds no $(LINUX_PACKAGES): the Linux build needs the development files of GTK 3, WebKitGTK 4.1, Xlib, XInput2, XRandR, XCB, json-glib, LZ4, zlib, lcms2, libsecret and libdw)
endif
LINUX_LIBS      := $(shell pkg-config --libs $(LINUX_PACKAGES))
LINUX_SOURCES   := $(wildcard src/platform/linux/*.c)
LINUX_BUILD     := $(BUILD)/linux
LINUX_OBJECTS   := $(LINUX_SOURCES:src/platform/linux/%.c=$(LINUX_BUILD)/%.o)
LINUX_LIBRARY   := $(BUILD)/libsoksak-linux.so
LINUX_PKGCONFIG := $(BUILD)/soksak-linux.pc
LINUX_CFLAGS    := -std=gnu11 -fPIC -Wall -Werror -O2 -I$(CURDIR)/include -I$(CURDIR)/src/platform/linux $(LINUX_FLAGS)
# The file of the names of the host API declaration, one per line, that the export check reads. The reader of the declaration
# (scripts/host-api-declaration.mjs) refuses a declaration of another form, so the file is written only from a valid one.
LINUX_HOST_API_NAMES := $(LINUX_BUILD)/host_api_names.txt
HOST_API_READER := $(abspath $(dir $(lastword $(MAKEFILE_LIST)))../../scripts/host-api-declaration.mjs)

build: $(LINUX_LIBRARY) $(LINUX_PKGCONFIG)

$(LINUX_BUILD)/%.o: src/platform/linux/%.c $(wildcard include/*.h src/platform/linux/*.h) Makefile
	@mkdir -p $(@D)
	@$(CC) $(LINUX_CFLAGS) -c $< -o $@

# The web process extension (src/platform/linux/web_process_extension.h): a shared object of its own in the folder web-process/
# beside the library, because WebKitGTK loads every shared object of the extension folder of a web context into each of its web
# processes. The library refuses its collection requests when the file is missing, so the library depends on it.
LINUX_WEB_PROCESS_PACKAGES  := webkit2gtk-web-extension-4.1
LINUX_WEB_PROCESS_EXTENSION := $(BUILD)/web-process/libsoksak-linux-web-process.so

$(LINUX_WEB_PROCESS_EXTENSION): $(wildcard src/platform/linux/web_process/*.c) src/platform/linux/web_process_extension.h src/platform/linux/private/javascriptcore.h Makefile
	@mkdir -p $(@D)
	@$(CC) -std=gnu11 -fPIC -Wall -Werror -O2 -shared -Wl,-z,defs $(shell pkg-config --cflags $(LINUX_WEB_PROCESS_PACKAGES)) \
	  $(wildcard src/platform/linux/web_process/*.c) $(shell pkg-config --libs $(LINUX_WEB_PROCESS_PACKAGES)) -o $@

# -z defs refuses a reference that no linked library defines, so a function that the library calls and nothing defines fails
# the link instead of the load.
$(LINUX_LIBRARY): $(LINUX_OBJECTS) $(LINUX_WEB_PROCESS_EXTENSION)
	@$(CC) -shared -Wl,-z,defs -Wl,-soname,libsoksak-linux.so $(LINUX_OBJECTS) $(LINUX_LIBS) -lm -o $@

$(LINUX_PKGCONFIG): pkgconfig-current | $(BUILD)
	@printf '%s\n' \
	  'shared_library=$(LINUX_LIBRARY)' \
	  'Name: soksak-linux' \
	  'Description: Shared Linux window, webview, and surface layout code on GTK 3, WebKitGTK 4.1 and X11' \
	  'Version: 0.0.76' \
	  'Requires.private: $(LINUX_PACKAGES)' \
	  'Cflags: -I$(CURDIR)/include' \
	  'Libs: -L$(BUILD) -lsoksak-linux' > $@.next
	@if cmp -s $@.next $@; then rm $@.next; else mv $@.next $@; fi

$(LINUX_HOST_API_NAMES): host_api.json Makefile $(HOST_API_READER)
	@mkdir -p $(@D)
	@node --input-type=module -e 'import {readFileSync,writeFileSync} from "node:fs";const {hostApiFunctions}=await import(process.argv[1]);const [,,path,out]=process.argv;writeFileSync(out,hostApiFunctions(readFileSync(path,"utf8"),path).map((n)=>n+"\n").join(""))' $(HOST_API_READER) $(CURDIR)/host_api.json $@

# The Linux tests in the order they run, as NATIVE_TESTS lists the macOS tests.
NATIVE_LINUX_TESTS = main_thread_test \
  host_callbacks_test \
  modal_aligned_test \
  ui_queue_test \
  signals_test \
  x11_display_test \
  window_set_main_webview_test \
  window_configure_main_test \
  window_prepare_test \
  window_resize_instant_test \
  window_show_test \
  window_place_new_test \
  window_reveal_test \
  window_foreign_toplevel_test \
  foreign_top_test \
  window_controls_test \
  window_start_page_test \
  surface_layout_observe_test \
  surface_layout_test \
  capture_test \
  capture_recording_test \
  window_show_hold_test \
  window_facts_test \
  window_screens_test \
  window_hit_test \
  window_stacking_test \
  window_color_space_test \
  window_fullscreen_test \
  event_ring_test \
  application_log_fatal_test \
  observe_test \
  memory_pressure_test \
  appearance_test \
  quit_request_test \
  notifications_test \
  process_exit_test \
  host_api_process_footprint_test \
  page_objects_test \
  window_objects_test \
  host_api_dock_test \
  launcher_test \
  host_api_bundle_location_test \
  application_menu_test \
  document_view_import_map_test \
  core_root_buffer_test \
  stall_watch_test \
  stall_sample_test \
  connection_activity_test \
  diagnostic_reports_test \
  host_api_symbols_test \
  frame_clock_presentation_test \
  input_inject_test \
  input_pointers_test \
  input_person_test \
  input_activate_test \
  mouse_buttons_test \
  mouse_watch_test \
  workbench_presses_test \
  input_virtual_test \
  window_keyboard_test \
  composition_window_test \
  activity_observers_test \
  window_observation_test \
  file_drop_test \
  image_frame_test \
  image_region_test \
  input_text_test \
  input_reference_test \
  input_source_test \
  clipboard_test \
  clipboard_store_test \
  secret_test \
  display_session_secret_test \
  link_test \
  webview_geometry_test \
  webview_paint_test \
  native_webview_test \
  framework_webview_test \
  webview_page_focus_test \
  webview_collect_garbage_test \
  webview_process_end_test \
  webview_dialogs_test \
  surface_keyboard_test \
  host_api_shapes_test \
  document_region_test \
  document_page_test \
  document_binary_test \
  document_capture_test \
  document_viewport_marker_test \
  document_draw_covered_test \
  document_session_test \
  view_channel_test \
  host_test_api_test \
  document_view_held_close_test

$(LINUX_BUILD)/host_api_symbols_test: tests/platform/linux/host_api_symbols_test.c $(LINUX_LIBRARY) $(LINUX_HOST_API_NAMES)
	@$(CC) $(LINUX_CFLAGS) -DLINUX_LIBRARY='"$(LINUX_LIBRARY)"' -DHOST_API_NAMES='"$(LINUX_HOST_API_NAMES)"' $< -ldl -o $@

# The support of the checks: the waits, the window of a framework and the window of a check of input. The native test interface of
# the host tests is a library of its own (build-host-test below).
LINUX_TEST_SUPPORT := $(filter-out tests/platform/linux/support/host_test_api.c,$(wildcard tests/platform/linux/support/*.c))

# The native test interface of the host tests (tests/platform/linux/support/host_test_api.h): a shared object beside the shared
# object of the library, which the window facade of the Go host library loads by its soname through the same run path and which
# links libsoksak-linux.so, so it calls the functions of the library that the process loaded. Its run path is its own folder, because
# a test loads it before the Linux module loads the library, to install the test main-thread functions, and the run path of the
# executable does not apply to the dependencies of a loaded library.
LINUX_HOST_TEST_LIBRARY := $(BUILD)/libsoksak-linux-host-test.so

.PHONY: build-host-test
build-host-test: $(LINUX_HOST_TEST_LIBRARY)

$(LINUX_HOST_TEST_LIBRARY): tests/platform/linux/support/host_test_api.c tests/platform/linux/support/host_test_api.h tests/platform/linux/fixtures/main-page.html $(LINUX_LIBRARY) $(wildcard include/*.h src/platform/linux/*.h) Makefile
	@$(CC) $(LINUX_CFLAGS) -DSP_HOST_TEST_FIXTURES='"$(CURDIR)/tests/platform/linux/fixtures"' -I$(CURDIR)/tests/platform/linux -shared -Wl,-z,defs -Wl,-soname,libsoksak-linux-host-test.so -Wl,-rpath,'$$ORIGIN' $< -L$(BUILD) -lsoksak-linux $(LINUX_LIBS) -o $@

$(LINUX_BUILD)/host_test_api_test: tests/platform/linux/host_test_api_test.c $(LINUX_TEST_SUPPORT) $(LINUX_HOST_TEST_LIBRARY) $(wildcard include/*.h src/platform/linux/*.h tests/platform/linux/support/*.h)
	@$(CC) $(LINUX_CFLAGS) -I$(CURDIR)/tests/platform/linux $< $(LINUX_TEST_SUPPORT) -L$(BUILD) -Wl,-rpath,$(BUILD) -lsoksak-linux-host-test -lsoksak-linux $(LINUX_LIBS) -o $@

# A check of the input of a person makes that input in the X server through XTEST, as a person's mouse makes it there; the
# library makes its own input in the process and links no XTEST.
$(LINUX_BUILD)/input_pointers_test $(LINUX_BUILD)/mouse_buttons_test $(LINUX_BUILD)/mouse_watch_test $(LINUX_BUILD)/window_keyboard_test \
  $(LINUX_BUILD)/composition_window_test \
  $(LINUX_BUILD)/webview_page_focus_test $(LINUX_BUILD)/workbench_presses_test: LINUX_TEST_LIBS := $(shell pkg-config --libs xtst)

$(LINUX_BUILD)/document_view_import_map_test: tests/platform/linux/document_view_import_map_test.c $(LINUX_TEST_SUPPORT) $(LINUX_LIBRARY) $(VIEW_PAGE_CASES) $(wildcard include/*.h src/platform/linux/*.h tests/platform/linux/support/*.h)
	@$(CC) $(LINUX_CFLAGS) -DVIEW_PAGE_CASES='"$(VIEW_PAGE_CASES)"' -I$(CURDIR)/tests/platform/linux $< $(LINUX_TEST_SUPPORT) -L$(BUILD) -Wl,-rpath,$(BUILD) -lsoksak-linux $(LINUX_LIBS) -o $@

$(LINUX_BUILD)/%_test: tests/platform/linux/%_test.c $(LINUX_TEST_SUPPORT) $(LINUX_LIBRARY) $(wildcard include/*.h src/platform/linux/*.h tests/platform/linux/support/*.h)
	@$(CC) $(LINUX_CFLAGS) -I$(CURDIR)/tests/platform/linux $< $(LINUX_TEST_SUPPORT) -L$(BUILD) -Wl,-rpath,$(BUILD) -lsoksak-linux $(LINUX_LIBS) $(LINUX_TEST_LIBS) -o $@

# Builds the one Linux test executable TEST=<name>_test, as build-test of macOS does.
build-test: $(LINUX_BUILD)/$(TEST)
	@case "$(TEST)" in *_test) ;; *) echo "build-test requires TEST=<name>_test" >&2; exit 2;; esac

# The display run starts one Xvfb display and a session bus, runs the tests on them one at a time through the test runner, and
# ends both when the runner ends, also after SIGINT, SIGTERM or SIGHUP of the run, and fails when a process of the session remains.
DISPLAY_RUN := $(abspath $(dir $(lastword $(MAKEFILE_LIST)))../../scripts/platform/linux/display-run.mjs)
linux_display = node $(DISPLAY_RUN) sh -c '$(1)'
# The Linux system owners of the display session start display runs of their own and end them with SIGKILL, so they run before the
# display run of the tests and outside it.
LINUX_SYSTEM_OWNERS := $(abspath $(dir $(lastword $(MAKEFILE_LIST)))../../scripts/test/platform/linux/system)

test: $(addprefix $(LINUX_BUILD)/,$(NATIVE_LINUX_TESTS))
	@node --test $(LINUX_SYSTEM_OWNERS)/*.test.mjs
	@$(call linux_display,node $(NATIVE_TEST_RUNNER) $(abspath $(LINUX_BUILD)) $(NATIVE_LINUX_TESTS))

NATIVE_TEST_FOLDER = $(LINUX_BUILD)
NATIVE_SUITE = $(NATIVE_LINUX_TESTS)

# repeat and repeat-suite run every run on one Xvfb display that the display run starts for the whole repeat, as test does; the copies of
# one run of repeat share that display.
repeat: $(LINUX_BUILD)/$(firstword $(subst $(comma), ,$(TEST)))
	@$(repeat_arguments)
	@$(call linux_display,$(call repeat_runs,$(LINUX_BUILD)))

repeat-suite: $(addprefix $(LINUX_BUILD)/,$(NATIVE_LINUX_TESTS))
	@$(repeat_suite_arguments)
	@$(call linux_display,$(call repeat_suite_runs,$(LINUX_BUILD),$(NATIVE_LINUX_TESTS)))
endif

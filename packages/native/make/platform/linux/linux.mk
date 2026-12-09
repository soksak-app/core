# The rules of packages/native on Linux, which make/platform/platform.mk of the repository includes at the end of the Makefile
# (docs/spec/hosts.md#structure-checks).

# The Linux implementation (docs/spec/hosts.md#linux-state). It builds a shared object, because the mygo adapter loads it through
# purego; the Rust and Go host libraries link it through pkg-config. pkg-config provides the flags of GTK 3, WebKitGTK 4.1,
# Xlib, XInput2, XRandR, whose monitors number the colour profiles of the monitors, the XCB extensions, XDamage, whose first damage
# of a redirected top layer a still waits for (the package libxdamage-dev, installed by name), json-glib, and LZ4, zlib
# and lcms2, which encode the frames of a recording and the colour profile of its stills and read the colour profile of a monitor,
# libsecret, which reaches the Secret Service of the secret store, and libdw of elfutils, which unwinds and names the stacks of a
# thread sample. A build whose packages pkg-config does not find stops at check-linux-packages with its message; reading this file
# needs none of them, so make -n and make -p print the commands of Linux on any system, with GNU Make 3.81 too, which has no
# .SHELLSTATUS.
LINUX_PACKAGES  := gtk+-3.0 webkit2gtk-4.1 x11 xi xrandr x11-xcb xcb xcb-composite xcb-res xcb-shape xdamage json-glib-1.0 liblz4 zlib lcms2 libsecret-1 libdw
LINUX_FLAGS     := $(shell pkg-config --cflags $(LINUX_PACKAGES) 2>/dev/null)
LINUX_LIBS      := $(shell pkg-config --libs $(LINUX_PACKAGES) 2>/dev/null)
LINUX_SOURCES   := $(wildcard src/platform/linux/*.c)
LINUX_BUILD     := $(BUILD)/linux
LINUX_OBJECTS   := $(LINUX_SOURCES:src/platform/linux/%.c=$(LINUX_BUILD)/%.o)
LINUX_LIBRARY   := $(BUILD)/libsoksak-linux.so
LINUX_PKGCONFIG := $(BUILD)/soksak-linux.pc
LINUX_CFLAGS    := -std=gnu11 -fPIC -Wall -Werror -O2 -I$(CURDIR)/include -I$(CURDIR)/src/platform/linux $(LINUX_FLAGS)
# The file of the names of the host API declaration, one per line, that the export check reads. The reader of the declaration
# (scripts/host-api-declaration.mjs) refuses a declaration of another form, so the file is written only from a valid one.
LINUX_HOST_API_NAMES := $(LINUX_BUILD)/host_api_names.txt
HOST_API_READER := $(abspath $(dir $(firstword $(MAKEFILE_LIST)))../../scripts/host-api-declaration.mjs)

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
	@$(CC) -std=gnu11 -fPIC -Wall -Werror -O2 -shared -Wl,-z,defs $(shell pkg-config --cflags $(LINUX_WEB_PROCESS_PACKAGES) 2>/dev/null) \
	  $(wildcard src/platform/linux/web_process/*.c) $(shell pkg-config --libs $(LINUX_WEB_PROCESS_PACKAGES) 2>/dev/null) -o $@

# -z defs refuses a reference that no linked library defines, so a function that the library calls and nothing defines fails
# the link instead of the load.
.PHONY: check-linux-packages check-linux-test-packages
check-linux-packages:
	@pkg-config --exists $(LINUX_PACKAGES) $(LINUX_WEB_PROCESS_PACKAGES) || { echo "pkg-config finds no $(LINUX_PACKAGES) $(LINUX_WEB_PROCESS_PACKAGES): the Linux build needs the development files of GTK 3, WebKitGTK 4.1 with its web extension, Xlib, XInput2, XRandR, XCB, XDamage, json-glib, LZ4, zlib, lcms2, libsecret and libdw" >&2; exit 1; }
check-linux-test-packages:
	@pkg-config --exists xtst || { echo "pkg-config finds no xtst: the checks of the input of a person need the development files of XTEST" >&2; exit 1; }

$(LINUX_OBJECTS) $(LINUX_WEB_PROCESS_EXTENSION): | check-linux-packages

$(LINUX_LIBRARY): $(LINUX_OBJECTS) $(LINUX_WEB_PROCESS_EXTENSION)
	@$(CC) -shared -Wl,-z,defs -Wl,-soname,libsoksak-linux.so $(LINUX_OBJECTS) $(LINUX_LIBS) -lm -o $@

$(LINUX_PKGCONFIG): pkgconfig-current | $(BUILD)
	@printf '%s\n' \
	  'shared_library=$(LINUX_LIBRARY)' \
	  'Name: soksak-linux' \
	  'Description: Shared Linux window, webview, and surface layout code on GTK 3, WebKitGTK 4.1 and X11' \
	  'Version: 0.0.77' \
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
  menu_bar_test \
  file_panel_test \
  main_context_test \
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
  $(LINUX_BUILD)/webview_page_focus_test $(LINUX_BUILD)/workbench_presses_test: LINUX_TEST_LIBS := $(shell pkg-config --libs xtst 2>/dev/null)
$(LINUX_BUILD)/input_pointers_test $(LINUX_BUILD)/mouse_buttons_test $(LINUX_BUILD)/mouse_watch_test $(LINUX_BUILD)/window_keyboard_test \
  $(LINUX_BUILD)/composition_window_test \
  $(LINUX_BUILD)/webview_page_focus_test $(LINUX_BUILD)/workbench_presses_test: | check-linux-test-packages

$(LINUX_BUILD)/document_view_import_map_test: tests/platform/linux/document_view_import_map_test.c $(LINUX_TEST_SUPPORT) $(LINUX_LIBRARY) $(VIEW_PAGE_CASES) $(wildcard include/*.h src/platform/linux/*.h tests/platform/linux/support/*.h)
	@$(CC) $(LINUX_CFLAGS) -DVIEW_PAGE_CASES='"$(VIEW_PAGE_CASES)"' -I$(CURDIR)/tests/platform/linux $< $(LINUX_TEST_SUPPORT) -L$(BUILD) -Wl,-rpath,$(BUILD) -lsoksak-linux $(LINUX_LIBS) -o $@

$(LINUX_BUILD)/%_test: tests/platform/linux/%_test.c $(LINUX_TEST_SUPPORT) $(LINUX_LIBRARY) $(wildcard include/*.h src/platform/linux/*.h tests/platform/linux/support/*.h)
	@$(CC) $(LINUX_CFLAGS) -I$(CURDIR)/tests/platform/linux $< $(LINUX_TEST_SUPPORT) -L$(BUILD) -Wl,-rpath,$(BUILD) -lsoksak-linux $(LINUX_LIBS) $(LINUX_TEST_LIBS) -o $@

# Builds the one Linux test executable TEST=<name>_test, as build-test of macOS does.
build-test: $(LINUX_BUILD)/$(TEST)
	@case "$(TEST)" in *_test) ;; *) echo "build-test requires TEST=<name>_test" >&2; exit 2;; esac

# The display run starts one Xvfb display and a session bus, runs the tests on them one at a time through the test runner, and
# ends both when the runner ends, also after SIGINT, SIGTERM or SIGHUP of the run, and fails when a process of the session remains.
DISPLAY_RUN := $(abspath $(dir $(firstword $(MAKEFILE_LIST)))../../scripts/platform/linux/display-run.mjs)
linux_display = node $(DISPLAY_RUN) sh -c '$(1)'
# The Linux system owners of the display session start display runs of their own and end them with SIGKILL, so they run before the
# display run of the tests and outside it.
LINUX_SYSTEM_OWNERS := $(abspath $(dir $(firstword $(MAKEFILE_LIST)))../../scripts/test/platform/linux/system)
# The tests of the window check that read real processes of Linux, such as the count of the CPU time on the performance cores.
WINDOW_CHECK_LINUX_SYSTEM := $(abspath $(dir $(firstword $(MAKEFILE_LIST)))../window-check/test/platform/linux/system)

test: $(addprefix $(LINUX_BUILD)/,$(NATIVE_LINUX_TESTS))
	@node --test $(LINUX_SYSTEM_OWNERS)/*.test.mjs $(WINDOW_CHECK_LINUX_SYSTEM)/*.test.mjs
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

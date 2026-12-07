# The rules of packages/native on macOS, which make/platform/platform.mk of the repository includes at the end of the Makefile
# (docs/spec/hosts.md#structure-checks).

build: $(LIBRARY) $(PKGCONFIG) $(SWAP_BUNDLE)

test: $(addprefix $(BUILD)/,$(NATIVE_TEST_EXECUTABLES))
	@node $(NATIVE_TEST_RUNNER) $(abspath $(BUILD)) $(NATIVE_TESTS)

# Builds the one test executable TEST=<name>_test for a caller that runs it under a limit of its own (scripts/language-test-cases.json).
build-test: $(BUILD)/$(TEST)
	@case "$(TEST)" in *_test) ;; *) echo "build-test requires TEST=<name>_test" >&2; exit 2;; esac

# NATIVE_TEST_FOLDER holds the test executables of this system and NATIVE_SUITE lists its unit suite; repeat and repeat-suite run
# them, and scripts/test/native-repeat.test.mjs reads both through make.
NATIVE_TEST_FOLDER = $(BUILD)
NATIVE_SUITE = $(NATIVE_TESTS)

repeat: $(BUILD)/$(firstword $(subst $(comma), ,$(TEST)))
	@$(repeat_arguments)
	@$(call repeat_runs,$(BUILD))

repeat-suite: $(addprefix $(BUILD)/,$(NATIVE_TEST_EXECUTABLES))
	@$(repeat_suite_arguments)
	@$(call repeat_suite_runs,$(BUILD),$(NATIVE_TESTS))

# Test support owns its native state and depends only on system frameworks.
# Dynamic output stays outside the static -l search directory. The Linux test support is built by the Linux rules below.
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
	  'Cflags: -I$(CURDIR)/tests/platform/darwin/support -I$(CURDIR)/src/platform/darwin $(MINIMUM)' \
	  'Libs: -L$(HOST_TEST_BUILD) -lhost_test $(HOST_TEST_FRAMEWORKS) $(MINIMUM)' > $@.next
	@if cmp -s $@.next $@; then rm $@.next; else mv $@.next $@; fi

# The reads of the production library of the host test API run in one process with the production library.
$(BUILD)/host_test_regions_test: tests/platform/darwin/host_test_regions_test.m tests/platform/darwin/support/host_test_api.m tests/platform/darwin/support/host_test_api.h tests/platform/darwin/support/no_activation.m $(LIBRARY) $(PROCESS_IDENTITY_LIBRARY) $(wildcard include/*.h src/platform/darwin/*.h src/platform/darwin/private/*.h tests/platform/darwin/support/*.h tests/platform/darwin/support/*.m) Makefile
	@clang $(CFLAGS) -DSP_HOST_TEST_FIXTURES='"$(CURDIR)/tests/platform/darwin/fixtures"' -I$(PROCESS_IDENTITY)/include -I$(CURDIR)/include -I$(CURDIR)/src/platform/darwin -I$(CURDIR)/tests/platform/darwin $< tests/platform/darwin/support/host_test_api.m tests/platform/darwin/support/no_activation.m -L$(BUILD) -lsoksak-darwin -L$(PROCESS_IDENTITY)/lib -lsoksak-process-identity $(FRAMEWORKS) -framework Network $(MINIMUM) -o $@

$(BUILD)/host_test_api_test: tests/platform/darwin/host_test_api_test.m $(HOST_TEST_LIBRARY) tests/platform/darwin/support/host_test_api.h src/platform/darwin/view_presentation_fault.h tests/platform/darwin/support/run_until.h Makefile | $(BUILD)
	@clang $(CFLAGS) -I$(CURDIR)/tests/platform/darwin $< $(HOST_TEST_LIBRARY) $(HOST_TEST_FRAMEWORKS) -Wl,-undefined,dynamic_lookup -o $@

test-host-test: build-host-test $(BUILD)/host_test_api_test
	@$(BUILD)/host_test_api_test

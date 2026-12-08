SHELL := /bin/sh
BUILD := $(CURDIR)/build
LIBDIR := lib
LIBRARY := $(LIBDIR)/libsoksak-process-identity.a
TEST_EXECUTABLE := $(BUILD)/process_identity_test
# The system that runs the make selects make/platform/<os>/<os>.mk, which defines the compiler flags, the sources and the tests
# of the system. The build, build-on-darwin and the tests read it, so a test can name another system with SYSTEM.
OBJECT := $(BUILD)/process_identity.o
include $(dir $(lastword $(MAKEFILE_LIST)))../../make/platform/platform.mk

.PHONY: build-on-darwin build test test-process-identity test-package-relocation repeat clean
build: $(LIBRARY) $(LIBDIR)/pkgconfig/soksak-process-identity.pc

# The prepare script of package.json. pnpm runs the lifecycle scripts of a workspace project without reading its os field, so the
# target builds on macOS and, on any other system, states that the package declares os darwin.
build-on-darwin:
	$(prepare-recipe)

$(BUILD):
	@mkdir -p $@

$(LIBDIR)/pkgconfig:
	@mkdir -p $@

$(OBJECT): $(SOURCE) $(HEADERS) | $(BUILD)
	@clang $(CFLAGS) -Iinclude -I$(PLATFORM) -c $< -o $@

$(LIBRARY): $(OBJECT) | $(LIBDIR)
	@rm -f $@
	@ar rcs $@ $<

$(LIBDIR):
	@mkdir -p $@

$(LIBDIR)/pkgconfig/soksak-process-identity.pc: Makefile | $(LIBDIR)/pkgconfig
	@printf '%s\n' \
	  'prefix=$${pcfiledir}/../..' \
	  'exec_prefix=$${prefix}' \
	  'libdir=$${prefix}/lib' \
	  'includedir=$${prefix}/include' \
	  'Name: soksak-process-identity' \
	  'Description: $(DESCRIPTION)' \
	  'Version: 0.0.77' \
	  'Cflags: -I$${includedir} $(MINIMUM)' \
	  'Libs: -L$${libdir} -lsoksak-process-identity $(FRAMEWORKS)' > $@.next
	@if cmp -s $@.next $@; then rm $@.next; else mv $@.next $@; fi

test: $(PROCESS_IDENTITY_TESTS)
	$(test-recipe)

test-process-identity: $(TEST_EXECUTABLE) build
	@NATIVE_TEST_ONLY=process_identity node ../../scripts/native-tests.mjs $(CURDIR)/build process_identity_test

test-package-relocation: build
	@NATIVE_TEST_ONLY=package_relocation node ../../scripts/native-tests.mjs $(CURDIR)/$(PLATFORM_TESTS) package_relocation_test.sh

# Each run is one run of scripts/native-tests.mjs, so the test is named, timed and limited as in test-process-identity.
repeat: $(BUILD)/$(TEST)
	@case "$(COUNT)" in ''|*[!0-9]*|0) echo "repeat requires TEST=<name>_test and a positive COUNT" >&2; exit 2;; esac
	@i=1; while [ $$i -le $(COUNT) ]; do \
	  echo "START: $(TEST) run $$i of $(COUNT)"; \
	  node ../../scripts/native-tests.mjs $(abspath $(BUILD)) $(TEST) || { echo "FAIL: $(TEST) run $$i of $(COUNT); load $$(uptime)" >&2; exit 1; }; \
	  i=$$((i + 1)); \
	done; echo "PASS: $(TEST) passed $(COUNT) consecutive runs"

$(TEST_EXECUTABLE): $(PLATFORM_TESTS)/process_identity_test$(suffix $(SOURCE)) $(SOURCE) $(HEADERS) | $(BUILD)
	@clang $(CFLAGS) -DSOKSAK_PROCESS_IDENTITY_TESTING -DSOKSAK_PROCESS_IDENTITY_DIAGNOSTICS -Iinclude -I$(PLATFORM) $< $(SOURCE) $(FRAMEWORKS) $(TEST_LIBRARIES) -o $@

clean:
	@rm -rf $(BUILD) $(LIBRARY) $(LIBDIR)/pkgconfig/soksak-process-identity.pc

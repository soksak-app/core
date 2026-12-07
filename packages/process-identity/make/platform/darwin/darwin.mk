# The variables of packages/process-identity on macOS, which make/platform/platform.mk of the repository includes
# (docs/spec/hosts.md#structure-checks).

# MACOS_MINIMUM of the Makefile of the repository declares the minimum macOS version once. The Makefile of packages/native
# passes it; a make in this folder alone reads it. The pkg-config file puts it in Cflags so that a consumer compiles for it.
ifeq ($(origin MACOS_MINIMUM),undefined)
MACOS_MINIMUM := $(shell sed -n 's/^MACOS_MINIMUM = //p' $(CURDIR)/../../Makefile)
endif
ifeq ($(MACOS_MINIMUM),)
$(error $(abspath $(CURDIR)/../../Makefile) declares no MACOS_MINIMUM = <macOS version>)
endif
MINIMUM := -mmacosx-version-min=$(MACOS_MINIMUM)
# The architecture of the release platform darwin-arm64, as in the Makefile of packages/native.
ARCH := arm64
CFLAGS := -arch $(ARCH) -fmodules -Wall -Werror -O2 $(MINIMUM)
FRAMEWORKS := -framework ApplicationServices -framework CoreServices
DESCRIPTION := macOS process display identity
# The contract, the public header, is in include/; the macOS implementation and its tests are in platform/darwin/.
PLATFORM := src/platform/darwin
PLATFORM_TESTS := tests/platform/darwin
SOURCE := $(PLATFORM)/process_identity.m
HEADERS := include/soksak_process_identity.h $(PLATFORM)/private/launch_services.h $(PLATFORM)/private/process_identity_internal.h
TEST_LIBRARIES := -framework Foundation
# The relocation test installs the packed package, which declares os darwin.
PROCESS_IDENTITY_TESTS := test-process-identity test-package-relocation
test-recipe =
prepare-recipe = @$(MAKE) build

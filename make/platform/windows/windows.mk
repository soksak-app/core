# The variables and canned recipes of the root Makefile on Windows, which make/platform/platform.mk includes
# (docs/spec/hosts.md#structure-checks). Windows runs the checks that compile the hosts for Windows; a target that builds,
# tests or releases an application fails with the reason.

# rustup installs cargo in $(CARGO_HOME)/bin, which is the folder .cargo of the user profile when CARGO_HOME is not set. Windows
# separates the folders of PATH with a semicolon.
CARGO_HOME ?= $(subst \,/,$(USERPROFILE))/.cargo
export PATH := $(CARGO_HOME)/bin;$(PATH)

NATIVE_MYGO_PREREQUISITES =
build-native-mygo-recipe = @echo "$@ is not implemented on windows" >&2; exit 1
NATIVE_TESTS_PREREQUISITES =
build-native-tests-recipe = @echo "$@ is not implemented on windows" >&2; exit 1
build-tauriv2-recipe = @echo "$@ is not implemented on windows" >&2; exit 1
build-tauriv2-release-recipe = @echo "$@ is not implemented on windows" >&2; exit 1
build-wailsv3-recipe = @echo "$@ is not implemented on windows" >&2; exit 1
build-wailsv3-release-recipe = @echo "$@ is not implemented on windows" >&2; exit 1
build-mygo-recipe = @echo "$@ is not implemented on windows" >&2; exit 1
build-gpuikit-recipe = @echo "$@ is not implemented on windows" >&2; exit 1
build-gpuikit-release-recipe = @echo "$@ is not implemented on windows" >&2; exit 1
build-mygo-release-recipe = @echo "$@ is not implemented on windows" >&2; exit 1
RELEASE_BUILDS =
release-build =
release-check = echo "$@ is not implemented on windows" >&2; exit 1
linux-host = echo "$(1), not on $(SYSTEM)" >&2; exit 1

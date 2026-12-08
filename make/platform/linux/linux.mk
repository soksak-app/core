# The variables and canned recipes of the root Makefile on Linux, which make/platform/platform.mk includes
# (docs/spec/hosts.md#structure-checks).

# rustup installs cargo in $(CARGO_HOME)/bin, which is ~/.cargo/bin when CARGO_HOME is not set, and adds the path to
# the shell profile. The shell of make does not read the profile, and a hosted runner sets CARGO_HOME outside HOME.
CARGO_HOME ?= $(HOME)/.cargo
export PATH := $(CARGO_HOME)/bin:$(PATH)

# GNU Make 3.81 runs a recipe line without shell characters itself and looks its program up in its own PATH, not in the
# exported one, and $(shell) does not receive the exported PATH either; so cargo is resolved once with that PATH and every
# recipe runs $(CARGO).
export CARGO := $(shell PATH="$(PATH)" command -v cargo)

# The display run starts an Xvfb display and a session bus for its command and ends both after the command ended, also after
# SIGINT, SIGTERM or SIGHUP of the run, and fails when a process of the session remains.
LINUX_DISPLAY = node scripts/platform/linux/display-run.mjs
# On Linux the runners of the Rust and Go tests (test-rust-alone, repeat-rust, repeat-go, repeat-go-package and the host runs of
# scripts/test-hosts.mjs) run under the display session (LINUX_DISPLAY), because a host test that starts GTK, such as the start of
# a host with its activity observers, opens the X11 display of DISPLAY (docs/spec/hosts.md#linux-state). Other systems run them
# directly.
TEST_DISPLAY = $(LINUX_DISPLAY) env

# The Go host library of Linux loads the shared library of the pkg-config package soksak-linux by its soname at run time and links
# no part of it, so a Go command takes no macOS minimum and no library hash. Each Go link, with cgo and without, gives the folder of
# that shared library as the run path of the executable (docs/spec/hosts.md#linux-state). Before build-native has written the
# package, pkg-config reports that it is missing and the link takes no run path, which a package that loads no library needs.
GO_CFLAGS    = -O2 -g
# The environment of a Go command; the argument adds to CGO_CFLAGS. Cgo links also pass GO_LINK.
go-env       = CGO_CFLAGS="$(GO_CFLAGS)$(if $(1), $(1))"
GO_ENV       = $(call go-env)
GO_LINK      = $(addprefix -r ,$(patsubst %/,%,$(dir $(shell PKG_CONFIG_PATH='$(PKG_CONFIG_PATH)' pkg-config --variable=shared_library soksak-linux))))
GO_INTERNAL_LINK = $(GO_LINK)
# The link flags of a cgo-free Go program that links no library of packages/native, such as the certificate program of the checks.
GO_PROGRAM_LINK =
# The Wails application and the sok command line of its folder build without cgo, and the Wails application with the build tags
# purego and gtk3 of the purego GTK 3 backend of the Wails fork (build-wailsv3-recipe below); check-host-debug compiles the Go
# modules of both in the same configuration.
WAILS_GO_ENV = CGO_ENABLED=0 $(GO_ENV)
WAILS_DEBUG_APP_TAGS = purego gtk3 $(WAILS_DEBUG_TAGS)

# Linux runs each application from its application folder <folder>/<host>/soksak (docs/spec/installation.md#application-forms),
# which holds sok-<host>, sok, the shared object of packages/native, the pages of gpuikit and the file version.
TAURI_DEBUG_BUNDLE   = target/debug/tauriv2/soksak
TAURI_RELEASE_BUNDLE = target/release/tauriv2/soksak
WAILS_DEBUG_BUNDLE   = target/debug/wailsv3/soksak
WAILS_RELEASE_BUNDLE = target/release/wailsv3/soksak
MYGO_DEBUG_BUNDLE    = target/debug/mygo/soksak
MYGO_RELEASE_BUNDLE  = target/release/mygo/soksak
GPUKIT_DEBUG_BUNDLE  = target/debug/gpuikit/soksak
GPUKIT_RELEASE_BUNDLE = target/release/gpuikit/soksak
TAURI_DEBUG   = $(TAURI_DEBUG_BUNDLE)/sok-tauriv2
TAURI_RELEASE = $(TAURI_RELEASE_BUNDLE)/sok-tauriv2
WAILS_DEBUG   = $(WAILS_DEBUG_BUNDLE)/sok-wailsv3
WAILS_RELEASE = $(WAILS_RELEASE_BUNDLE)/sok-wailsv3
MYGO_DEBUG    = $(MYGO_DEBUG_BUNDLE)/sok-mygo
MYGO_RELEASE  = $(MYGO_RELEASE_BUNDLE)/sok-mygo
GPUKIT_DEBUG  = $(GPUKIT_DEBUG_BUNDLE)/sok-gpuikit
GPUKIT_RELEASE = $(GPUKIT_RELEASE_BUNDLE)/sok-gpuikit
# A build writes the staging folder <parent>/.staging/soksak of a folder <parent>/soksak and installs it after a check, so a start
# never finds a partial folder (scripts/platform/linux/prepare-app-folder.mjs). The argument is the folder.
staging = $(dir $(1)).staging/$(notdir $(1))
# Creates the staging folder of the folder anew with the file version and the shared object of packages/native, which the pkg-config
# package soksak-linux names. The first argument is the folder and the second is the application.
folder-prepare = node scripts/platform/linux/prepare-app-folder.mjs --folder "$(1)" --app "$(2)" --library "$$(pkg-config --variable=shared_library soksak-linux)"
# Verifies the staging folder of the folder and installs it at the folder, unless a process executes from the folder.
folder-install = node scripts/platform/linux/prepare-app-folder.mjs --install --folder "$(1)"
# The executables of the folder find the shared object through the run path $ORIGIN, the folder of the executable: the Rust
# applications give it in their build scripts, and the Go applications, which load the shared object through purego, give it with
# the linker flag -r of the Go linker. The backslash keeps the shell from expanding $ORIGIN.
GO_ORIGIN = -r \$$ORIGIN

# Builds the command line sok (docs/spec/cli.md) and places it beside the executable of the folder. The first argument is the folder
# and the second is the profile. sok loads no shared object of packages/native.
sok-wailsv3 = CGO_ENABLED=0 go build -C packages/sok/go $(if $(filter release,$(2)),-trimpath -ldflags "-s -w") $(if $(filter debug,$(2)),-tags "$(WAILS_DEBUG_TAGS)",$(if $(DIAGNOSTIC_RELEASE),-tags diagnostics)) -o ../../../$(1)/sok ./src/cmd/sok
sok-mygo = CGO_ENABLED=0 go build -C packages/sok/go $(if $(filter release,$(2)),-trimpath -ldflags "-s -w") $(if $(filter debug,$(2)),-tags "diagnostics dev mygo",-tags "$(if $(DIAGNOSTIC_RELEASE),diagnostics )mygo") -o ../../../$(1)/sok ./src/cmd/sok
sok-tauriv2 = $(CARGO) build --locked -p soksak-sok $(if $(filter release,$(2)),--release) $(if $(filter debug,$(2)),--features $(TAURI_DEBUG_FEATURES),$(if $(DIAGNOSTIC_RELEASE),--features diagnostics)) && $(call cargo-copy,sok,$(2),$(1)/sok)
sok-gpuikit = $(CARGO) build --locked -p soksak-sok $(if $(filter release,$(2)),--release) --features gpuikit$(if $(filter debug,$(2)),$(comma)$(TAURI_DEBUG_FEATURES),$(if $(DIAGNOSTIC_RELEASE),$(comma)diagnostics)) && $(call cargo-copy,sok,$(2),$(1)/sok)

# The native library of mygo is the shared object of build-native, which every host loads, and the host tests load the test
# library of build-host-test, which links that shared object; the callback fixtures exist only for macOS. Both targets take the
# shared object from build-native, so a parallel make builds it once. The Go bindings of Linux bind the shared object through purego
# by hand, and the tests of the Linux module judge them, so no binding check runs (docs/spec/hosts.md#linux-state).
NATIVE_MYGO_PREREQUISITES = build-native
build-native-mygo-recipe =
NATIVE_TESTS_PREREQUISITES = build-native
build-native-tests-recipe = @$(MAKE) -C packages/native MACOS_MINIMUM=$(MACOS_MINIMUM) build-host-test

# The recipes of the application builds, which write and install the application folder.
define build-tauriv2-recipe
@$(call folder-prepare,$(TAURI_DEBUG_BUNDLE),tauriv2)
@touch apps/tauriv2/src/main.rs
@$(CARGO) build --locked -p sok-tauriv2 --features $(TAURI_DEBUG_FEATURES)
@$(call cargo-copy,sok-tauriv2,debug,$(call staging,$(TAURI_DEBUG_BUNDLE))/sok-tauriv2)
@$(call sok-tauriv2,$(call staging,$(TAURI_DEBUG_BUNDLE)),debug)
@$(call folder-install,$(TAURI_DEBUG_BUNDLE))
endef
define build-tauriv2-release-recipe
@$(call folder-prepare,$(TAURI_RELEASE_BUNDLE),tauriv2)
@$(call copy-tauriv2,$(if $(DIAGNOSTIC_RELEASE),--diagnostics))
@touch apps/tauriv2/src/main.rs
@$(CARGO) build --locked --release -p sok-tauriv2 $(if $(DIAGNOSTIC_RELEASE),--features diagnostics)
@$(call cargo-copy,sok-tauriv2,release,$(call staging,$(TAURI_RELEASE_BUNDLE))/sok-tauriv2)
@$(call sok-tauriv2,$(call staging,$(TAURI_RELEASE_BUNDLE)),release)
@$(call folder-install,$(TAURI_RELEASE_BUNDLE))
endef
define build-wailsv3-recipe
@$(call folder-prepare,$(WAILS_DEBUG_BUNDLE),wailsv3)
@CGO_ENABLED=0 go build -C apps/wailsv3 -tags "$(WAILS_DEBUG_APP_TAGS)" -ldflags "$(GO_ORIGIN)" -o ../../$(call staging,$(WAILS_DEBUG_BUNDLE))/sok-wailsv3 ./src
@$(call sok-wailsv3,$(call staging,$(WAILS_DEBUG_BUNDLE)),debug)
@$(call folder-install,$(WAILS_DEBUG_BUNDLE))
endef
define build-wailsv3-release-recipe
@$(call folder-prepare,$(WAILS_RELEASE_BUNDLE),wailsv3)
@$(call copy-wailsv3,$(if $(DIAGNOSTIC_RELEASE),--diagnostics))
@CGO_ENABLED=0 go build -C apps/wailsv3 -trimpath -tags "purego gtk3$(if $(DIAGNOSTIC_RELEASE), diagnostics)" -ldflags "-s -w $(GO_ORIGIN)" -o ../../$(call staging,$(WAILS_RELEASE_BUNDLE))/sok-wailsv3 ./src
@$(call sok-wailsv3,$(call staging,$(WAILS_RELEASE_BUNDLE)),release)
@$(call folder-install,$(WAILS_RELEASE_BUNDLE))
endef
define build-mygo-recipe
@$(call folder-prepare,$(MYGO_DEBUG_BUNDLE),mygo)
@CGO_ENABLED=0 go build -C apps/mygo -tags "diagnostics dev" -ldflags "$(GO_ORIGIN)" -o ../../$(call staging,$(MYGO_DEBUG_BUNDLE))/sok-mygo ./src
@$(call sok-mygo,$(call staging,$(MYGO_DEBUG_BUNDLE)),debug)
@$(call folder-install,$(MYGO_DEBUG_BUNDLE))
endef
define build-gpuikit-recipe
@$(call folder-prepare,$(GPUKIT_DEBUG_BUNDLE),gpuikit)
@$(CARGO) build --locked -p sok-gpuikit --features gpuikit,$(TAURI_DEBUG_FEATURES)
@$(call cargo-copy,sok-gpuikit,debug,$(call staging,$(GPUKIT_DEBUG_BUNDLE))/sok-gpuikit)
@cp -R apps/gpuikit/frontend $(call staging,$(GPUKIT_DEBUG_BUNDLE))/frontend
@$(call sok-gpuikit,$(call staging,$(GPUKIT_DEBUG_BUNDLE)),debug)
@$(call folder-install,$(GPUKIT_DEBUG_BUNDLE))
endef
define build-gpuikit-release-recipe
@$(call folder-prepare,$(GPUKIT_RELEASE_BUNDLE),gpuikit)
@$(call copy-gpuikit,$(if $(DIAGNOSTIC_RELEASE),--diagnostics))
@$(CARGO) build --locked --release -p sok-gpuikit --features gpuikit$(if $(DIAGNOSTIC_RELEASE),$(comma)diagnostics)
@$(call cargo-copy,sok-gpuikit,release,$(call staging,$(GPUKIT_RELEASE_BUNDLE))/sok-gpuikit)
@cp -R apps/gpuikit/frontend $(call staging,$(GPUKIT_RELEASE_BUNDLE))/frontend
@$(call sok-gpuikit,$(call staging,$(GPUKIT_RELEASE_BUNDLE)),release)
@$(call folder-install,$(GPUKIT_RELEASE_BUNDLE))
endef
define build-mygo-release-recipe
@$(call folder-prepare,$(MYGO_RELEASE_BUNDLE),mygo)
@$(call copy-mygo,$(if $(DIAGNOSTIC_RELEASE),--diagnostics))
@CGO_ENABLED=0 go build -C apps/mygo -trimpath $(if $(DIAGNOSTIC_RELEASE),-tags diagnostics) -ldflags "-s -w $(GO_ORIGIN)" -o ../../$(call staging,$(MYGO_RELEASE_BUNDLE))/sok-mygo ./src
@$(call sok-mygo,$(call staging,$(MYGO_RELEASE_BUNDLE)),release)
@$(call folder-install,$(MYGO_RELEASE_BUNDLE))
endef

# A release check reads Info.plist, Contents/MacOS and the Mach-O load commands of a macOS application bundle, and the Linux
# release publishes folder applications, which it does not read, so each builds nothing and fails with the reason.
RELEASE_BUILDS =
release-build =
release-check = echo "$@ reads the macOS application bundles that the macOS release publishes (Info.plist, Contents/MacOS, Mach-O executables); the Linux release publishes folder applications, which it does not read, so it runs on macOS, not on Linux" >&2; exit 1

linux-host =
# A target that runs only on a Windows host fails with its reason, which the argument states.
windows-host = echo "$(1), not on $(SYSTEM)" >&2; exit 1

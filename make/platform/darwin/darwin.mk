# The variables and canned recipes of the root Makefile on macOS, which make/platform/platform.mk includes
# (docs/spec/hosts.md#structure-checks).

# rustup installs cargo in $(CARGO_HOME)/bin, which is ~/.cargo/bin when CARGO_HOME is not set, and adds the path to
# the shell profile. The shell of make does not read the profile, and a hosted runner sets CARGO_HOME outside HOME.
CARGO_HOME ?= $(HOME)/.cargo
export PATH := $(CARGO_HOME)/bin:$(PATH)

# GNU Make 3.81 runs a recipe line without shell characters itself and looks its program up in its own PATH, not in the
# exported one, and $(shell) does not receive the exported PATH either; so cargo is resolved once with that PATH and every
# recipe runs $(CARGO).
export CARGO := $(shell PATH="$(PATH)" command -v cargo)

# go build puts CGO_CFLAGS into the cache key but not the contents of the static libraries that cgo links.
# Putting the library hash into CGO_CFLAGS recompiles and relinks the cgo packages when a library changes.
GO_CFLAGS    = -O2 -g -mmacosx-version-min=$(MACOS_MINIMUM)
# The environment of a Go command; the argument adds to CGO_CFLAGS. Cgo links also pass GO_LINK.
go-env       = MACOSX_DEPLOYMENT_TARGET=$(MACOS_MINIMUM) CGO_CFLAGS="$(GO_CFLAGS)$(if $(1), $(1))"
GO_ENV       = $(call go-env,-DSOKSAK_DARWIN_LIBRARY=$$(shasum -a 256 packages/native/build/libsoksak-darwin.a | cut -c1-16))
GO_LINK      = -extldflags=-mmacosx-version-min=$(MACOS_MINIMUM)
# The cgo-free Go linker does not read MACOSX_DEPLOYMENT_TARGET.
GO_INTERNAL_LINK = -macos=$(MACOS_MINIMUM)
# The Wails application and the sok command line of its bundle build without cgo and with the purego backend of the Wails fork, which
# loads libsoksak-darwin.dylib from Contents/Frameworks of the bundle (build-wailsv3-recipe below,
# docs/spec/hosts.md#main-thread-of-the-wails-host).
WAILS_GO_ENV = CGO_ENABLED=0 MACOSX_DEPLOYMENT_TARGET=$(MACOS_MINIMUM)
WAILS_DEBUG_APP_TAGS = purego $(WAILS_DEBUG_TAGS)

# The notification center of macOS delivers only to processes started from a bundle, so applications run from the bundle
# (docs/spec/hosts.md). Sidecars are also placed in Contents/MacOS of the bundle.
TAURI_DEBUG_BUNDLE   = target/debug/sok-tauriv2.app
TAURI_RELEASE_BUNDLE = target/release/tauriv2/soksak.app
WAILS_DEBUG_BUNDLE   = target/debug/sok-wailsv3.app
WAILS_RELEASE_BUNDLE = target/release/wailsv3/soksak.app
MYGO_DEBUG_BUNDLE    = target/debug/sok-mygo.app
MYGO_RELEASE_BUNDLE  = target/release/mygo/soksak.app
GPUKIT_DEBUG_BUNDLE  = target/debug/sok-gpuikit.app
GPUKIT_RELEASE_BUNDLE = target/release/gpuikit/soksak.app
TAURI_DEBUG   = $(TAURI_DEBUG_BUNDLE)/Contents/MacOS/sok-tauriv2
TAURI_RELEASE = $(TAURI_RELEASE_BUNDLE)/Contents/MacOS/sok-tauriv2
WAILS_DEBUG   = $(WAILS_DEBUG_BUNDLE)/Contents/MacOS/sok-wailsv3
WAILS_RELEASE = $(WAILS_RELEASE_BUNDLE)/Contents/MacOS/sok-wailsv3
MYGO_DEBUG    = $(MYGO_DEBUG_BUNDLE)/Contents/MacOS/sok-mygo
MYGO_RELEASE  = $(MYGO_RELEASE_BUNDLE)/Contents/MacOS/sok-mygo
GPUKIT_DEBUG  = $(GPUKIT_DEBUG_BUNDLE)/Contents/MacOS/sok-gpuikit
GPUKIT_RELEASE = $(GPUKIT_RELEASE_BUNDLE)/Contents/MacOS/sok-gpuikit
# A build writes and signs the staging bundle <folder>/.staging/<name>.app of a bundle <folder>/<name>.app and installs it with one
# rename, so a launch finds the complete earlier bundle or the complete new one (docs/spec/hosts.md). The argument is the bundle.
staging = $(dir $(1)).staging/$(notdir $(1))

# Writes the Info.plist and the compiled application icon into the staging bundle of the bundle. The first argument is the bundle and the second is the application. The app name
# is set by CFBundleDisplayName of Info.plist (the supported languages are declared in CFBundleLocalizations of the same plist).
# When the name differs by language, the .lproj/InfoPlist.strings of that language is added again at that time.
# The staging bundle is created anew at each build so an earlier sidecar or other removed file cannot remain in the bundle. The Darwin
# preparation helper checks the bundle first and refuses with the active process PID and bundle path when a process is executing from its
# Contents/MacOS directory.
# ACTOOL is the actool that compiles the Icon Composer source of the application icon; actool before Xcode 26 cannot read that source,
# so a system whose selected Xcode is earlier names the actool of a later installed Xcode (docs/spec/hosts.md#frontend-and-executables).
ACTOOL ?= $(shell xcrun --find actool)
bundle-info = node scripts/platform/darwin/prepare-app-bundle.mjs --bundle "$(1)" --app "$(2)" --actool "$(ACTOOL)"
# So that the debug bundle runs beside the release application, appends .dev to the release identifier in Info.plist and uses the bundle name
# as the executable name (docs/spec/hosts.md#frontend-and-executables). The first argument is the bundle and the second is the application.
bundle-dev = plutil -replace CFBundleIdentifier -string "$$(plutil -extract CFBundleIdentifier raw $(call staging,$(1))/Contents/Info.plist).dev" $(call staging,$(1))/Contents/Info.plist \
	&& plutil -replace CFBundleName -string sok-$(2) $(call staging,$(1))/Contents/Info.plist
# Seals the executables and the Info.plist in the staging bundle of the bundle with an ad hoc signature. The argument is the bundle.
bundle-sign = codesign --sign - --force --deep $(call staging,$(1))
# Installs the signed staging bundle at the bundle with one rename through packages/native/build/sok-swap-bundle, after the same check of
# running processes and a verification of the signature, and registers the bundle with LaunchServices again. The Dock shows the icon from
# the registered bundle information, and LaunchServices does not reread the registration when only files inside the bundle change.
LSREGISTER = /System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
SWAP_BUNDLE = packages/native/build/sok-swap-bundle
bundle-install = node scripts/platform/darwin/prepare-app-bundle.mjs --install --bundle "$(1)" --swap $(SWAP_BUNDLE) && $(LSREGISTER) -f $(1)

# Builds the command line sok (docs/spec/cli.md) and places it beside the executables of the bundle. The first argument is the bundle and the second is the profile.
sok-wailsv3 = $(call go-env) go build -C packages/sok/go $(if $(filter release,$(2)),-trimpath) -ldflags "$(if $(filter release,$(2)),-s -w )$(GO_LINK)" $(if $(filter debug,$(2)),-tags "$(WAILS_DEBUG_TAGS)",$(if $(DIAGNOSTIC_RELEASE),-tags diagnostics)) -o ../../../$(1)/Contents/MacOS/sok ./src/cmd/sok
sok-mygo = CGO_ENABLED=0 MACOSX_DEPLOYMENT_TARGET=$(MACOS_MINIMUM) go build -C packages/sok/go $(if $(filter release,$(2)),-trimpath) -ldflags "$(if $(filter release,$(2)),-s -w )$(GO_INTERNAL_LINK)" $(if $(filter debug,$(2)),-tags "diagnostics dev mygo",-tags "$(if $(DIAGNOSTIC_RELEASE),diagnostics )mygo") -o ../../../$(1)/Contents/MacOS/sok ./src/cmd/sok
sok-tauriv2 = $(CARGO) build --locked -p soksak-sok $(if $(filter release,$(2)),--release) $(if $(filter debug,$(2)),--features $(TAURI_DEBUG_FEATURES),$(if $(DIAGNOSTIC_RELEASE),--features diagnostics)) && $(call cargo-copy,sok,$(2),$(1)/Contents/MacOS/sok)
sok-gpuikit = $(CARGO) build --locked -p soksak-sok $(if $(filter release,$(2)),--release) $(if $(filter debug,$(2)),--features gpuikit$(comma)$(TAURI_DEBUG_FEATURES),$(if $(DIAGNOSTIC_RELEASE),--features gpuikit$(comma)diagnostics,--features gpuikit)) && $(call cargo-copy,sok,$(2),$(1)/Contents/MacOS/sok)

# The native library build reads only the native sources. The Go bindings that the checks of the callback and host API declarations
# hold are compiled by the Go hosts, so those checks run with the builds and tests of the Go hosts, which install Go; the Rust host and
# the native tests install no Go. The checks compare the generated darwin bindings with the darwin headers, so GO_BINDING_CHECKS
# names them only on macOS; the Linux Go bindings bind the shared object through purego by hand, and the tests of the Linux module
# judge them (docs/spec/hosts.md#linux-state).
GO_BINDING_CHECKS = check-host-callbacks check-host-api

# The native library of mygo and the native test libraries of the host tests: mygo loads the dynamic library of build-mygo, and
# the Go host tests load the test library and the callback fixtures.
NATIVE_MYGO_PREREQUISITES = $(GO_BINDING_CHECKS)
build-native-mygo-recipe = @$(MAKE) -C packages/native MACOS_MINIMUM=$(MACOS_MINIMUM) build-mygo
NATIVE_TESTS_PREREQUISITES =
build-native-tests-recipe = @$(MAKE) -C packages/native MACOS_MINIMUM=$(MACOS_MINIMUM) build-host-test build-host-callback-abi build-host-callback-worker

# The recipes of the application builds, which write, sign and install the application bundle.
define build-tauriv2-recipe
@$(call bundle-info,$(TAURI_DEBUG_BUNDLE),tauriv2)
@$(call bundle-dev,$(TAURI_DEBUG_BUNDLE),tauriv2)
@touch apps/tauriv2/src/main.rs
@$(CARGO) build --locked -p sok-tauriv2 --features $(TAURI_DEBUG_FEATURES)
@$(call cargo-copy,sok-tauriv2,debug,$(call staging,$(TAURI_DEBUG_BUNDLE))/Contents/MacOS/sok-tauriv2)
@$(call sok-tauriv2,$(call staging,$(TAURI_DEBUG_BUNDLE)),debug)
@$(call bundle-sign,$(TAURI_DEBUG_BUNDLE))
@$(call bundle-install,$(TAURI_DEBUG_BUNDLE))
endef
define build-tauriv2-release-recipe
@$(call bundle-info,$(TAURI_RELEASE_BUNDLE),tauriv2)
@$(call copy-tauriv2,$(if $(DIAGNOSTIC_RELEASE),--diagnostics))
@touch apps/tauriv2/src/main.rs
@$(CARGO) build --locked --release -p sok-tauriv2 $(if $(DIAGNOSTIC_RELEASE),--features diagnostics)
@$(call cargo-copy,sok-tauriv2,release,$(call staging,$(TAURI_RELEASE_BUNDLE))/Contents/MacOS/sok-tauriv2)
@$(call sok-tauriv2,$(call staging,$(TAURI_RELEASE_BUNDLE)),release)
@$(call bundle-sign,$(TAURI_RELEASE_BUNDLE))
@$(call bundle-install,$(TAURI_RELEASE_BUNDLE))
endef
define build-wailsv3-recipe
@$(call bundle-info,$(WAILS_DEBUG_BUNDLE),wailsv3)
@$(call bundle-dev,$(WAILS_DEBUG_BUNDLE),wailsv3)
@$(WAILS_GO_ENV) go build -C apps/wailsv3 -tags "$(WAILS_DEBUG_APP_TAGS)" -ldflags "$(GO_INTERNAL_LINK)" -o ../../$(call staging,$(WAILS_DEBUG_BUNDLE))/Contents/MacOS/sok-wailsv3 ./src
@mkdir -p $(call staging,$(WAILS_DEBUG_BUNDLE))/Contents/Frameworks
@cp packages/native/build/mygo/libsoksak-darwin.dylib $(call staging,$(WAILS_DEBUG_BUNDLE))/Contents/Frameworks/
@$(call sok-wailsv3,$(call staging,$(WAILS_DEBUG_BUNDLE)),debug)
@$(call bundle-sign,$(WAILS_DEBUG_BUNDLE))
@$(call bundle-install,$(WAILS_DEBUG_BUNDLE))
endef
define build-wailsv3-release-recipe
@$(call bundle-info,$(WAILS_RELEASE_BUNDLE),wailsv3)
@$(call copy-wailsv3,$(if $(DIAGNOSTIC_RELEASE),--diagnostics))
@$(WAILS_GO_ENV) go build -C apps/wailsv3 -trimpath -tags "purego$(if $(DIAGNOSTIC_RELEASE), diagnostics)" -ldflags "-s -w $(GO_INTERNAL_LINK)" -o ../../$(call staging,$(WAILS_RELEASE_BUNDLE))/Contents/MacOS/sok-wailsv3 ./src
@mkdir -p $(call staging,$(WAILS_RELEASE_BUNDLE))/Contents/Frameworks
@cp packages/native/build/mygo/libsoksak-darwin.dylib $(call staging,$(WAILS_RELEASE_BUNDLE))/Contents/Frameworks/
@$(call sok-wailsv3,$(call staging,$(WAILS_RELEASE_BUNDLE)),release)
@$(call bundle-sign,$(WAILS_RELEASE_BUNDLE))
@$(call bundle-install,$(WAILS_RELEASE_BUNDLE))
endef
define build-mygo-recipe
@$(call bundle-info,$(MYGO_DEBUG_BUNDLE),mygo)
@$(call bundle-dev,$(MYGO_DEBUG_BUNDLE),mygo)
@CGO_ENABLED=0 MACOSX_DEPLOYMENT_TARGET=$(MACOS_MINIMUM) go build -C apps/mygo -tags "diagnostics dev" -ldflags "$(GO_INTERNAL_LINK)" -o ../../$(call staging,$(MYGO_DEBUG_BUNDLE))/Contents/MacOS/sok-mygo ./src
@mkdir -p $(call staging,$(MYGO_DEBUG_BUNDLE))/Contents/Frameworks
@cp packages/native/build/mygo/libsoksak-darwin.dylib $(call staging,$(MYGO_DEBUG_BUNDLE))/Contents/Frameworks/
@$(call sok-mygo,$(call staging,$(MYGO_DEBUG_BUNDLE)),debug)
@$(call bundle-sign,$(MYGO_DEBUG_BUNDLE))
@$(call bundle-install,$(MYGO_DEBUG_BUNDLE))
endef
define build-gpuikit-recipe
@$(call bundle-info,$(GPUKIT_DEBUG_BUNDLE),gpuikit)
@$(call bundle-dev,$(GPUKIT_DEBUG_BUNDLE),gpuikit)
@$(CARGO) build --locked -p sok-gpuikit --features gpuikit,$(TAURI_DEBUG_FEATURES)
@$(call cargo-copy,sok-gpuikit,debug,$(call staging,$(GPUKIT_DEBUG_BUNDLE))/Contents/MacOS/sok-gpuikit)
@mkdir -p $(call staging,$(GPUKIT_DEBUG_BUNDLE))/Contents/MacOS
@cp -R apps/gpuikit/frontend $(call staging,$(GPUKIT_DEBUG_BUNDLE))/Contents/MacOS/frontend
@$(call sok-gpuikit,$(call staging,$(GPUKIT_DEBUG_BUNDLE)),debug)
@$(call bundle-sign,$(GPUKIT_DEBUG_BUNDLE))
@$(call bundle-install,$(GPUKIT_DEBUG_BUNDLE))
endef
define build-gpuikit-release-recipe
@$(call bundle-info,$(GPUKIT_RELEASE_BUNDLE),gpuikit)
@$(call copy-gpuikit,$(if $(DIAGNOSTIC_RELEASE),--diagnostics))
@$(CARGO) build --locked --release -p sok-gpuikit $(if $(DIAGNOSTIC_RELEASE),--features gpuikit$(comma)diagnostics,--features gpuikit)
@$(call cargo-copy,sok-gpuikit,release,$(call staging,$(GPUKIT_RELEASE_BUNDLE))/Contents/MacOS/sok-gpuikit)
@cp -R apps/gpuikit/frontend $(call staging,$(GPUKIT_RELEASE_BUNDLE))/Contents/MacOS/frontend
@$(call sok-gpuikit,$(call staging,$(GPUKIT_RELEASE_BUNDLE)),release)
@$(call bundle-sign,$(GPUKIT_RELEASE_BUNDLE))
@$(call bundle-install,$(GPUKIT_RELEASE_BUNDLE))
endef
define build-mygo-release-recipe
@$(call bundle-info,$(MYGO_RELEASE_BUNDLE),mygo)
@$(call copy-mygo,$(if $(DIAGNOSTIC_RELEASE),--diagnostics))
@CGO_ENABLED=0 MACOSX_DEPLOYMENT_TARGET=$(MACOS_MINIMUM) go build -C apps/mygo -trimpath $(if $(DIAGNOSTIC_RELEASE),-tags diagnostics) -ldflags "-s -w $(GO_INTERNAL_LINK)" -o ../../$(call staging,$(MYGO_RELEASE_BUNDLE))/Contents/MacOS/sok-mygo ./src
@mkdir -p $(call staging,$(MYGO_RELEASE_BUNDLE))/Contents/Frameworks
@cp packages/native/build/mygo/libsoksak-darwin.dylib $(call staging,$(MYGO_RELEASE_BUNDLE))/Contents/Frameworks/
@$(call sok-mygo,$(call staging,$(MYGO_RELEASE_BUNDLE)),release)
@$(call bundle-sign,$(MYGO_RELEASE_BUNDLE))
@$(call bundle-install,$(MYGO_RELEASE_BUNDLE))
endef

# The release checks read the macOS application bundles that the macOS release publishes. The first argument is the host, or
# empty for every host, and the second names the bundles.
RELEASE_BUILDS = build-wailsv3-release build-tauriv2-release build-mygo-release build-gpuikit-release
release-build = build-$(1)-release
release-check = node scripts/check-release.mjs $(if $(1),--host $(1) )--macos-minimum $(MACOS_MINIMUM) $(2)

# A target that runs only on a Linux host fails with its reason, which the argument states.
linux-host = echo "$(1), not on $(SYSTEM)" >&2; exit 1
# A target that runs only on a Windows host fails with its reason, which the argument states.
windows-host = echo "$(1), not on $(SYSTEM)" >&2; exit 1

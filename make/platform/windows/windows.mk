# The variables and canned recipes of the root Makefile on Windows, which make/platform/platform.mk includes
# (docs/spec/hosts.md#structure-checks). Windows runs the checks that compile the hosts for Windows and builds the debug
# applications; a target that tests or releases an application fails with the reason.
#
# GNU Make on Windows runs a recipe in the cmd.exe of the system when no sh is on the PATH, so every recipe of this file is a
# command of cmd.exe as well as of sh: it chains commands only with &&, assigns no variable before a command, substitutes no
# command, and leaves each copy and each change of a file to Node. make reports a target that Windows does not implement with
# $(error), which needs no shell.

# rustup installs cargo in $(CARGO_HOME)/bin, which is the folder .cargo of the user profile when CARGO_HOME is not set. Windows
# separates the folders of PATH with a semicolon.
CARGO_HOME ?= $(subst \,/,$(USERPROFILE))/.cargo
export PATH := $(CARGO_HOME)/bin;$(PATH)
# Node finds cargo.exe in the first folder of the exported PATH that holds it, which $(shell) of GNU Make 4.4 receives, and prints
# nothing when no folder holds it. The command has no redirection, because make runs $(shell) with sh when sh is on PATH and with
# cmd.exe otherwise, and the two read a redirection to nul differently: sh writes a file named nul.
export CARGO := $(shell node -e "const { existsSync } = require('fs'), path = require('path'); const found = process.env.PATH.split(path.delimiter).map((folder) => path.join(folder, 'cargo.exe')).find((file) => existsSync(file)); if (found) console.log(found.split(path.sep).join('/'))")

# The Windows hosts call the system through the Windows API of their languages and load no library of packages/native, so mygo
# needs no native library (packages/native/make/platform/windows/windows.mk), and the native test interface of the Go host tests
# calls the Windows API from Go, so no native test library exists to build (docs/spec/hosts.md#windows-state).
NATIVE_MYGO_PREREQUISITES =
build-native-mygo-recipe =
NATIVE_TESTS_PREREQUISITES =
build-native-tests-recipe =
# The link flags of a cgo-free Go program that links no library of packages/native, such as the certificate program of the checks.
GO_PROGRAM_LINK =

# Windows runs each debug application from its application folder <folder>/<host>/soksak (docs/spec/installation.md#application-forms),
# which holds sok-<host>.exe, sok.exe, the pages of gpuikit and the file version.
TAURI_DEBUG_BUNDLE   = target/debug/tauriv2/soksak
WAILS_DEBUG_BUNDLE   = target/debug/wailsv3/soksak
MYGO_DEBUG_BUNDLE    = target/debug/mygo/soksak
GPUKIT_DEBUG_BUNDLE  = target/debug/gpuikit/soksak
TAURI_DEBUG   = $(TAURI_DEBUG_BUNDLE)/sok-tauriv2.exe
WAILS_DEBUG   = $(WAILS_DEBUG_BUNDLE)/sok-wailsv3.exe
MYGO_DEBUG    = $(MYGO_DEBUG_BUNDLE)/sok-mygo.exe
GPUKIT_DEBUG  = $(GPUKIT_DEBUG_BUNDLE)/sok-gpuikit.exe
# A build writes the staging folder <parent>/.staging/soksak of a folder <parent>/soksak and installs it after a check, so a start
# never finds a partial folder (scripts/platform/windows/prepare-app-folder.mjs). The argument is the folder.
staging = $(dir $(1)).staging/$(notdir $(1))
# Creates the staging folder of the folder anew. The first argument is the folder, the second is the application and the third, when
# given, is the folder of the pages that the application reads beside its executable, which the staging folder takes as frontend.
folder-prepare = node scripts/platform/windows/prepare-app-folder.mjs --folder "$(1)" --app "$(2)"$(if $(3), --frontend "$(3)")
# Verifies the staging folder of the folder and installs it at the folder, unless a process executes from the folder.
folder-install = node scripts/platform/windows/prepare-app-folder.mjs --install --folder "$(1)"
# Copies the executable $(1).exe that cargo built with the profile $(2) from the target folder that cargo metadata reports to the path
# $(3), as cargo-copy of the Makefile does in sh, whose command substitution cmd.exe does not have.
cargo-executable-copy = node scripts/platform/windows/copy-cargo-executable.mjs --executable "$(1).exe" --profile "$(2)" --to "$(3)"
# Sets the modification time of the file to now, as touch does in sh.
file-touch = node -e "const now = new Date(); require('fs').utimesSync(process.argv[1], now, now)" "$(1)"

# The Go applications and the sok command line of their folders build without cgo, as on Linux, and without the build tags purego
# and gtk3 of the Linux backend of the Wails fork: the Windows backend of Wails calls WebView2 and the Windows API from Go. make
# exports CGO_ENABLED to the recipes of these targets, because cmd.exe has no assignment before a command.
build-wailsv3 build-mygo: export CGO_ENABLED = 0

# Builds the command line sok (docs/spec/cli.md) in the debug configuration and places it beside the executable of the folder. The
# argument is the folder.
sok-wailsv3 = go build -C packages/sok/go -tags "$(WAILS_DEBUG_TAGS)" -o ../../../$(1)/sok.exe ./src/cmd/sok
sok-mygo = go build -C packages/sok/go -tags "diagnostics dev mygo" -o ../../../$(1)/sok.exe ./src/cmd/sok
sok-tauriv2 = $(CARGO) build --locked -p soksak-sok --features $(TAURI_DEBUG_FEATURES) && $(call cargo-executable-copy,sok,debug,$(1)/sok.exe)
sok-gpuikit = $(CARGO) build --locked -p soksak-sok --features gpuikit,$(TAURI_DEBUG_FEATURES) && $(call cargo-executable-copy,sok,debug,$(1)/sok.exe)

# The recipes of the debug application builds, which write and install the application folder.
define build-tauriv2-recipe
@$(call folder-prepare,$(TAURI_DEBUG_BUNDLE),tauriv2)
@$(call file-touch,apps/tauriv2/src/main.rs)
@$(CARGO) build --locked -p sok-tauriv2 --features $(TAURI_DEBUG_FEATURES)
@$(call cargo-executable-copy,sok-tauriv2,debug,$(call staging,$(TAURI_DEBUG_BUNDLE))/sok-tauriv2.exe)
@$(call sok-tauriv2,$(call staging,$(TAURI_DEBUG_BUNDLE)))
@$(call folder-install,$(TAURI_DEBUG_BUNDLE))
endef
define build-wailsv3-recipe
@$(call folder-prepare,$(WAILS_DEBUG_BUNDLE),wailsv3)
@go build -C apps/wailsv3 -tags "$(WAILS_DEBUG_TAGS)" -o ../../$(call staging,$(WAILS_DEBUG_BUNDLE))/sok-wailsv3.exe ./src
@$(call sok-wailsv3,$(call staging,$(WAILS_DEBUG_BUNDLE)))
@$(call folder-install,$(WAILS_DEBUG_BUNDLE))
endef
define build-mygo-recipe
@$(call folder-prepare,$(MYGO_DEBUG_BUNDLE),mygo)
@go build -C apps/mygo -tags "diagnostics dev" -o ../../$(call staging,$(MYGO_DEBUG_BUNDLE))/sok-mygo.exe ./src
@$(call sok-mygo,$(call staging,$(MYGO_DEBUG_BUNDLE)))
@$(call folder-install,$(MYGO_DEBUG_BUNDLE))
endef
define build-gpuikit-recipe
@$(call folder-prepare,$(GPUKIT_DEBUG_BUNDLE),gpuikit,apps/gpuikit/frontend)
@$(CARGO) build --locked -p sok-gpuikit --features gpuikit,$(TAURI_DEBUG_FEATURES)
@$(call cargo-executable-copy,sok-gpuikit,debug,$(call staging,$(GPUKIT_DEBUG_BUNDLE))/sok-gpuikit.exe)
@$(call sok-gpuikit,$(call staging,$(GPUKIT_DEBUG_BUNDLE)))
@$(call folder-install,$(GPUKIT_DEBUG_BUNDLE))
endef

# A release application of Windows is the zip of its application folder (docs/spec/installation.md#application-forms). Its build
# needs what no specification of the repository states yet: the subsystem of its executables, which decides whether a start opens
# a console, the manifest and the icon that its executables carry, and its signature. The release builds therefore fail with that
# reason until the specification states them.
windows-release = $(error $@ is not implemented on windows: the specification states no subsystem, manifest, icon or signature of a Windows release executable)
build-tauriv2-release-recipe = $(windows-release)
build-wailsv3-release-recipe = $(windows-release)
build-gpuikit-release-recipe = $(windows-release)
build-mygo-release-recipe = $(windows-release)
RELEASE_BUILDS =
release-build =
release-check = $(error $@ is not implemented on windows)
linux-host = $(error $(1), not on $(SYSTEM))
windows-host =

# Install a release

[한국어](install.ko.md)

Each release publishes three macOS arm64 applications, `soksak-<version>-darwin-arm64-wailsv3.zip`, `soksak-<version>-darwin-arm64-tauriv2.zip` and `soksak-<version>-darwin-arm64-mygo.zip`, the names that the core releases of the [registry](../spec/installation.md#application-update) use. Each holds `soksak.app`; they keep their data in separate configuration folders, `app.soksak.wails`, `app.soksak.tauri` and `app.soksak.mygo` ([projects](../spec/projects.md#persistence)). To install more than one, rename the others, for example `soksak (Tauri).app`.

Each release also publishes two Linux arm64 applications, `soksak-<version>-linux-arm64-wailsv3.tar.gz` and `soksak-<version>-linux-arm64-tauriv2.tar.gz`; a release has no Linux application of mygo, whose host refuses to start on Linux ([application forms](../spec/installation.md#application-forms)). Each holds the application folder `soksak/`, which can be kept in any folder; extract it and start `soksak/sok-<host>` ([application forms](../spec/installation.md#application-forms)). The Linux applications need GTK 3 and WebKitGTK 4.1 of the system.

The applications are not signed with a Developer ID or notarized, so macOS refuses the first start of a downloaded copy. To install one:

1. Open the zip file and move `soksak.app` to `Applications`.
2. Start it once. macOS reports that it cannot verify the application.
3. Open System Settings, Privacy & Security, and choose Open Anyway for `soksak.app`; then start it again and confirm Open.

Alternatively, remove the download quarantine in Terminal before the first start: `xattr -dr com.apple.quarantine /Applications/soksak.app`.

Memory saver is on by default: it unloads the hidden tabs of plugins that declare `surface.unload` and restores them when they are shown again ([memory saver](../spec/plugins.md#memory-saver)).

On its first start the application installs the starter plugins from the public registry `https://soksak-app.github.io/registry/index.json` ([first run](../spec/installation.md#first-run)).

The macOS application prepares the user PATH registration on startup. A new login shell can then find `sok` on PATH. Settings controls the registration in the agent group. [User PATH registration](../spec/cli.md#user-path-registration)

## Local development links

For local development, each dependency location is assumed to be installed, and each is linked to its development directory with a symbolic link. Repositories are never cloned or copied for this. A build that follows such a link does not check out revisions, change sparse-checkout settings, or reject editable source because it differs from a release pin; source identity is recorded separately from release verification. Linked sources and real installations are consumed through the same declared installed paths, without Git metadata. Dependency installation and release-pin validation belong to a separate installation stage. Paths resolve from declarations or discovery (manifests, module resolution, build variables), never from assumed relative locations.

No step of this repository keeps a development link across a package-manager install. An install reads the release pin in `package.json` as the declaration of each dependency, and it replaces the symbolic link at the dependency location with the pinned package. After an install, the developer creates the link again.

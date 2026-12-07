# Local development of the application and its parts

[한국어](local-development.ko.md)

Core, the plugins and the sidecars are developed and proved on local builds, in disposable application instances, before anything is
released. A release ends up installed in fixed places. Local development builds each part from its local source and puts the output
directly into those places of an instance, with the files, layout and records that an installation of the same version leaves, so the
instance runs what an installation would run. No local registry index and no `file:` release stands in for an installation.

The dependencies of a build are still linked as [local development links](install.md#local-development-links) state; this document is
about the places where an instance reads the built parts.

## Installed places

`<config dir>` is the folder given to the application with `--config-dir`. Each disposable instance has its own; the configuration of the
person's application is never used.

| Part | Built output | Installed place | Record |
| --- | --- | --- | --- |
| core (mygo) | `make build-mygo`: `target/debug/sok-mygo.app` | the application bundle that the instance starts | none |
| plugin | `pnpm pack` of the plugin | `<config dir>/plugins/<id>/<version>/`: the `package/` entries of the pack, in a folder of mode 0700 | `plugins` entry of `<config dir>/plugins/installed.json` |
| sidecar | `npm pack` of the built sidecar folder (`make release`) | `<config dir>/sidecars/<file name>/<version>/<platform>/`: the `package/` entries with their modes, in a folder of mode 0700 | `sidecars` entry of `<config dir>/plugins/installed.json` |

`<file name>` is the sidecar name without `@` and with `/` as `-`, such as `soksak-sidecar-vt-alacritty`
([installation layout](../spec/installation.md#installation-layout)). Only the folder of the version in use is kept.

`plugins/installed.json` is the file of [installation layout](../spec/installation.md#installation-layout), written as the installer
writes it: two-space JSON with a final newline, plugins and sidecars sorted by key, each plugin `{version, path, enabled, sidecars}` with
the sidecar ranges of its `plugin.json`, and each sidecar that an installed plugin names `{version, path}`:

```json
{
  "format": 3,
  "plugins": {
    "terminal": {
      "version": "0.0.67",
      "path": "plugins/terminal/0.0.67",
      "enabled": true,
      "sidecars": {
        "@soksak/sidecar-vt-alacritty": "^0.0.54"
      }
    }
  },
  "sidecars": {
    "@soksak/sidecar-vt-alacritty": {
      "version": "0.0.54",
      "path": "sidecars/soksak-sidecar-vt-alacritty/0.0.54/darwin-arm64"
    }
  }
}
```

An instance has no `plugins/registry.json`: no registry is configured, so the start reads no index and updates no plugin
([update at start](../spec/installation.md#update-at-start)), and the settings tab lists no newest version. An existing `installed.json`
means no starter job ([first run](../spec/installation.md#first-run)).

### The plugin API of core

The mygo executable `Contents/MacOS/sok-mygo` embeds its frontend with `go:embed` ([frontend and executables](../spec/hosts.md#frontend-and-executables)):
the core root that the view import map names as `soksak://core/`, with the plugin API at
`soksak://core/modules/@soksak/plugin-api/` (`index.js`, `view.js`, `ui.js`, `screen-hash.js` and the modules they import). The bundle
holds no separate file of it. The same bytes as files are the staged folder `apps/mygo/src/frontend/` of the build that made the bundle,
with the plugin API in `apps/mygo/src/frontend/modules/@soksak/plugin-api/`. A plugin's tests and type checks that need the plugin API
of the core they run against read it from a copy of that staged folder taken with the bundle; a check that every file of the copy is in
the executable byte for byte ties the copy to the bundle.

## Taking a new build in a running instance

| Part | What the instance needs | Why |
| --- | --- | --- |
| plugin, same sidecar record | `host.window.reload` of each window | the hosts read `installed.json` and the plugin files for each request, and the reload starts the workbench again ([applying a change](../spec/installation.md#applying-a-change)) |
| plugin whose sidecar record changes | quit and start the application | the host declares sidecars when it starts and after its own plugin operations ([serving installed plugins](../spec/installation.md#serving-installed-plugins)); a written `installed.json` is not such an operation |
| sidecar (persistent) | end the service process with SIGTERM | the host revives the lost connection and respawns a dead service from the executable that `installed.json` records ([service transport](../spec/persistent-services.md#closing-and-recovery)); the sessions of that service end, and each terminal tab starts a new session |
| core | `host.quit`, build, start with the same `--config-dir` | the build replaces the bundle that the process runs; the quit keeps the persistent services, and the windows start at the home, so the project is opened again with `core.project.open` and its layout comes back |

The new folder of a plugin or sidecar replaces the old one by one rename, so a running process keeps the files that it opened. A sidecar
service that outlives a quit keeps running its old executable until it ends, so a new sidecar build ends it whether the application runs
or not. Same-version builds never show as `outdated` in `host.sidecars`, because the version does not change.

## Checks of an instance

- The running application: the executable that `endpoint.json` names is the running process, its sha256 is the sha256 of the build, the
  process maps the file of that inode, and every file of the staged core root is in the executable.
- The installed layout: the same packs are installed with the installer into a scratch configuration folder (`sok registry use` of a
  scratch index and `sok plugin install` of each plugin). `plugins/installed.json` is the same bytes, and `plugins/` and `sidecars/`
  hold the same paths, modes, sizes and sha256. The only other file of the scratch folder is its `plugins/registry.json`.
- The running sidecar: the service process runs the installed executable (same inode) whose sha256 is the sha256 of the build.
- The window: a still capture with `diagnostics.window.draw-covered` held, because a covered window draws no image region.

## Records an instance leaves

An agent CLI started in an instance writes into the home of the person: the `projects` key of `~/.claude.json` for the project folder,
`~/.claude/projects/<folder>`, `~/.claude/session-env/<session>` and `~/.claude/tasks/session-<first eight characters of the session>`,
and `[projects."<folder>"]` of `~/.codex/config.toml`. Removing an instance removes, after a backup, only the records of its temporary
project folders and of the sessions that its `projects.json` records for them.

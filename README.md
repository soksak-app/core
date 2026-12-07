# soksak

[한국어](README.ko.md)

A workspace for the soksak layout library, its workbench frontend, plugins, and applications.

| Directory | Contents |
| --- | --- |
| [`packages/soksak`](packages/soksak/README.md) | Headless soksak layout library |
| [`packages/workbench`](docs/spec/plugins.md) | Workbench frontend and plugin loading |
| [`packages/plugin-api`](docs/spec/plugins.md) | Plugin and environment formats |
| [`packages/host`](docs/spec/hosts.md) | Go and Rust language host libraries and the Wails v3 and Tauri v2 framework adapters |
| [`apps`](apps/README.md) | Browser, Wails, and Tauri applications |
| [`packages/native`](docs/spec/hosts.md#packagesnative) | Shared native library of the hosts |
| [`packages/process-identity`](docs/spec/process-identity.md) | Process display identity library of the sidecars |
| `e2e` | Window checks for running native applications |

Plugins and sidecars live in their own repositories ([repositories](docs/spec/plugins.md#repositories)).

```sh
make install
make test-all
pnpm test
```

- [Layout rules and API](packages/soksak/docs/layout.md)
- [Applications](apps/README.md)
- [Plugins and application environments](docs/spec/plugins.md)
- [Projects, settings, and windows](docs/spec/projects.md)
- [Settings tab](docs/spec/settings.md)
- [Native hosts](docs/spec/hosts.md)
- [Native surface placement](docs/spec/native-surfaces.md)
- [data-native-modal](docs/spec/native-modals.md)
- [Install a release](docs/operations/install.md)
- [Local development of the application and its parts](docs/operations/local-development.md)
- [Private native APIs and update review](docs/operations/private-native-apis.md)
- [Implementation, validation, and release status](docs/features.md)
- [Changes](CHANGELOG.md)
- [Development and required checks](AGENTS.md)

MIT license: [LICENSE](LICENSE).

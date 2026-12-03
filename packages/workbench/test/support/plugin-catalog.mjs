// The replies of the plugin page that the page-wire tests of the plugin page declare with wire.declareReply. Each value names its source in
// a comment: "shared" is a value of the shared case library-plugins-list at 1d0e832fd. The maker is "soksak" in the shared case, which the
// tests assert on the menu text; the manifests under e2e/fixtures name "soksak fixtures", and a change of the maker would change the text
// that the tests assert, so the shared value stays. No fixture plugin is named db, tty, kept, lone or plain, so the scenario identities,
// their versions and their sidecars keep the shared case values. The plugin index and the installed state are declared by pluginsState,
// and the install and the update state by pluginsRun and appUpdateState.

// shared: the core version of the plugin page, which the update state reports as current.
const CORE = "0.0.24";

// shared: the index of the plugin page, the five scenario plugins of library-plugins-list. maker is the fixture maker.
const MAKER = "soksak"; // shared
const REGISTRY = "file:///registry/index.json"; // shared
function entry(id, package_, name, description, repository, versions) {
  return { id, package: package_, name, description, license: "MIT", repository, maker: MAKER, categories: [], updated: "2026-11-01", installs: 7, versions }; // license, updated, installs, categories: shared
}
function release(version, engines, sidecars) {
  return { version, release: { url: `https://example.test/${version}.tgz`, sha256: "0".repeat(64) }, engines: { soksak: engines }, sidecars, plugins: {} }; // shared
}
const index = {
  plugins: [
    entry("db", "@x/db", "DB", "데이터베이스 표면.", "https://example.test/db", [release("2.0.0", CORE, { "@x/db": "^1.0.0" })]),
    entry("tty", "@x/tty", "터미널", "명령을 실행하는 표면.", "https://example.test/tty", [release("0.1.0", CORE, { "@scope/sidecar-probe": "^0.1.0" }), release("0.2.0", CORE, { "@scope/sidecar-probe": "^0.1.0" })]),
    entry("kept", "@x/kept", "kept", "", "https://example.test/kept", [release("3.0.0", "0.0.30", {})]),
    entry("lone", "@x/lone", "lone", "", "https://example.test/lone", [release("1.0.0", "0.0.30", {})]),
    entry("plain", "@x/plain", "plain", "", "https://example.test/plain", [release("1.0.0", CORE, {})]),
  ],
  revoked: { plugins: [] }, // shared
};
const installed = {
  format: 3, // shared
  plugins: {
    tty: { version: "0.1.0", path: "plugins/tty/0.1.0", enabled: true, sidecars: { "@scope/sidecar-probe": "^0.1.0" } }, // shared
    kept: { version: "2.0.0", path: "plugins/kept/2.0.0", enabled: true, sidecars: {} }, // shared
    plain: { version: "1.0.0", path: "plugins/plain/1.0.0", enabled: false, sidecars: {} }, // shared
    db: { version: "2.0.0", path: "plugins/db/2.0.0", enabled: true, sidecars: { "@x/db": "^1.0.0" } }, // shared
  },
  sidecars: { "@scope/sidecar-probe": { version: "0.1.2", path: "sidecars/scope-sidecar-probe/0.1.2/darwin-arm64" } }, // shared
};
const held = [
  { plugin: "plain", action: "enable", version: "1.0.0", error: "plugin plain 1.0.0: sidecar @x/plain 0.2.0 waits for the end of its running service unknown", sidecars: [{ sidecar: "@x/plain", planned: "0.2.0", running: null, sessions: null }] }, // shared
  { plugin: "tty", action: "update", version: "0.2.0", error: "plugin tty 0.2.0: sidecar @scope/sidecar-probe 0.1.3 waits for the end of its running service 0.1.2", sidecars: [{ sidecar: "@scope/sidecar-probe", planned: "0.1.3", running: "0.1.2", sessions: 2 }] }, // shared
];

/** The replies of pluginsState in the order of the reads of the plugin page: before the install of db ends, and after it (shared). */
export const pluginsStateSequence = [
  {
    "result": {
      "core": "0.0.24",
      "registry": "file:///registry/index.json",
      "index": {
        "plugins": [
          {
            "id": "db",
            "package": "@x/db",
            "name": "DB",
            "description": "데이터베이스 표면.",
            "license": "MIT",
            "repository": "https://example.test/db",
            "maker": "soksak",
            "categories": [],
            "updated": "2026-11-01",
            "installs": 7,
            "versions": [
              {
                "version": "2.0.0",
                "release": {
                  "url": "https://example.test/db-2.0.0.tgz",
                  "sha256": "0000000000000000000000000000000000000000000000000000000000000000"
                },
                "engines": {
                  "soksak": "0.0.24"
                },
                "sidecars": {
                  "@x/db": "^1.0.0"
                },
                "plugins": {}
              }
            ]
          },
          {
            "id": "tty",
            "package": "@x/tty",
            "name": "터미널",
            "description": "명령을 실행하는 표면.",
            "license": "MIT",
            "repository": "https://example.test/tty",
            "maker": "soksak",
            "categories": [],
            "updated": "2026-11-01",
            "installs": 7,
            "versions": [
              {
                "version": "0.1.0",
                "release": {
                  "url": "https://example.test/tty-0.1.0.tgz",
                  "sha256": "0000000000000000000000000000000000000000000000000000000000000000"
                },
                "engines": {
                  "soksak": "0.0.24"
                },
                "sidecars": {
                  "@scope/sidecar-probe": "^0.1.0"
                },
                "plugins": {}
              },
              {
                "version": "0.2.0",
                "release": {
                  "url": "https://example.test/tty-0.2.0.tgz",
                  "sha256": "0000000000000000000000000000000000000000000000000000000000000000"
                },
                "engines": {
                  "soksak": "0.0.24"
                },
                "sidecars": {
                  "@scope/sidecar-probe": "^0.1.0"
                },
                "plugins": {}
              }
            ]
          },
          {
            "id": "kept",
            "package": "@x/kept",
            "name": "kept",
            "description": "",
            "license": "MIT",
            "repository": "https://example.test/kept",
            "maker": "soksak",
            "categories": [],
            "updated": "2026-11-01",
            "installs": 7,
            "versions": [
              {
                "version": "3.0.0",
                "release": {
                  "url": "https://example.test/kept-3.0.0.tgz",
                  "sha256": "0000000000000000000000000000000000000000000000000000000000000000"
                },
                "engines": {
                  "soksak": "0.0.30"
                },
                "sidecars": {},
                "plugins": {}
              }
            ]
          },
          {
            "id": "lone",
            "package": "@x/lone",
            "name": "lone",
            "description": "",
            "license": "MIT",
            "repository": "https://example.test/lone",
            "maker": "soksak",
            "categories": [],
            "updated": "2026-11-01",
            "installs": 7,
            "versions": [
              {
                "version": "1.0.0",
                "release": {
                  "url": "https://example.test/lone-1.0.0.tgz",
                  "sha256": "0000000000000000000000000000000000000000000000000000000000000000"
                },
                "engines": {
                  "soksak": "0.0.30"
                },
                "sidecars": {},
                "plugins": {}
              }
            ]
          },
          {
            "id": "plain",
            "package": "@x/plain",
            "name": "plain",
            "description": "",
            "license": "MIT",
            "repository": "https://example.test/plain",
            "maker": "soksak",
            "categories": [],
            "updated": "2026-11-01",
            "installs": 7,
            "versions": [
              {
                "version": "1.0.0",
                "release": {
                  "url": "https://example.test/plain-1.0.0.tgz",
                  "sha256": "0000000000000000000000000000000000000000000000000000000000000000"
                },
                "engines": {
                  "soksak": "0.0.24"
                },
                "sidecars": {},
                "plugins": {}
              }
            ]
          }
        ],
        "revoked": {
          "plugins": []
        }
      },
      "folders": 3,
      "installed": {
        "format": 3,
        "plugins": {
          "tty": {
            "version": "0.1.0",
            "path": "plugins/tty/0.1.0",
            "enabled": true,
            "sidecars": {
              "@scope/sidecar-probe": "^0.1.0"
            }
          },
          "kept": {
            "version": "2.0.0",
            "path": "plugins/kept/2.0.0",
            "enabled": true,
            "sidecars": {}
          },
          "plain": {
            "version": "1.0.0",
            "path": "plugins/plain/1.0.0",
            "enabled": false,
            "sidecars": {}
          }
        },
        "sidecars": {
          "@scope/sidecar-probe": {
            "version": "0.1.2",
            "path": "sidecars/scope-sidecar-probe/0.1.2/darwin-arm64"
          }
        }
      },
      "firstRun": false,
      "starter": null,
      "held": [
        {
          "plugin": "plain",
          "action": "enable",
          "version": "1.0.0",
          "error": "plugin plain 1.0.0: sidecar @x/plain 0.2.0 waits for the end of its running service unknown",
          "sidecars": [
            {
              "sidecar": "@x/plain",
              "planned": "0.2.0",
              "running": null,
              "sessions": null
            }
          ]
        },
        {
          "plugin": "tty",
          "action": "update",
          "version": "0.2.0",
          "error": "plugin tty 0.2.0: sidecar @scope/sidecar-probe 0.1.3 waits for the end of its running service 0.1.2",
          "sidecars": [
            {
              "sidecar": "@scope/sidecar-probe",
              "planned": "0.1.3",
              "running": "0.1.2",
              "sessions": 2
            }
          ]
        }
      ]
    }
  },
  {
    "result": {
      "core": "0.0.24",
      "registry": "file:///registry/index.json",
      "index": {
        "plugins": [
          {
            "id": "db",
            "package": "@x/db",
            "name": "DB",
            "description": "데이터베이스 표면.",
            "license": "MIT",
            "repository": "https://example.test/db",
            "maker": "soksak",
            "categories": [],
            "updated": "2026-11-01",
            "installs": 7,
            "versions": [
              {
                "version": "2.0.0",
                "release": {
                  "url": "https://example.test/db-2.0.0.tgz",
                  "sha256": "0000000000000000000000000000000000000000000000000000000000000000"
                },
                "engines": {
                  "soksak": "0.0.24"
                },
                "sidecars": {
                  "@x/db": "^1.0.0"
                },
                "plugins": {}
              }
            ]
          },
          {
            "id": "tty",
            "package": "@x/tty",
            "name": "터미널",
            "description": "명령을 실행하는 표면.",
            "license": "MIT",
            "repository": "https://example.test/tty",
            "maker": "soksak",
            "categories": [],
            "updated": "2026-11-01",
            "installs": 7,
            "versions": [
              {
                "version": "0.1.0",
                "release": {
                  "url": "https://example.test/tty-0.1.0.tgz",
                  "sha256": "0000000000000000000000000000000000000000000000000000000000000000"
                },
                "engines": {
                  "soksak": "0.0.24"
                },
                "sidecars": {
                  "@scope/sidecar-probe": "^0.1.0"
                },
                "plugins": {}
              },
              {
                "version": "0.2.0",
                "release": {
                  "url": "https://example.test/tty-0.2.0.tgz",
                  "sha256": "0000000000000000000000000000000000000000000000000000000000000000"
                },
                "engines": {
                  "soksak": "0.0.24"
                },
                "sidecars": {
                  "@scope/sidecar-probe": "^0.1.0"
                },
                "plugins": {}
              }
            ]
          },
          {
            "id": "kept",
            "package": "@x/kept",
            "name": "kept",
            "description": "",
            "license": "MIT",
            "repository": "https://example.test/kept",
            "maker": "soksak",
            "categories": [],
            "updated": "2026-11-01",
            "installs": 7,
            "versions": [
              {
                "version": "3.0.0",
                "release": {
                  "url": "https://example.test/kept-3.0.0.tgz",
                  "sha256": "0000000000000000000000000000000000000000000000000000000000000000"
                },
                "engines": {
                  "soksak": "0.0.30"
                },
                "sidecars": {},
                "plugins": {}
              }
            ]
          },
          {
            "id": "lone",
            "package": "@x/lone",
            "name": "lone",
            "description": "",
            "license": "MIT",
            "repository": "https://example.test/lone",
            "maker": "soksak",
            "categories": [],
            "updated": "2026-11-01",
            "installs": 7,
            "versions": [
              {
                "version": "1.0.0",
                "release": {
                  "url": "https://example.test/lone-1.0.0.tgz",
                  "sha256": "0000000000000000000000000000000000000000000000000000000000000000"
                },
                "engines": {
                  "soksak": "0.0.30"
                },
                "sidecars": {},
                "plugins": {}
              }
            ]
          },
          {
            "id": "plain",
            "package": "@x/plain",
            "name": "plain",
            "description": "",
            "license": "MIT",
            "repository": "https://example.test/plain",
            "maker": "soksak",
            "categories": [],
            "updated": "2026-11-01",
            "installs": 7,
            "versions": [
              {
                "version": "1.0.0",
                "release": {
                  "url": "https://example.test/plain-1.0.0.tgz",
                  "sha256": "0000000000000000000000000000000000000000000000000000000000000000"
                },
                "engines": {
                  "soksak": "0.0.24"
                },
                "sidecars": {},
                "plugins": {}
              }
            ]
          }
        ],
        "revoked": {
          "plugins": []
        }
      },
      "folders": 4,
      "installed": {
        "format": 3,
        "plugins": {
          "tty": {
            "version": "0.1.0",
            "path": "plugins/tty/0.1.0",
            "enabled": true,
            "sidecars": {
              "@scope/sidecar-probe": "^0.1.0"
            }
          },
          "kept": {
            "version": "2.0.0",
            "path": "plugins/kept/2.0.0",
            "enabled": true,
            "sidecars": {}
          },
          "plain": {
            "version": "1.0.0",
            "path": "plugins/plain/1.0.0",
            "enabled": false,
            "sidecars": {}
          },
          "db": {
            "version": "2.0.0",
            "path": "plugins/db/2.0.0",
            "enabled": true,
            "sidecars": {
              "@x/db": "^1.0.0"
            }
          }
        },
        "sidecars": {
          "@scope/sidecar-probe": {
            "version": "0.1.2",
            "path": "sidecars/scope-sidecar-probe/0.1.2/darwin-arm64"
          }
        }
      },
      "firstRun": false,
      "starter": null,
      "held": [
        {
          "plugin": "plain",
          "action": "enable",
          "version": "1.0.0",
          "error": "plugin plain 1.0.0: sidecar @x/plain 0.2.0 waits for the end of its running service unknown",
          "sidecars": [
            {
              "sidecar": "@x/plain",
              "planned": "0.2.0",
              "running": null,
              "sessions": null
            }
          ]
        },
        {
          "plugin": "tty",
          "action": "update",
          "version": "0.2.0",
          "error": "plugin tty 0.2.0: sidecar @scope/sidecar-probe 0.1.3 waits for the end of its running service 0.1.2",
          "sidecars": [
            {
              "sidecar": "@scope/sidecar-probe",
              "planned": "0.1.3",
              "running": "0.1.2",
              "sessions": 2
            }
          ]
        }
      ]
    }
  }
]; // shared

/**
 * The pluginsState reply `reply` in which the registry version 2.0.0 of db names lone, which the index lists and no state installs, so db
 * has a missing dependency (docs/spec/installation.md#plugin-states).
 */
export function needingLone(reply) {
  const next = structuredClone(reply);
  next.result.index.plugins.find((plugin) => plugin.id === "db").versions[0].plugins = { lone: "^1.0.0" };
  return next;
}

/** The reply of pluginsRun install of db at version 2.0.0, whose sidecar is at 1.0.1. */
export const installDb = {
  result: {
    plugin: { version: "2.0.0", path: "plugins/db/2.0.0", enabled: true, sidecars: { "@x/db": "^1.0.0" } }, // shared
    sidecars: { "@x/db": "1.0.1" }, // shared
  },
};

/** The reply of appUpdateState: the core version is current and no update is available. */
export const appUpdateState = { result: { version: CORE, available: null } }; // shared

// shared: the outdated persistent services of the plugin page. No e2e fixture carries these sidecar names; the shared case has them.
/** The reply of sidecarsOutdated: one removed service that runs with one session, and one outdated service with two sessions. */
export const sidecarsOutdated = {
  result: [
    { sidecar: "@fixture/sidecar-removed", running: "0.0.5", installed: null, sessions: 1, surfaces: ["surface-1"] }, // shared
    { sidecar: "@fixture/sidecar-service", running: "0.0.3", installed: "0.0.7", sessions: 2, surfaces: ["surface-2", "surface-3"] }, // shared
  ],
};

// shared: the first update state of the core 0.0.8, which offers the release 0.0.9 from the release page of the shared case
// library-app-update-operations. The release page of the app update case is a test scenario value; no e2e fixture carries it.
/** The reply of appUpdateState for the core 0.0.8 with the release 0.0.9 available. */
export const appUpdateAvailable = {
  result: {
    version: "0.0.8", // shared
    available: { version: "0.0.9", release: { url: "https://github.com/soksak-app/core/releases/download/v0.0.9/soksak-0.0.9.tar.gz" } }, // shared
  },
};

// shared: the plugin state of the core 0.0.8 of the shared case library-app-update-operations. Its plugins notes and tty are scenario values
// that no e2e fixture carries; the versions 0.3.0 of tty requires the core 0.0.9, which makes its notice of an incompatible plugin.
/** The reply of pluginsState for the core 0.0.8: the notes and tty plugins, one of them with a version that needs the core 0.0.9. */
export const pluginsStateCore008 = {
  result: {
    core: "0.0.8", // shared
    registry: REGISTRY, // shared
    index: {
      plugins: [
        { id: "notes", name: "Notes", description: "Notes plugin.", maker: MAKER, categories: [], updated: "2026-11-01", installs: 7, versions: [{ version: "1.0.0", engines: { soksak: "0.0.8" }, sidecars: {}, plugins: {} }] }, // shared
        { id: "tty", name: "Terminal", description: "Terminal plugin.", maker: MAKER, categories: [], updated: "2026-11-01", installs: 7, versions: [
          { version: "0.2.0", engines: { soksak: "0.0.8" }, sidecars: {}, plugins: {} }, // shared
          { version: "0.3.0", engines: { soksak: "0.0.9" }, sidecars: {}, plugins: {} }, // shared
          { version: "0.4.0", engines: { soksak: "0.0.8" }, sidecars: {}, plugins: {} }, // shared
        ] },
      ],
      revoked: { plugins: [] }, // shared
    },
    folders: 2, // shared
    installed: { plugins: { notes: { version: "1.0.0", enabled: true, sidecars: {} }, tty: { version: "0.2.0", enabled: true, sidecars: {} } }, sidecars: {} }, // shared
  },
};

// shared: the plugin state of the browse page, copied from the shared case settings-browse-preview at 1d0e832fd. Its plugins are scenario
// values (ghost, pad and others) that no e2e fixture carries; each value is the value of that case.
/** The reply of pluginsState for the browse page: the catalog index with the plugins that the browse searches find. */
export const pluginsStateBrowse = {
  "result": {
    "core": "0.0.24",
    "registry": "file:///registry/index.json",
    "index": {
      "plugins": [
        {
          "id": "ghost",
          "package": "@x/ghost",
          "name": "고스트",
          "description": "고스트 표면.",
          "maker": "soksak",
          "categories": [],
          "updated": "2026-11-01",
          "installs": 10,
          "versions": [
            {
              "version": "1.0.0",
              "engines": {
                "soksak": "*"
              },
              "sidecars": {},
              "plugins": {}
            }
          ]
        },
        {
          "id": "pad",
          "package": "@x/pad",
          "name": "패드",
          "description": "패드 표면.",
          "maker": "soksak",
          "categories": [],
          "updated": "2026-11-01",
          "installs": 20,
          "versions": [
            {
              "version": "1.2.0",
              "engines": {
                "soksak": "*"
              },
              "sidecars": {},
              "plugins": {
                "@x/tty": "^0.1.0",
                "@x/ghost": "^1.0.0"
              }
            }
          ]
        },
        {
          "id": "tty",
          "package": "@x/tty",
          "name": "터미널",
          "description": "터미널 표면.",
          "maker": "soksak",
          "categories": [],
          "updated": "2026-11-01",
          "installs": 30,
          "versions": [
            {
              "version": "0.1.0",
              "engines": {
                "soksak": "*"
              },
              "sidecars": {},
              "plugins": {}
            }
          ]
        }
      ],
      "revoked": {
        "plugins": [],
        "sidecars": [],
        "core": []
      }
    },
    "folders": 1,
    "installed": {
      "format": 4,
      "plugins": {
        "tty": {
          "version": "0.1.0",
          "enabled": true,
          "sidecars": {}
        }
      },
      "sidecars": {}
    }
  }
};

// shared: the setup parts of the settings agent page, copied from the shared case setup-parts-settings at 1d0e832fd. Its paths and parts
// are scenario values of the setup, which no e2e fixture carries. setupState is read three times in that case, in the order of the calls:
// the parts before the install, the parts after the change of the path, and the parts after the install ended with an error.
/** The replies of setupState in the order of the reads: before the install, after the path change, and after the install ended. */
export const setupStateSequence = [
  {
    "result": {
      "parts": [
        {
          "part": "path",
          "file": "/Users/person/.local/bin/sok",
          "enabled": true,
          "state": "missing",
          "step": "",
          "reason": "absent"
        },
        {
          "part": "skill",
          "file": "/Users/person/.claude/skills/soksak/SKILL.md",
          "state": "missing",
          "step": "/Applications/soksak.app/Contents/MacOS/sok skill install",
          "reason": "differs"
        },
        {
          "part": "mcp",
          "file": "/Users/person/.claude.json",
          "state": "missing",
          "step": "/Applications/soksak.app/Contents/MacOS/sok mcp install",
          "reason": "absent"
        },
        {
          "part": "hook",
          "file": "/Users/person/.claude/settings.json",
          "state": "missing",
          "step": "/Applications/soksak.app/Contents/MacOS/sok setup install hook",
          "reason": "absent"
        }
      ]
    }
  },
  {
    "result": {
      "parts": [
        {
          "part": "skill",
          "file": "/Users/person/.claude/skills/soksak/SKILL.md",
          "state": "error",
          "step": "/Applications/soksak.app/Contents/MacOS/sok skill install",
          "error": "read /Users/person/.claude/skills/soksak/SKILL.md: permission denied"
        }
      ]
    }
  },
  {
    "result": {
      "parts": []
    }
  }
];
/** The reply of setupInstall of the skill and mcp parts. */
export const setupInstallReply = {
  "result": {
    "parts": [
      {
        "part": "path",
        "file": "/Users/person/.local/bin/sok",
        "enabled": true,
        "state": "missing",
        "step": "",
        "reason": "absent",
        "changed": false
      },
      {
        "part": "skill",
        "file": "/Users/person/.claude/skills/soksak/SKILL.md",
        "state": "ok",
        "step": "/Applications/soksak.app/Contents/MacOS/sok skill install",
        "changed": true
      },
      {
        "part": "mcp",
        "file": "/Users/person/.claude.json",
        "state": "ok",
        "step": "/Applications/soksak.app/Contents/MacOS/sok mcp install",
        "changed": true
      },
      {
        "part": "hook",
        "file": "/Users/person/.claude/settings.json",
        "state": "ok",
        "step": "/Applications/soksak.app/Contents/MacOS/sok setup install hook",
        "changed": false
      }
    ]
  }
};
/** The reply of setupChange of the path part. */
export const setupChangeReply = {
  "result": {
    "parts": [
      {
        "part": "path",
        "file": "/Users/person/.local/bin/sok",
        "enabled": false,
        "state": "ok",
        "step": ""
      },
      {
        "part": "skill",
        "file": "/Users/person/.claude/skills/soksak/SKILL.md",
        "state": "ok",
        "step": "/Applications/soksak.app/Contents/MacOS/sok skill install"
      },
      {
        "part": "mcp",
        "file": "/Users/person/.claude.json",
        "state": "ok",
        "step": "/Applications/soksak.app/Contents/MacOS/sok mcp install"
      },
      {
        "part": "hook",
        "file": "/Users/person/.claude/settings.json",
        "state": "ok",
        "step": "/Applications/soksak.app/Contents/MacOS/sok setup install hook"
      }
    ]
  }
};

/** The reply of pluginsState with one installed plugin, tty, and two plugin folders: no plugin has a problem or an update. */
export const pluginsStateFolders = {
  result: {
    core: "0.0.24",
    registry: "file:///registry/index.json",
    index: {
      plugins: [
        {
          id: "ghost",
          package: "@x/ghost",
          name: "고스트",
          description: "고스트 표면.",
          maker: "soksak",
          categories: [],
          updated: "2026-11-01",
          installs: 7,
          versions: [
            {
              version: "1.0.0",
              engines: {
                soksak: "*"
              },
              sidecars: {},
              plugins: {}
            }
          ]
        },
        {
          id: "pad",
          package: "@x/pad",
          name: "패드",
          description: "패드 표면.",
          maker: "soksak",
          categories: [],
          updated: "2026-11-01",
          installs: 7,
          versions: [
            {
              version: "1.2.0",
              engines: {
                soksak: "*"
              },
              sidecars: {},
              plugins: {
                "@x/tty": "^0.1.0",
                "@x/ghost": "^1.0.0"
              }
            }
          ]
        },
        {
          id: "tty",
          package: "@x/tty",
          name: "터미널",
          description: "터미널 표면.",
          maker: "soksak",
          categories: [],
          updated: "2026-11-01",
          installs: 7,
          versions: [
            {
              version: "0.1.0",
              engines: {
                soksak: "*"
              },
              sidecars: {},
              plugins: {}
            }
          ]
        }
      ],
      revoked: {
        plugins: [],
        sidecars: [],
        core: []
      }
    },
    installed: {
      format: 3,
      plugins: {
        tty: {
          version: "0.1.0",
          enabled: true,
          sidecars: {}
        }
      },
      sidecars: {}
    },
    folders: 2
  }
};

/** The reply of pluginsState in which pad is available and requires tty, which is installed, and ghost, which installs with pad. */
export const pluginsStatePadPreview = {
  result: {
    core: "0.0.24",
    registry: "file:///registry/index.json",
    index: {
      plugins: [
        {
          id: "ghost",
          package: "@x/ghost",
          name: "고스트",
          description: "고스트 표면.",
          maker: "soksak",
          categories: [],
          updated: "2026-11-01",
          installs: 10,
          versions: [
            {
              version: "1.0.0",
              engines: {
                soksak: "*"
              },
              sidecars: {},
              plugins: {}
            }
          ]
        },
        {
          id: "pad",
          package: "@x/pad",
          name: "패드",
          description: "패드 표면.",
          maker: "soksak",
          categories: [],
          updated: "2026-11-01",
          installs: 20,
          versions: [
            {
              version: "1.2.0",
              engines: {
                soksak: "*"
              },
              sidecars: {},
              plugins: {
                "@x/tty": "^0.1.0",
                "@x/ghost": "^1.0.0"
              }
            }
          ]
        },
        {
          id: "tty",
          package: "@x/tty",
          name: "터미널",
          description: "터미널 표면.",
          maker: "soksak",
          categories: [],
          updated: "2026-11-01",
          installs: 30,
          versions: [
            {
              version: "0.1.0",
              engines: {
                soksak: "*"
              },
              sidecars: {},
              plugins: {}
            }
          ]
        }
      ],
      revoked: {
        plugins: [],
        sidecars: [],
        core: []
      }
    },
    folders: 1,
    installed: {
      format: 4,
      plugins: {
        tty: {
          version: "0.1.0",
          enabled: true,
          sidecars: {}
        }
      },
      sidecars: {}
    }
  }
};

/** The reply of pluginsState of the page Browse: the index lists ghost, pad and tty, and tty is installed. */
export const pluginsStateBrowsePreview = {
  result: {
    core: "0.0.24",
    registry: "file:///registry/index.json",
    index: {
      plugins: [
        {
          id: "ghost",
          package: "@x/ghost",
          name: "고스트",
          description: "고스트 표면.",
          maker: "soksak",
          categories: [],
          updated: "2026-11-01",
          installs: 10,
          versions: [
            {
              version: "1.0.0",
              engines: {
                soksak: "*"
              },
              sidecars: {},
              plugins: {}
            }
          ]
        },
        {
          id: "pad",
          package: "@x/pad",
          name: "패드",
          description: "패드 표면.",
          maker: "soksak",
          categories: [],
          updated: "2026-11-01",
          installs: 20,
          versions: [
            {
              version: "1.2.0",
              engines: {
                soksak: "*"
              },
              sidecars: {},
              plugins: {
                "@x/tty": "^0.1.0",
                "@x/ghost": "^1.0.0"
              }
            }
          ]
        },
        {
          id: "tty",
          package: "@x/tty",
          name: "터미널",
          description: "터미널 표면.",
          maker: "soksak",
          categories: [],
          updated: "2026-11-01",
          installs: 30,
          versions: [
            {
              version: "0.1.0",
              engines: {
                soksak: "*"
              },
              sidecars: {},
              plugins: {}
            }
          ]
        }
      ],
      revoked: {
        plugins: [],
        sidecars: [],
        core: []
      }
    },
    folders: 1,
    installed: {
      format: 4,
      plugins: {
        tty: {
          version: "0.1.0",
          enabled: true,
          sidecars: {}
        }
      },
      sidecars: {}
    }
  }
};

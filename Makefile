SHELL := /bin/sh

.PHONY: test-gpuikit-linux test-rust-linux test-go-linux check-components check-page-wire-cases check-push check-preflight check-events check-main-thread-lock check-agent-layout-runs benchmark-rust benchmark-go check-tools install build test-all check-browser-example check-docs check-commits check-checklist-history install-hooks check-boundaries check-process-tools check-native-bindings check-platform-files check-fallbacks check-unsupported-items check-windows-build check-windows-rust check-host-files check-app-tests create-test-certificates test-app-card-sidebar-current test-app-view-focus-current test-app-shutdown benchmark-view-drag benchmark-resize-catch-up benchmark-empty-window benchmark-idle-tab benchmark-split-load benchmark-click-cpu benchmark-scroll-cpu benchmark-layout-redraw repeat-app-test benchmark-b3 check-b3 check-exposure check-tests check-hosts-same check-generated-copies test-language check-release test-rust-alone repeat-rust repeat-go repeat-node check-temp-files measure-page-memory measure-object-counts measure-host-calls measure-app-usage measure-terminal-redraw measure-terminal-text measure-terminal-input measure-terminal-resize measure-trace-share measure-host-allocations check-app-update check-host-debug check-commands test-headless-owners

check-docs:
	@node scripts/check-docs.mjs
	@node scripts/check-failure-table.mjs
	@node scripts/check-private-apis.mjs
	@pnpm exec sok-check docs

.PHONY: check-host-callbacks create-host-callbacks
.PHONY: test-host-callback-worker
test-host-callback-worker: check-host-callbacks
	@$(MAKE) -C packages/native build-host-callback-worker
	@CGO_ENABLED=0 SOKSAK_NATIVE_CALLBACK_WORKER_LIBRARY='$(abspath packages/native/build/libhost_callback_worker.dylib)' $(MAKE) repeat-go PACKAGE=./packages/host/mygo/tests/platform/darwin/nativeworker COUNT=1

.PHONY: test-host-callbacks
test-host-callbacks: check-host-callbacks
	@$(MAKE) -C packages/native build-host-callback-abi
	@CGO_ENABLED=0 SOKSAK_NATIVE_CALLBACK_ABI_LIBRARY='$(abspath packages/native/build/libhost_callback_abi.dylib)' $(MAKE) repeat-go PACKAGE=./packages/host/mygo/tests/platform/darwin/nativecallback COUNT=1 TAGS=diagnostics

check-host-callbacks:
	@node scripts/check-host-callbacks.mjs

create-host-callbacks:
	@node scripts/check-host-callbacks.mjs --write

# Checks the names of the executables and make targets of this repository (AGENTS.md Implementation).
check-commands:
	@pnpm exec sok-check commands

# Checks the commit message form of RANGE, which holds one or more revision ranges separated by spaces. Example: make check-commits RANGE=origin/main..HEAD
check-commits:
	@test -n "$(RANGE)" || { echo "make check-commits RANGE=<revision range>" >&2; exit 2; }
	@pnpm exec sok-check commits $(RANGE)

# Checks that each commit of RANGE, which holds one or more revision ranges separated by spaces, keeps every closed checklist item closed and
# removes an open item only through a retirement record of the changelog pair. Example: make check-checklist-history RANGE=origin/main..HEAD
check-checklist-history:
	@test -n "$(RANGE)" || { echo "make check-checklist-history RANGE=<revision range>" >&2; exit 2; }
	@pnpm exec sok-check docs --range "$(RANGE)"

# Sets the git hook folder of this checkout to .githooks. The commit-msg hook checks the commit message form.
install-hooks:
	@git config core.hooksPath .githooks

# Runs before a push (the pre-push hook of `make install-hooks`): the commit messages of RANGE, because a published commit message is kept,
# and the checklist history of RANGE, because a published commit that reopens a closed item or removes an open one is kept too: the
# kit compares each commit of RANGE with its first parent, which the check of the working tree against HEAD does not see after a rebase.
# It also runs the Rust and Go format checks of the working tree, because an unformatted source that reaches main fails the format
# steps of CI (F1011). CI runs every other check on the pushed commits, a later commit corrects a failure, and the release gate
# releases only a green run.
# The pre-push hook sets RANGE to the commits of each pushed ref (scripts/push-range.mjs). Without RANGE, the commits are origin/main..HEAD:
# the commits that the remote main branch does not have. This range exists on every branch, while @{upstream}..HEAD fails with git exit 128
# on a branch without an upstream, which a new branch has until its first push.
check-push:
	@$(MAKE) --no-print-directory check-commits RANGE="$(or $(RANGE),origin/main..HEAD)"
	@$(MAKE) --no-print-directory check-checklist-history RANGE="$(or $(RANGE),origin/main..HEAD)"
	@$(MAKE) --no-print-directory check-rust-format
	@$(MAKE) --no-print-directory check-go-format

# Runs before a push every static check that the CI jobs of linux-node, equivalence and the host jobs run through make, in CI order, and stops at the first failure (scripts/check-preflight.mjs).
check-preflight:
	@node scripts/check-preflight.mjs

# Measures the memory of the main page process of a running application at start, idle, and after reload (docs/operations/examples.md).
# APP is wailsv3, tauriv2 or mygo, CONFIG is the configuration folder of that application, BUILD is release (default) or debug. A window of the
# mygo host has no main page, and the measurement fails with "the mygo host has no main page".
# HOST is wailsv3, tauriv2 or mygo. Checks with a copy of the built debug bundle that an application update replaces the bundle. The
# registry index that it extends with the core release is the index of the fixture registry.
check-app-update: build-fixture-registry
	@case "$(HOST)" in wailsv3|tauriv2|mygo) ;; *) echo "check-app-update requires HOST=wailsv3|tauriv2|mygo" >&2; exit 2;; esac
	@node scripts/check-app-update.mjs --host $(HOST) --bundle target/debug/sok-$(HOST).app --registry target/fixture-registry/index.json

measure-page-memory:
	@case "$(APP)" in wailsv3|tauriv2|mygo) ;; *) echo "measure-page-memory requires APP=wailsv3|tauriv2|mygo CONFIG=DIR [BUILD=release|debug] [MINUTES=60] [RELOADS=20]" >&2; exit 2;; esac
	@case "$(CONFIG)" in '') echo "measure-page-memory requires CONFIG=DIR" >&2; exit 2;; esac
	@case "$(BUILD)" in ''|release|debug) ;; *) echo "measure-page-memory requires BUILD=release|debug" >&2; exit 2;; esac
	@node scripts/measure-page-memory.mjs --sok $(if $(filter debug,$(BUILD)),target/debug/sok-$(APP).app,target/release/$(APP)/soksak.app)/Contents/MacOS/sok --config-dir "$(CONFIG)" --idle-minutes $(or $(MINUTES),60) --reloads $(or $(RELOADS),20)

# Sets the trace state TRACE, repeats the operations of scripts/measure-object-counts.mjs for the surface plugins PLUGINS REPETITIONS times against a
# running diagnostic build and prints the object counts, the Go runtime figures and the footprints of the host, page and document processes per
# repetition (docs/operations/examples.md#page-memory); a window of the mygo host has no page process. The diagnostic methods exist only in
# diagnostic builds, so BUILD defaults to debug. B3_OUT=FILE, with at least 30 repetitions, writes the B3 output of S3 to FILE.
measure-object-counts:
	@case "$(APP)" in wailsv3|tauriv2|mygo) ;; *) echo "measure-object-counts requires APP=wailsv3|tauriv2|mygo CONFIG=DIR PLUGINS='ID...' TRACE=0|1 [BUILD=release|debug] [REPETITIONS=20] [B3_OUT=FILE]" >&2; exit 2;; esac
	@case "$(CONFIG)" in '') echo "measure-object-counts requires CONFIG=DIR" >&2; exit 2;; esac
	@case "$(strip $(PLUGINS))" in '') echo "measure-object-counts requires PLUGINS='ID...', the surface plugins whose tabs it opens" >&2; exit 2;; esac
	@case "$(BUILD)" in ''|debug|release) ;; *) echo "measure-object-counts requires BUILD=release|debug" >&2; exit 2;; esac
	@node scripts/measure-object-counts.mjs --sok $(if $(filter release,$(BUILD)),target/release/$(APP)/soksak.app,target/debug/sok-$(APP).app)/Contents/MacOS/sok --config-dir "$(CONFIG)" --trace "$(TRACE)" $(foreach plugin,$(PLUGINS),--plugin $(plugin)) --repetitions $(or $(REPETITIONS),20) $(if $(B3_OUT),--b3-out "$(B3_OUT)")

# Has the main page of a running diagnostic build send CALLS host calls ROUNDS times and prints the footprint of its page process before the calls, after
# them and after a collection (scripts/measure-host-calls.mjs); MINUTES=M waits M minutes without input instead of the calls;
# EVENTS=N has the host send N host events that the page does not listen to instead of the calls. The diagnostic methods exist only in diagnostic builds.
# A window of the mygo host has no main page, and the measurement fails with "the mygo host has no main page".
measure-host-calls:
	@case "$(APP)" in wailsv3|tauriv2|mygo) ;; *) echo "measure-host-calls requires APP=wailsv3|tauriv2|mygo CONFIG=DIR [CALLS=1000 | MINUTES=M | EVENTS=N] [ROUNDS=5]" >&2; exit 2;; esac
	@case "$(CONFIG)" in '') echo "measure-host-calls requires CONFIG=DIR" >&2; exit 2;; esac
	@node scripts/measure-host-calls.mjs --sok target/debug/sok-$(APP).app/Contents/MacOS/sok --config-dir "$(CONFIG)" --calls $(or $(CALLS),1000) --idle-minutes $(or $(MINUTES),0) --events $(or $(EVENTS),0) --rounds $(or $(ROUNDS),5)

# Reports the CPU and memory of the running application of CONFIG_DIR by process: host, sidecars, pages, documents and WebKit processes
# (scripts/measure-app-usage.mjs, docs/operations/examples.md). TRACE=0 sets the trace off under the default log policy and TRACE=1 the trace
# on with the class frame at debug before the measurement; TRACE=frame-records, which needs STEP=pointer, sets the trace state of the frame
# records (scripts/measure-trace.mjs) for both moves of the pointer step. STATE prepares a state of the three-host benchmark B3 in a window of 1200 by 760
# points through declared commands (docs/operations/examples.md); S1 and the states after it (S9, S11, S12, S15) open one tab of the plugin TAB
# and one tab of the plugin PAGE, which exposes PAGE.navigate and PAGE.location, and require both; the target names no plugin, it measures
# the installed environment and gates nothing. IDLE=1 then waits for the cursor idle timeout of every tab whose plugin exposes <id>.cursor
# and for 3 seconds without a change of frames of host.window, and for the counts of the gate to be written before the first CPU reading; STEP=pointer measures a pointer move across the window with the moves of
# input.pointer, which take no permission and leave the cursor, in a window that is already the key window and not occluded. B3_OUT writes the B3 record of the
# measurement, its measurements and its conditions, to that file as JSON; one record holds the keys of one trace state, so with STEP=pointer
# TRACE=0|1 writes the keys of the first move without pointerMoveP90Ms and TRACE=frame-records writes pointerMoveP90Ms alone. SOK defaults to the sok of the debug build in the target folder that cargo metadata reports.
measure-app-usage: check-cargo
	@case "$(CONFIG_DIR)" in '') echo "measure-app-usage requires CONFIG_DIR=DIR TRACE=0|1|frame-records [STATE=S0|S0b|S1|S9|S11|S12|S14|S15] [TAB=ID PAGE=ID] [IDLE=1] [STEP=pointer] [B3_OUT=FILE] [INTERVAL=10] [SOK=PATH]" >&2; exit 2;; esac
	@case "$(IDLE)" in ''|1) ;; *) echo "measure-app-usage takes IDLE=1, not IDLE=$(IDLE)" >&2; exit 2;; esac
	@$(measured-sok); node scripts/measure-app-usage.mjs --sok "$$sok" --config-dir "$(CONFIG_DIR)" --trace "$(TRACE)" --interval $(or $(INTERVAL),10) $(if $(STATE),--state "$(STATE)") $(if $(TAB),--tab-plugin "$(TAB)") $(if $(PAGE),--page-plugin "$(PAGE)") $(if $(IDLE),--idle) $(if $(STEP),--step "$(STEP)") $(if $(B3_OUT),--b3-out "$(abspath $(B3_OUT))")

# Reports the CPU time of each process of the running application of CONFIG_DIR for each frame that the image region of a terminal tab
# presents while its program rewrites ROWS rows at RATE frames per second (scripts/measure-terminal-redraw.mjs, docs/operations/examples.md):
# after the trace state of TRACE=0|1, it opens one tab of PLUGIN, whose PLUGIN.input and PLUGIN.screen it uses, in a new project window of
# 760 by 614 points and divides the CPU time by the change of presentedFrames of the region of that tab. B3_OUT writes the B3 record of the
# measurement to that file as JSON. SOK defaults to the sok of the debug build in the target folder that cargo metadata reports. PLUGIN has no default: the caller names a plugin of the
# installed environment, and the target gates nothing.
measure-terminal-redraw: check-cargo
	@case "$(CONFIG_DIR)" in '') echo "measure-terminal-redraw requires CONFIG_DIR=DIR PLUGIN=ID ROWS=N TRACE=0|1 [B3_OUT=FILE] [RATE=20] [INTERVAL=10] [SOK=PATH]" >&2; exit 2;; esac
	@case "$(PLUGIN)" in '') echo "measure-terminal-redraw requires PLUGIN=ID, a plugin of the installed environment with PLUGIN.input and PLUGIN.screen" >&2; exit 2;; esac
	@$(measured-sok); node scripts/measure-terminal-redraw.mjs --sok "$$sok" --config-dir "$(CONFIG_DIR)" --plugin "$(PLUGIN)" --rows "$(ROWS)" --trace "$(TRACE)" --rate $(or $(RATE),20) --interval $(or $(INTERVAL),10) $(if $(B3_OUT),--b3-out "$(abspath $(B3_OUT))")

# Reports the CPU time and the footprint of each process of the running application of CONFIG_DIR while one tab of PLUGIN holds each amount
# of LINES text lines (scripts/measure-terminal-text.mjs, docs/operations/examples.md#terminal-text-measurement): idle over FRAMES display
# periods of the window and over KEYS typed keys. SOK defaults to the sok of the debug build in the target folder that cargo metadata reports. PLUGIN has no default: the caller names a
# plugin of the installed environment, and the target gates nothing.
measure-terminal-text: check-cargo
	@case "$(CONFIG_DIR)" in '') echo "measure-terminal-text requires CONFIG_DIR=DIR PLUGIN=ID [LINES=1000,10000,100000] [FRAMES=600] [KEYS=40] [SOK=PATH]" >&2; exit 2;; esac
	@case "$(PLUGIN)" in '') echo "measure-terminal-text requires PLUGIN=ID, a plugin of the installed environment with PLUGIN.input and PLUGIN.screen" >&2; exit 2;; esac
	@$(measured-sok); node scripts/measure-terminal-text.mjs --sok "$$sok" --config-dir "$(CONFIG_DIR)" --plugin "$(PLUGIN)" $(if $(LINES),--lines "$(LINES)") $(if $(FRAMES),--frames "$(FRAMES)") $(if $(KEYS),--keys "$(KEYS)")

# Reports the CPU time and the footprint of each process of the running application of CONFIG_DIR while the input of a program in one
# tab of PLUGIN grows (scripts/measure-terminal-input.mjs, docs/operations/examples.md#terminal-input-measurement): the line of the shell
# and the input box of scripts/fixtures/input-box.mjs at each length of LENGTHS, idle over FRAMES display periods and over KEYS typed
# keys, and a bracketed paste of each length of PASTES. SOK defaults to the sok of the debug build in the target folder that cargo metadata reports. PLUGIN has no default.
measure-terminal-input: check-cargo
	@case "$(CONFIG_DIR)" in '') echo "measure-terminal-input requires CONFIG_DIR=DIR PLUGIN=ID [LENGTHS=0,1000,10000,50000] [PASTES=10000,50000] [FRAMES=600] [KEYS=40] [SOK=PATH]" >&2; exit 2;; esac
	@case "$(PLUGIN)" in '') echo "measure-terminal-input requires PLUGIN=ID, a plugin of the installed environment with PLUGIN.input and PLUGIN.screen" >&2; exit 2;; esac
	@$(measured-sok); node scripts/measure-terminal-input.mjs --sok "$$sok" --config-dir "$(CONFIG_DIR)" --plugin "$(PLUGIN)" $(if $(LENGTHS),--lengths "$(LENGTHS)") $(if $(PASTES),--pastes "$(PASTES)") $(if $(FRAMES),--frames "$(FRAMES)") $(if $(KEYS),--keys "$(KEYS)")

# Reports, for each frame of a recorded divider drag between two tabs of PLUGIN in a new project window of the running application of
# CONFIG_DIR, whether each terminal still shows its prompt or its text (scripts/measure-terminal-resize.mjs,
# docs/operations/examples.md#terminal-resize-measurement): CASES of prompt, output and alt, the divider DISTANCE points to the left and
# back TIMES times over MS milliseconds each way. PLUGIN has no default: the caller names a plugin of the installed environment, and the
# target gates nothing.
measure-terminal-resize:
	@case "$(CONFIG_DIR)" in '') echo "measure-terminal-resize requires CONFIG_DIR=DIR PLUGIN=ID [CASES=prompt,output,alt] [DISTANCE=200] [MS=900] [TIMES=2]" >&2; exit 2;; esac
	@case "$(PLUGIN)" in '') echo "measure-terminal-resize requires PLUGIN=ID, a plugin of the installed environment with PLUGIN.input and PLUGIN.screen" >&2; exit 2;; esac
	@node scripts/measure-terminal-resize.mjs --config-dir "$(CONFIG_DIR)" --plugin "$(PLUGIN)" $(if $(CASES),--cases "$(CASES)") $(if $(DISTANCE),--distance "$(DISTANCE)") $(if $(MS),--ms "$(MS)") $(if $(TIMES),--times "$(TIMES)")

# Measures the share of the diagnostics in the memory of a running host: in the trace state TRACE=1 and then TRACE=0 it runs five repetitions of
# measure-object-counts and prints the entry of the last repetition, which holds the footprint of the host process (docs/operations/examples.md).
measure-trace-share:
	@case "$(APP)" in wailsv3|tauriv2|mygo) ;; *) echo "measure-trace-share requires APP=wailsv3|tauriv2|mygo CONFIG=DIR PLUGINS='ID...'" >&2; exit 2;; esac
	@case "$(CONFIG)" in '') echo "measure-trace-share requires CONFIG=DIR" >&2; exit 2;; esac
	@for trace in 1 0; do \
	  echo "start TRACE=$$trace"; \
	  out=$$($(MAKE) --no-print-directory measure-object-counts APP=$(APP) CONFIG="$(CONFIG)" PLUGINS="$(PLUGINS)" TRACE=$$trace BUILD=debug REPETITIONS=5) || exit 1; \
	  last=$$(printf '%s\n' "$$out" | grep '^{"repetition":' | tail -1); \
	  test -n "$$last" || { echo "measure-trace-share: measure-object-counts printed no repetition for TRACE=$$trace" >&2; exit 1; }; \
	  echo "end TRACE=$$trace $$last"; \
	done

# Sets the trace state TRACE and prints the live malloc nodes and bytes of the host process of the running application of CONFIG_DIR, the process
# whose command line has --config-dir CONFIG_DIR, at start and after each minute (scripts/measure-host-allocations.mjs,
# docs/operations/examples.md), and the footprint of the host at each step and after it settles. SOK defaults to the sok of the debug build in the target folder that cargo metadata reports.
# B3_OUT=FILE, with at least 60 minutes, writes the B3 output of S4 to FILE.
measure-host-allocations: check-cargo
	@case "$(CONFIG_DIR)" in '') echo "measure-host-allocations requires CONFIG_DIR=DIR TRACE=0|1 [MINUTES=10] [SOK=PATH] [B3_OUT=FILE]" >&2; exit 2;; esac
	@$(measured-sok); node scripts/measure-host-allocations.mjs --sok "$$sok" --config-dir "$(CONFIG_DIR)" --trace "$(TRACE)" --minutes $(or $(MINUTES),10) $(if $(B3_OUT),--b3-out "$(B3_OUT)")

# Checks that no Go or Rust source or test starts ps, kill, pgrep or lsof as a subprocess.
check-process-tools:
	@node scripts/check-process-tools.mjs

# Checks that each Go test package whose tests call InstallMainThread locks its main goroutine to the main thread in an init
# (docs/spec/verification.md#main-thread-of-a-go-test).
check-main-thread-lock:
	@node scripts/check-main-thread-lock.mjs

# Checks that no Cargo manifest or Go file of the hosts and applications binds an operating system framework in its own language
# outside the declared entries (docs/spec/hosts.md).
check-native-bindings:
	@node scripts/check-native-bindings.mjs

# Checks that core, plugin, and sidecar sources do not name each other.
check-boundaries:
	@node scripts/check-boundaries.mjs

# Checks that the sources name every event declared in docs/spec/events.json, and applies the event source rules of the kit to the sources (docs/spec/logging.md#event-sources):
# a source of occurrences has an event in its function or a reason marker, and a rule that waits for an entrance item is printed with its count. `--list` also prints each pending finding.
# The audit of the logs that window checks leave is `node scripts/check-events.mjs --logs <configuration folder>...` (docs/operations/examples.md).
# check-timers.mjs requires the stated reason of each timer of the product code (docs/spec/logging.md#timers).
check-events:
	@node scripts/check-events.mjs
	@node scripts/check-timers.mjs
	@pnpm exec sok-check events --config scripts/event-sources.json

# check-agent-layout-runs runs each request of docs/spec/cases/agent-layout once with claude against the debug mygo application and judges
# the layout that core.grid reports (F959-2). It starts its own application and folders, takes the session token of the keychain item
# soksak-soul-check, and is not part of make test. CLAUDE_BIN names the claude binary.
check-agent-layout-runs:
	@CLAUDE_BIN="$(or $(CLAUDE_BIN),claude)" node scripts/agent-layout-run.mjs

# The TLS certificates of the registry window check (docs/operations/examples.md). Creates a certificate authority owned by the check and a server certificate for 127.0.0.1.
# openssl reads only the configuration file that the target writes, so no machine configuration adds an extension.
# The check application of a diagnostic build starts with --registry-ca <folder>/ca.pem. An existing certificate is not replaced. Each certificate,
# also an existing one, is parsed before the target ends, and a folder whose certificate does not parse is removed and the target fails, so a
# later run creates it again.
E2E_REGISTRY_TLS = $(or $(SOKSAK_CONFIG_ROOT),$(TMPDIR))/soksak-check-registry-tls
E2E_REGISTRY_TLS_PARSE = node -e 'const { X509Certificate } = require("node:crypto"); for (const file of process.argv.slice(1)) { try { new X509Certificate(require("node:fs").readFileSync(file)); } catch (error) { console.error(`$${file} holds no certificate: $${error.message}`); process.exit(1); } }'
create-test-certificates:
	@test -n "$(or $(SOKSAK_CONFIG_ROOT),$(TMPDIR))" || { echo "create-test-certificates needs TMPDIR or SOKSAK_CONFIG_ROOT" >&2; exit 2; }
	@if [ ! -f "$(E2E_REGISTRY_TLS)/ca.pem" ]; then \
	  set -e; mkdir -p "$(E2E_REGISTRY_TLS)"; cd "$(E2E_REGISTRY_TLS)"; \
	  printf '[req]\ndistinguished_name=name\nx509_extensions=authority\n[name]\n[authority]\nbasicConstraints=critical,CA:TRUE\nkeyUsage=critical,keyCertSign,cRLSign\n' > tls.cnf; \
	  printf 'basicConstraints=CA:FALSE\nsubjectAltName=IP:127.0.0.1\nextendedKeyUsage=serverAuth\n' > server.ext; \
	  openssl version; \
	  openssl req -config tls.cnf -x509 -newkey rsa:2048 -nodes -days 3650 -subj "/CN=soksak check registry authority" -keyout ca-key.pem -out ca.pem; \
	  openssl req -config tls.cnf -newkey rsa:2048 -nodes -subj "/CN=127.0.0.1" -keyout server-key.pem -out server.csr; \
	  openssl x509 -req -in server.csr -CA ca.pem -CAkey ca-key.pem -CAcreateserial -days 3650 -extfile server.ext -out server.pem; \
	  rm -f server.csr ca.srl server.ext tls.cnf; fi
	@$(E2E_REGISTRY_TLS_PARSE) "$(E2E_REGISTRY_TLS)/ca.pem" "$(E2E_REGISTRY_TLS)/server.pem" || { rm -rf "$(E2E_REGISTRY_TLS)"; exit 1; }
	@echo "$(E2E_REGISTRY_TLS)"

# Checks that window checks use only the declared entries of the endpoint and native input.
# Opens a project in the staged browser example and checks with headless Chrome that no page error occurs.
check-browser-example: copy-frontend-browser
	@pnpm -F @soksak/browser check

# The browser example has no host, so the plugins of the pack that apps/browser/environment.json names in `install` are installed into
# BROWSER_CONFIG from the registry that its `registry` names, as a user installation does, and the staging provides that installation
# as a host does (the staging layout of docs/spec/plugins.md). That registry is the public one over https, so the staging needs the
# network; the browser example is an example application, not a check of core, and it builds no plugin.
BROWSER_CONFIG = target/browser-config

copy-frontend-browser: check-cargo build-sok
	@rm -rf $(BROWSER_CONFIG)
	@target=$(cargo-target) || exit 1; \
	  registry=$$(node -e "const env = require('$(CURDIR)/apps/browser/environment.json'); if (!env.registry || !env.install) throw new Error('apps/browser/environment.json names no registry or no install pack'); console.log(env.registry)") || exit 1; \
	  "$$target/debug/sok" registry use "$$registry" --config-dir $(BROWSER_CONFIG) || exit 1
	@target=$(cargo-target) || exit 1; \
	  ids=$$(node -e "const env = require('$(CURDIR)/apps/browser/environment.json'); fetch(env.registry).then((r) => { if (!r.ok) throw new Error(env.registry + ': ' + r.status); return r.json(); }).then((index) => { const pack = index.packs.find((p) => p.name === env.install); if (!pack) throw new Error(env.registry + ' lists no pack ' + env.install + ', which apps/browser/environment.json names in install'); console.log(pack.plugins.join(' ')); })") || exit 1; \
	  for id in $$ids; do "$$target/debug/sok" plugin install $$id --config-dir $(BROWSER_CONFIG) || exit 1; done
	@pnpm -F @soksak/browser exec sok-copy-frontend build --installed $(CURDIR)/$(BROWSER_CONFIG)

run-browser: copy-frontend-browser
	@python3 -m http.server 8749 -d apps/browser/build

check-app-tests:
	@node scripts/check-app-tests.mjs

# Checks that UI operations run commands and that every displayed name is declared and registered.
check-exposure:
	@node scripts/check-exposure.mjs

# Checks the connection of the full source and test lists. It is separate from the result of behavior verification.
check-tests:
	@node scripts/check-tests.mjs

check-page-wire-cases:
	@node scripts/check-page-wire-cases.mjs

# Checks that each settings module draws its visible elements through a component of the component set (F1290, docs/spec/settings.md#controls).
check-components:
	@node scripts/check-components.mjs

# Checks that each generated copy tracked in the repository (the Go sok JSON copies and packages/soksak/dist) is byte-identical to the output of its source.
check-generated-copies:
	@node scripts/check-generated-copies.mjs

# Mechanically checks that the public API surfaces of the two hosts (call names, connections, endpoint methods) are the same (docs/spec/host-parity.md).
check-hosts-same:
	@node scripts/check-hosts-same.mjs

# JS/TS, Rust, Go, Objective-C, and shell test cases use the same observable case contract. Each case of a compiled language
# declares its build in scripts/language-test-cases.json, and the adapter runs it before the tests under a limit of its own.
# The cases build with the declared macOS minimum: go-env holds MACOSX_DEPLOYMENT_TARGET, which cargo also reads.
test-language: check-cargo
	@$(call go-env) node scripts/language-test-adapters.mjs scripts/language-test-cases.json

# Runs each test of a Rust package alone in a new process. Finds tests that depend on state another test created or on test order.
# Reports the test name at the first failure. MANIFEST is the Cargo.toml of the workspace that holds the package and FEATURES is the --features value of cargo.
MANIFEST ?= Cargo.toml
# The limit in seconds of one Rust test in test-rust-alone and repeat-rust; the runner kills a test at it (scripts/rust-tests.mjs).
TEST_TIMEOUT ?= 120
# The limit in seconds of one benchmark in benchmark-rust and benchmark-go; the runner kills a benchmark at it (scripts/benchmarks.mjs).
BENCH_TIMEOUT ?= 300
# The Go package and the Cargo package whose benchmarks benchmark-go and benchmark-rust run.
BENCH_GO_PACKAGE ?= ./packages/host/go/tests
BENCH_RUST_PACKAGE ?= soksak-host-tauriv2
ifneq ($(origin TEST_TARGET),undefined)
export TEST_TARGET
endif
# The system that runs make, as uname -s names it. The test runners and the Go build flags differ by it; a value on the command
# line selects the commands of another system, which make -n prints.
SYSTEM := $(shell uname -s)
# On Linux the runners of the Rust and Go tests (test-rust-alone, repeat-rust, repeat-go, repeat-go-package and the host runs of
# scripts/test-hosts.mjs) run under the display session (LINUX_DISPLAY), because a host test that starts GTK, such as the start of
# a host with its activity observers, opens the X11 display of DISPLAY (docs/spec/hosts.md#linux-state). Other systems run them
# directly.
ifeq ($(SYSTEM),Linux)
TEST_DISPLAY = $(LINUX_DISPLAY) env
endif
ifneq ($(origin RUST_PROFILE),undefined)
export RUST_PROFILE
endif
test-rust-alone: check-cargo
	@case "$(PACKAGE)" in '') echo "test-rust-alone requires PACKAGE=<cargo package> [FEATURES=<features>] [MANIFEST=<Cargo.toml>]" >&2; exit 2;; esac
	@$(CARGO_ENV) $(CARGO) test --locked -q --manifest-path $(MANIFEST) -p $(PACKAGE) $(if $(FEATURES),--features $(FEATURES)) --no-run
	@$(TEST_DISPLAY) $(CARGO_ENV) node scripts/rust-tests.mjs --manifest $(MANIFEST) --package $(PACKAGE) $(if $(FEATURES),--features $(FEATURES)) $(if $(filter undefined,$(origin RUST_PROFILE)),,--profile "$$RUST_PROFILE") --count 1 --timeout $(TEST_TIMEOUT)

# Runs the tests of a Rust package COUNT times in sequence. With TEST, runs only the test of that name.
# This target reproduces and accepts an intermittent failure. At the first failure it reports the run number, the system load, and the output of that run.
# Measures the cost of the recorder. It is not a test: it prints numbers and asserts nothing. The Rust writer is measured with cargo bench and the native ring with the benchmark of packages/native.
# The native library is a prerequisite: GO_ENV takes its checksum, and the Rust host finds it through pkg-config (packages/host/rust/build.rs).
benchmark-rust: check-cargo build-native
	@$(CARGO_ENV) node scripts/benchmarks.mjs cargo event_log_benchmark --timeout $(BENCH_TIMEOUT) -- $(CARGO) bench --manifest-path $(MANIFEST) -p $(BENCH_RUST_PACKAGE) --bench event_log_benchmark
	@$(CARGO_ENV) node scripts/benchmarks.mjs cargo event_native_benchmark --timeout $(BENCH_TIMEOUT) -- $(CARGO) bench --manifest-path $(MANIFEST) -p $(BENCH_RUST_PACKAGE) --bench event_native_benchmark

benchmark-go: build-native
	@$(GO_ENV) node scripts/benchmarks.mjs go $(BENCH_GO_PACKAGE) 'EventLogEmit|NativePull' --timeout $(BENCH_TIMEOUT) --ldflags='$(GO_LINK)'

repeat-rust: check-cargo
	@case "$(PACKAGE)" in '') echo "repeat-rust requires PACKAGE=<cargo package> COUNT=<n> [TEST_TARGET=lib|test:<target>] [TEST=<name>] [FEATURES=<features>] [MANIFEST=<Cargo.toml>]" >&2; exit 2;; esac
	@case "$(COUNT)" in ''|*[!0-9]*|0) echo "repeat-rust requires COUNT=<n> with n >= 1" >&2; exit 2;; esac
	@$(TEST_DISPLAY) $(CARGO_ENV) node scripts/rust-tests.mjs --manifest $(MANIFEST) --package $(PACKAGE) $(if $(FEATURES),--features $(FEATURES)) $(if $(filter undefined,$(origin RUST_PROFILE)),,--profile "$$RUST_PROFILE") $(if $(filter undefined,$(origin TEST_TARGET)),,--test-target "$$TEST_TARGET") $(if $(TEST),--test '$(TEST)') --count $(COUNT) --timeout $(TEST_TIMEOUT)

# Runs the tests of the Go packages of PACKAGE COUNT times in sequence. TEST is the go test -run regular expression and TAGS is the go test -tags value.
# GO_LDFLAGS forwards caller-selected generic linker flags; it has no platform-specific default.
# Each test of each package is its own process with the limit TEST_TIMEOUT, named when it starts and reported with its result and elapsed time (scripts/go-tests.mjs).
# A pattern whose packages have no test files fails when none has test files; a run in which no test matches fails.
# This target reproduces and accepts an intermittent failure. The runner reports the run number and the system load at the first failure.
# PARALLEL runs that many copies of the repeat at once, so a failure that appears only under load is repeated; the target fails
# when one copy fails.
PARALLEL ?= 1

repeat-go:
	@case "$(PACKAGE)" in '') echo "repeat-go requires PACKAGE=<go package path> COUNT=<n> [TEST=<regexp>] [TAGS=<tags>] [GO_LDFLAGS=<flags>] [PARALLEL=<copies>]" >&2; exit 2;; esac
	@case "$(COUNT)" in ''|*[!0-9]*|0) echo "repeat-go requires COUNT=<n> with n >= 1" >&2; exit 2;; esac
	@case "$(PARALLEL)" in ''|*[!0-9]*|0) echo "repeat-go requires a positive PARALLEL" >&2; exit 2;; esac
	@pids=""; c=1; while [ $$c -le $(PARALLEL) ]; do \
	  $(TEST_DISPLAY) $(call go-env) node scripts/go-tests.mjs --package '$(PACKAGE)' $(if $(TAGS),--tags '$(TAGS)') $(if $(TEST),--test '$(TEST)') --count $(COUNT) --timeout $(TEST_TIMEOUT) --ldflags='$(GO_LDFLAGS)' --cgo-ldflags='$(GO_LINK)' & pids="$$pids $$!"; c=$$((c + 1)); \
	done; \
	failed=0; for pid in $$pids; do wait $$pid || failed=$$((failed + 1)); done; \
	[ $$failed -eq 0 ] || { echo "FAIL: repeat-go: $$failed of $(PARALLEL) copies failed; load $$(uptime)" >&2; exit 1; }

# Runs the whole package of a Go test pattern, or the tests of TEST, COUNT times in sequence, each run as one `go test` process
# with the limit TEST_TIMEOUT. Unlike repeat-go, which runs each test in a process of its own, this target runs the package in one
# process the way `go test` does. The target reports each run and fails when any run fails.
repeat-go-package:
	@case "$(PACKAGE)" in '') echo "repeat-go-package requires PACKAGE=<go package path> COUNT=<n> [TEST=<regexp>] [TAGS=<tags>]" >&2; exit 2;; esac
	@case "$(COUNT)" in ''|*[!0-9]*|0) echo "repeat-go-package requires COUNT=<n> with n >= 1" >&2; exit 2;; esac
	@$(TEST_DISPLAY) $(call go-env) node scripts/go-tests.mjs --package-run --package '$(PACKAGE)' --count $(COUNT) --timeout $(TEST_TIMEOUT) $(if $(TAGS),--tags '$(TAGS)') $(if $(TEST),--test '$(TEST)') --cgo-ldflags='$(GO_LINK)'

# Runs the tests whose name matches the pattern in a Node test file COUNT times in sequence from the repository root.
# Each repeat is one process of node --test with the limit TEST_TIMEOUT: the runner kills it at the limit and names it when it starts
# (scripts/repeat-node.mjs). Each test of a repeat gets the same limit through --test-timeout.
# This target reproduces and accepts an intermittent failure. The runner reports the run number and the system load at the first failure.
# A repeat fails when no passed test matches the pattern.
repeat-node:
	@case "$(FILE)" in '') echo "repeat-node requires FILE=<test file> NAME=<test name pattern> COUNT=<n>" >&2; exit 2;; esac
	@case "$(COUNT)" in ''|*[!0-9]*|0) echo "repeat-node requires COUNT=<n> with n >= 1" >&2; exit 2;; esac
	@node scripts/repeat-node.mjs --file '$(FILE)' --name='$(NAME)' --count $(COUNT) --timeout $(TEST_TIMEOUT)

# Runs COMMAND with a temporary folder of its own and fails when it leaves a soksak- entry there, except the window-check
# configuration folders soksak-check-* (docs/operations/examples.md#temporary-folders): make check-temp-files COMMAND="pnpm test"
check-temp-files:
	@test -n '$(COMMAND)' || { echo 'check-temp-files requires COMMAND=<command>' >&2; exit 2; }
	@node scripts/check-temp-files.mjs /bin/sh -c '$(COMMAND)'

# Checks that operating-system-specific code exists only under platform/<os>/.
check-platform-files:
	@node scripts/check-platform-files.mjs

# Checks that each operation that a platform answers as not implemented names its system and has an open checklist item that
# builds it.
check-unsupported-items:
	@node scripts/check-unsupported-items.mjs

# Checks that each substitute value and each ignored error of product code states its contract reason.
check-fallbacks:
	@node scripts/check-fallbacks.mjs

# Compiles the sources of the two native hosts for the Windows target in the default build and the diagnostic build. The file layout checks of check-platform-files and check-host-files
# do not check the Windows implementation (platform/windows/) or the operating system API use of shared code, so this check
# verifies them by compilation. The host tests run on macOS and Linux and not on Windows (docs/spec/host-contract.md#check), so they
# are not compiled: go build compiles the packages without their test files, which go vet would compile.
WINDOWS_GOARCH      = arm64
check-windows-build: copy-sok-json
	@echo "START: Go host library go build GOOS=windows GOARCH=$(WINDOWS_GOARCH)"
	@cd packages/host/go && GOOS=windows GOARCH=$(WINDOWS_GOARCH) go build ./src/...
	@echo "PASS: Go host library for windows/$(WINDOWS_GOARCH)"
	@echo "START: Go host library go build -tags diagnostics GOOS=windows GOARCH=$(WINDOWS_GOARCH)"
	@cd packages/host/go && GOOS=windows GOARCH=$(WINDOWS_GOARCH) go build -tags diagnostics ./src/...
	@echo "PASS: Go diagnostics host library for windows/$(WINDOWS_GOARCH)"
	@echo "START: Wails framework adapter go build GOOS=windows GOARCH=$(WINDOWS_GOARCH)"
	@cd packages/host/wailsv3 && GOOS=windows GOARCH=$(WINDOWS_GOARCH) go build ./src/...
	@echo "PASS: Wails framework adapter for windows/$(WINDOWS_GOARCH)"
	@echo "START: Wails framework adapter go build -tags diagnostics GOOS=windows GOARCH=$(WINDOWS_GOARCH)"
	@cd packages/host/wailsv3 && GOOS=windows GOARCH=$(WINDOWS_GOARCH) go build -tags diagnostics ./src/...
	@echo "PASS: Wails diagnostics framework adapter for windows/$(WINDOWS_GOARCH)"
	@echo "START: mygo framework adapter go build GOOS=windows GOARCH=$(WINDOWS_GOARCH)"
	@cd packages/host/mygo && GOOS=windows GOARCH=$(WINDOWS_GOARCH) go build ./src/...
	@echo "PASS: mygo framework adapter for windows/$(WINDOWS_GOARCH)"
	@echo "START: mygo framework adapter go build -tags diagnostics GOOS=windows GOARCH=$(WINDOWS_GOARCH)"
	@cd packages/host/mygo && GOOS=windows GOARCH=$(WINDOWS_GOARCH) go build -tags diagnostics ./src/...
	@echo "PASS: mygo diagnostics framework adapter for windows/$(WINDOWS_GOARCH)"

# Compiles the hosts, the framework adapters and the applications for Linux in the default build and the diagnostic build. The Rust
# crates link the system libraries of Linux (GTK and WebKitGTK), so the target runs on a Linux host. Wails builds without cgo with
# the build tags purego and gtk3, because its framework adapter runs the purego GTK 3 backend of the Wails fork, which loads GTK 3
# and WebKitGTK 4.1 as the other hosts do, through the main-thread protocol of the native library
# (docs/spec/hosts.md#main-thread-of-the-wails-host); the Go host library and mygo build without cgo too. An operation without a Linux implementation compiles to its "not implemented on linux" error
# (docs/spec/hosts.md#linux-state). The applications embed the core frontend at compile time, so it is staged. The Rust host library
# links the shared object of packages/native, which its build script finds through pkg-config, so the native library is built first.
check-linux-build: check-cargo build-native copy-frontend-wailsv3 copy-frontend-tauriv2 copy-frontend-mygo
	@test "$$(uname -s)" = Linux || { echo "check-linux-build links the system libraries of Linux and runs on a Linux host, not on $$(uname -s)" >&2; exit 1; }
	@for package in go wailsv3 mygo; do \
	  toolkit=; if [ "$$package" = wailsv3 ]; then toolkit='purego gtk3'; fi; \
	  for diagnostic in '' diagnostics; do \
	    tags=$$(echo $$toolkit $$diagnostic); \
	    echo "START: $$package host go build GOOS=linux $${tags:+-tags \"$$tags\"} with CGO_ENABLED=0"; \
	    (cd packages/host/$$package && CGO_ENABLED=0 GOOS=linux go build $${tags:+-tags "$$tags"} ./src/...) || exit 1; \
	    echo "PASS: $$package host for linux $${tags:+with $$tags}"; \
	  done; \
	done
	@for features in '' diagnostics; do \
	  echo "START: Rust host and Tauri framework adapter cargo check --all-targets $${features:+--features $$features}"; \
	  $(CARGO_ENV) $(CARGO) check --locked --all-targets -p soksak-host -p soksak-host-tauriv2 $${features:+--features $$features} || exit 1; \
	  echo "PASS: Rust host and Tauri framework adapter with their tests for linux $${features:+with $$features}"; \
	done
	@for features in test-seam diagnostics,test-seam; do \
	  echo "START: GPUI framework adapter and gpuikit application cargo check --all-targets --features $$features"; \
	  $(CARGO_ENV) $(CARGO) check --locked --all-targets -p soksak-host-gpuikit -p sok-gpuikit --features $$features || exit 1; \
	  echo "PASS: GPUI framework adapter and gpuikit application with their tests for linux with $$features"; \
	done
	@echo "START: Tauri application cargo check --all-targets --features $(TAURI_DEBUG_FEATURES)"
	@$(CARGO_ENV) $(CARGO) check --locked -p sok-tauriv2 --all-targets --features $(TAURI_DEBUG_FEATURES)
	@echo "PASS: Tauri application with its tests for linux"
	@echo "START: window race fixture of the Tauri framework adapter cargo check"
	@$(CARGO_ENV) $(CARGO) check --locked -p sok-window-race
	@echo "PASS: window race fixture of the Tauri framework adapter for linux"
	@echo "START: Wails application GOOS=linux go build -tags \"purego gtk3 $(WAILS_DEBUG_TAGS)\" with CGO_ENABLED=0"
	@CGO_ENABLED=0 GOOS=linux go build -C apps/wailsv3 -tags "purego gtk3 $(WAILS_DEBUG_TAGS)" -o /dev/null ./src
	@echo "PASS: Wails application for linux"
	@echo "START: mygo application GOOS=linux go build -tags \"$(WAILS_DEBUG_TAGS)\" with CGO_ENABLED=0"
	@CGO_ENABLED=0 GOOS=linux go build -C apps/mygo -tags "$(WAILS_DEBUG_TAGS)" -o /dev/null ./src
	@echo "PASS: mygo application for linux"

# Runs the Linux tests of the GPUI framework adapter on an Xvfb display with the GPU backend that the Linux checks declare: the
# Mesa Vulkan software driver lavapipe of mesa-vulkan-drivers, selected with VK_DRIVER_FILES (docs/spec/hosts.md#linux-state).
# Each test runs in a process of its own through the test runner, because GDK keeps the windows of the first GPUI application of
# a process, so a second application in the same process ends with an X error. The tests call the shared native library and read
# GTK through the native host test library of build-native-tests, which are built first.
LAVAPIPE_DRIVER = /usr/share/vulkan/icd.d/lvp_icd.json
# The display run starts an Xvfb display and a session bus for its command and ends both after the command ended, also after
# SIGINT, SIGTERM or SIGHUP of the run, and fails when a process of the session remains.
LINUX_DISPLAY = node scripts/platform/linux/display-run.mjs
test-gpuikit-linux: check-cargo build-native build-native-tests
	@test "$$(uname -s)" = Linux || { echo "test-gpuikit-linux runs the X11 implementation of the GPUI framework adapter on a Linux host, not on $$(uname -s)" >&2; exit 1; }
	@test -f $(LAVAPIPE_DRIVER) || { echo "the lavapipe Vulkan driver $(LAVAPIPE_DRIVER) is missing; install mesa-vulkan-drivers" >&2; exit 1; }
	@echo "START: GPUI framework adapter Linux tests under Xvfb with lavapipe"
	@listed=$$($(CARGO_ENV) $(CARGO) test --locked -p soksak-host-gpuikit --features test-seam --test linux_window_test -- --list) || exit 1; \
	  names=$$(printf '%s\n' "$$listed" | sed -n 's/: test$$//p'); \
	  test -n "$$names" || { echo "linux_window_test lists no test" >&2; exit 1; }; \
	  for name in $$names; do \
	    VK_DRIVER_FILES=$(LAVAPIPE_DRIVER) $(LINUX_DISPLAY) env $(CARGO_ENV) $(CARGO) test --locked -p soksak-host-gpuikit --features test-seam --test linux_window_test -- --exact $$name || exit 1; \
	  done
	@echo "PASS: GPUI framework adapter Linux tests under Xvfb"

# Runs the Linux platform tests of the Rust host library on an Xvfb display, each test as a process of its own through the test
# runner, because the input and the still of the shared native library run on the main thread of the process, which no test of
# the harness owns (docs/spec/hosts.md#linux-state).
test-rust-linux: check-cargo build-native
	@test "$$(uname -s)" = Linux || { echo "test-rust-linux runs the Linux implementation of the Rust host library on a Linux host, not on $$(uname -s)" >&2; exit 1; }
	@echo "START: Rust host library Linux platform tests under Xvfb"
	@$(LINUX_DISPLAY) env $(CARGO_ENV) node scripts/rust-tests.mjs --manifest packages/host/rust/Cargo.toml --package soksak-host --features diagnostics --test-target test:linux_platform_test
	@echo "PASS: Rust host library Linux platform tests under Xvfb"

# Runs the tests of the Linux module of the Go host library on an Xvfb display: the tests of its package and the tests of
# tests/platform/linux, which run the module against real GTK windows. The module loads the shared native library by its
# soname through purego, so each test binary carries the folder of the pkg-config package soksak-linux as its run path
# (docs/spec/hosts.md#linux-state). The tests start the main-thread protocol of the native library with the test functions of the
# native test interface, whose library the native tests build.
test-go-linux: build-native-tests
	@test "$$(uname -s)" = Linux || { echo "test-go-linux runs the Linux implementation of the Go host library on a Linux host, not on $$(uname -s)" >&2; exit 1; }
	@echo "START: Go host library Linux platform tests under Xvfb"
	@for diagnostic in '' diagnostics; do \
	  $(LINUX_DISPLAY) env CGO_ENABLED=0 GOOS=linux go test -C packages/host/go $${diagnostic:+-tags $$diagnostic} \
	    -ldflags "$(GO_INTERNAL_LINK)" ./src/platform/linux/ ./tests/platform/linux/ || exit 1; \
	done
	@echo "PASS: Go host library Linux platform tests under Xvfb"

# Compiles the sources of the Rust host library for the Windows target in the default build and the diagnostic build, as
# check-windows-build does for the Go hosts. The host tests run on macOS and Linux and not on Windows
# (docs/spec/host-contract.md#check), so they are not compiled.
# The target does not change the toolchain: it fails when the Windows target of rustup is not installed.
WINDOWS_RUST_TARGET = x86_64-pc-windows-msvc
check-windows-rust: check-cargo
	@$(dir $(CARGO))rustup target list --installed | grep -qx '$(WINDOWS_RUST_TARGET)' || { echo "the Rust target $(WINDOWS_RUST_TARGET) is not installed; run rustup target add $(WINDOWS_RUST_TARGET)" >&2; exit 1; }
	@echo "START: Rust host library cargo check --target $(WINDOWS_RUST_TARGET)"
	@$(CARGO_ENV) $(CARGO) check --locked -p soksak-host --target $(WINDOWS_RUST_TARGET)
	@echo "PASS: Rust host library for $(WINDOWS_RUST_TARGET)"
	@echo "START: Rust host library cargo check --target $(WINDOWS_RUST_TARGET) --features diagnostics"
	@$(CARGO_ENV) $(CARGO) check --locked -p soksak-host --target $(WINDOWS_RUST_TARGET) --features diagnostics
	@echo "PASS: Rust diagnostics host library for $(WINDOWS_RUST_TARGET)"

# Compiles the sources and the tests of the two native hosts and the two native apps for macOS in the configuration of the debug apps.
# A source behind a diagnostic feature or tag fails here and not in the build of an app. The Go tests link the native test library,
# so it is built. The core frontend is staged because the apps include it at compile time.
check-host-debug: check-cargo build-native build-native-tests build-native-mygo copy-frontend-wailsv3 copy-frontend-tauriv2 copy-frontend-mygo copy-frontend-gpuikit
	@echo "START: Rust hosts cargo check --tests --features $(TAURI_DEBUG_FEATURES)"
	@$(CARGO_ENV) $(CARGO) check --locked --tests -p soksak-sok -p soksak-host -p soksak-host-tauriv2 -p sok-tauriv2 --features $(TAURI_DEBUG_FEATURES)
	@$(CARGO_ENV) $(CARGO) check --locked --tests -p soksak-sok -p soksak-host-gpuikit -p sok-gpuikit --features gpuikit,$(TAURI_DEBUG_FEATURES)
	@echo "PASS: Rust hosts in the debug configuration"
	@echo "START: Go hosts go vet -tags \"$(WAILS_DEBUG_APP_TAGS)\" and \"$(WAILS_DEBUG_TAGS)\""
	@$(WAILS_GO_ENV) go vet -C apps/wailsv3 -tags "$(WAILS_DEBUG_APP_TAGS)" ./src/...
	@CGO_ENABLED=0 $(call go-env) go vet -C apps/mygo -tags "$(WAILS_DEBUG_TAGS)" ./src/...
	@$(WAILS_GO_ENV) go vet -C packages/host/go -tags "$(WAILS_DEBUG_APP_TAGS)" ./src/...
	@$(WAILS_GO_ENV) go vet -C packages/host/wailsv3 -tags "$(WAILS_DEBUG_APP_TAGS)" ./src/...
	@CGO_ENABLED=0 $(call go-env) go vet -C packages/host/mygo -tags "$(WAILS_DEBUG_TAGS)" ./src/...
	@$(WAILS_GO_ENV) go vet -C packages/sok/go -tags "$(WAILS_DEBUG_TAGS)" ./src/...
	@echo "PASS: Go hosts in the debug configuration"

# Checks that the file structures of the two native hosts and the two native apps differ only in the allowed ways.
check-host-files: check-windows-build check-host-debug
	@node scripts/check-host-files.mjs

check-tools:
	@scripts/check-tools.sh

install: check-tools
	@CI=1 PNPM_DISABLE_SELF_UPDATE_CHECK=1 pnpm install --frozen-lockfile

build: install
	@pnpm build

# Runs the headless owner tests of the verification pipeline: the Node tests of scripts/test, e2e/test and
# packages/window-check/test, which start no application and need no display. The fixture registry test reads target/debug/sok,
# so the target builds it first. The owners of a platform implementation take
# its facilities by injection, so they run on any system; CI runs this selection on Linux. A test that needs a live facility of
# macOS (the SDK, FSEvents, sample) is a system owner placed in platform/darwin/system/, which the macOS jobs run.
test-headless-owners: build-sok
	@node scripts/node-tests.mjs --only scripts/test/ --only e2e/test/ --only packages/window-check/test/ --exclude-folder platform/darwin/system

test-all: install check-docs check-exposure check-tests check-page-wire-cases check-hosts-same check-components
	@pnpm test
	@$(MAKE) test-language
	@pnpm check-breaks
	@$(MAKE) --no-print-directory build
	@git diff --exit-code -- packages/soksak/dist

# Applications. The two native apps and the sidecar executables are placed in target/{debug,release}. Each app assembles its frontend from environment.json and stages the
# frontend into the app directory before the build. The two native apps include the staged frontend at compile time with go:embed and
# generate_context!.
#
# Each app is built in two profiles, debug and release. release uses the standard size-reducing
# options of each tool (the cargo release profile, -s -w -trimpath of Go). debug is a diagnostic build (the Go tag and the cargo
# feature diagnostics). While the declared release version is 0.0.x, release is a diagnostic build too, so a defect on a
# user's machine is recorded when it appears (AGENTS.md); a later version series builds release without diagnostics.
COMMA := ,
# The build configuration of the debug apps. check-host-debug compiles the same configuration.
TAURI_DEBUG_FEATURES = diagnostics,dev
# make splits the arguments of a function such as $(if) at each comma of its text, so a feature list inside one names its commas
# with $(comma).
comma := ,
WAILS_DEBUG_TAGS     = diagnostics dev
# The declared core release candidate is the RELEASE constant of scripts/check-versions.mjs.
DIAGNOSTIC_RELEASE := $(filter 0.0.%,$(shell sed -n 's/^export const RELEASE = "\(.*\)";$$/\1/p' scripts/check-versions.mjs))
.PHONY: build-native build-sok build-fixture-registry build-fixture-registry-from-sok copy-frontend-browser run-browser copy-frontend-wailsv3 copy-frontend-tauriv2 copy-frontend-mygo copy-frontend-gpuikit build-gpuikit build-gpuikit-release test-wailsv3 test-tauriv2 test-mygo test-gpuikit test-hosts check-release-wailsv3 check-release-tauriv2 check-release-mygo check-rust-format check-rust-clippy check-go-format run-tauriv2 run-tauriv2-release build-tauriv2 build-tauriv2-release run-wailsv3 run-wailsv3-release build-wailsv3 build-wailsv3-release run-mygo run-mygo-release build-mygo build-mygo-release test-app test-app-start-linux test-app-capture-input-close test-app-host-go test-app-host-go-library test-app-activation test-app-section-design test-app-component-sheet-hosts test-app-kit-row-layout test-app-person-button-elsewhere test-app-activity-icons benchmark-input-latency measure-examples-size run-tauriv2 run-tauriv2-release run-wailsv3 run-wailsv3-release test-app

# rustup installs cargo in $(CARGO_HOME)/bin, which is ~/.cargo/bin when CARGO_HOME is not set, and adds the path to
# the shell profile. The shell of make does not read the profile, and a hosted runner sets CARGO_HOME outside HOME.
CARGO_HOME ?= $(HOME)/.cargo
export PATH := $(CARGO_HOME)/bin:$(PATH)
# GNU Make 3.81 runs a recipe line without shell characters itself and looks its program up in its own PATH, not in the
# exported one, and $(shell) does not receive the exported PATH either; so cargo is resolved once with that PATH and every
# recipe runs $(CARGO). The scripts that a recipe starts read the exported CARGO through cargoCommand of
# @soksak/window-check. check-cargo stops a target that runs cargo when none was found.
export CARGO := $(shell PATH="$(PATH)" command -v cargo)

.PHONY: check-cargo
check-cargo:
	@test -n "$(CARGO)" || { echo "make: cargo is on neither PATH nor $(CARGO_HOME)/bin; rustup installs it there" >&2; exit 1; }

# The command substitution of the target folder that cargo metadata reports: CARGO_TARGET_DIR, the build.target-dir of the cargo
# configuration, or target/ of the workspace. cargo writes its executables into that folder, so a recipe that copies or runs one takes
# it from there and follows a target folder outside the checkout. An assignment of it fails when cargo metadata fails or reports no
# target folder.
cargo-target = $$($(CARGO) metadata --format-version 1 --no-deps --locked | node -e 'const folder = JSON.parse(require("fs").readFileSync(0, "utf8")).target_directory; if (typeof folder !== "string" || folder === "") throw new Error("cargo metadata reports no target_directory"); console.log(folder)')

# Copies the executable $(1) that cargo built with the profile $(2) to the path $(3). A cargo metadata that fails or reports no target
# folder stops the recipe before the copy.
cargo-copy = target=$(cargo-target) && cp "$$target/$(2)/$(1)" $(3)

# Sets the shell variable sok to the sok of a measurement: SOK, or the sok of the debug build in the target folder of cargo. A cargo
# metadata that fails or reports no target folder ends the recipe.
measured-sok = sok='$(SOK)'; test -n "$$sok" || sok=$(cargo-target)/debug/sok || exit 1

# The minimum macOS version of the native apps, 14.4; the newest API that the native code calls, the display link of a window
# or a view (displayLinkWithTarget:selector:), needs macOS 14.0. This is the one declaration of the version: packages/native reads it,
# and every Go and Rust command of a target gets it here (docs/spec/hosts.md#packagesnative).
# Go passes it to cgo packages through CGO_CFLAGS and their external linker through -extldflags.
# Cgo-free native profiles pass GO_INTERNAL_LINK to the Go internal linker. Clang reads
# MACOSX_DEPLOYMENT_TARGET for a compile or a link without a version flag. Rust and cc read MACOSX_DEPLOYMENT_TARGET.
MACOS_MINIMUM = 14.4
# The comma of a feature list inside a call of a function of make, which would otherwise separate the arguments of the call.
comma := ,
# The system that runs make; a build target writes the application of this system (docs/spec/installation.md#application-forms).
SYSTEM := $(shell uname -s)
export PKG_CONFIG_PATH := $(CURDIR)/packages/native/build
ifeq ($(SYSTEM),Linux)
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
# The Wails application and the sok command line of its folder build without cgo, and the Wails application with the build tags
# purego and gtk3 of the purego GTK 3 backend of the Wails fork (build-wailsv3 below); check-host-debug compiles the Go modules
# of both in the same configuration.
WAILS_GO_ENV = CGO_ENABLED=0 $(GO_ENV)
WAILS_DEBUG_APP_TAGS = purego gtk3 $(WAILS_DEBUG_TAGS)
else
# go build puts CGO_CFLAGS into the cache key but not the contents of the static libraries that cgo links.
# Putting the library hash into CGO_CFLAGS recompiles and relinks the cgo packages when a library changes.
GO_CFLAGS    = -O2 -g -mmacosx-version-min=$(MACOS_MINIMUM)
# The environment of a Go command; the argument adds to CGO_CFLAGS. Cgo links also pass GO_LINK.
go-env       = MACOSX_DEPLOYMENT_TARGET=$(MACOS_MINIMUM) CGO_CFLAGS="$(GO_CFLAGS)$(if $(1), $(1))"
GO_ENV       = $(call go-env,-DSOKSAK_DARWIN_LIBRARY=$$(shasum -a 256 packages/native/build/libsoksak-darwin.a | cut -c1-16))
GO_LINK      = -extldflags=-mmacosx-version-min=$(MACOS_MINIMUM)
# The cgo-free Go linker does not read MACOSX_DEPLOYMENT_TARGET.
GO_INTERNAL_LINK = -macos=$(MACOS_MINIMUM)
# The Wails application and the sok command line of its bundle build with cgo and the debug tags alone (build-wailsv3 below).
WAILS_GO_ENV = $(GO_ENV)
WAILS_DEBUG_APP_TAGS = $(WAILS_DEBUG_TAGS)
endif
CARGO_ENV    = MACOSX_DEPLOYMENT_TARGET=$(MACOS_MINIMUM)

ifneq ($(SYSTEM),Linux)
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
sok-tauriv2 = $(CARGO_ENV) $(CARGO) build --locked -p soksak-sok $(if $(filter release,$(2)),--release) $(if $(filter debug,$(2)),--features $(TAURI_DEBUG_FEATURES),$(if $(DIAGNOSTIC_RELEASE),--features diagnostics)) && $(call cargo-copy,sok,$(2),$(1)/Contents/MacOS/sok)
sok-gpuikit = $(CARGO_ENV) $(CARGO) build --locked -p soksak-sok $(if $(filter release,$(2)),--release) $(if $(filter debug,$(2)),--features gpuikit$(comma)$(TAURI_DEBUG_FEATURES),$(if $(DIAGNOSTIC_RELEASE),--features gpuikit$(comma)diagnostics,--features gpuikit)) && $(call cargo-copy,sok,$(2),$(1)/Contents/MacOS/sok)

else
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

endif

# The native library build reads only the native sources. The Go bindings that the checks of the callback and host API declarations
# hold are compiled by the Go hosts, so those checks run with the builds and tests of the Go hosts, which install Go; the Rust host and
# the native tests install no Go. The checks compare the generated darwin bindings with the darwin headers, so GO_BINDING_CHECKS
# names them only on macOS; the Linux Go bindings bind the shared object through purego by hand, and the tests of the Linux module
# judge them (docs/spec/hosts.md#linux-state).
ifneq ($(SYSTEM),Linux)
GO_BINDING_CHECKS = check-host-callbacks check-host-api
endif
build-native:
	@$(MAKE) -C packages/native MACOS_MINIMUM=$(MACOS_MINIMUM)

.PHONY: build-native-mygo check-host-api create-host-api
check-host-api:
	@node scripts/check-host-api.mjs

create-host-api:
	@node scripts/check-host-api.mjs --write

.PHONY: build-native-tests
# The native library of mygo and the native test libraries of the host tests. On macOS mygo loads the dynamic library of build-mygo,
# and the Go host tests load the test library and the callback fixtures. On Linux every host loads the shared object of
# build-native, and the host tests load its test library of build-host-test, which links that shared object; the callback fixtures
# exist only for macOS. Both Linux targets take the shared object from build-native, so a parallel make builds it once.
ifneq ($(SYSTEM),Linux)
build-native-mygo: $(GO_BINDING_CHECKS)
	@$(MAKE) -C packages/native MACOS_MINIMUM=$(MACOS_MINIMUM) build-mygo

build-native-tests:
	@$(MAKE) -C packages/native MACOS_MINIMUM=$(MACOS_MINIMUM) build-host-test build-host-callback-abi build-host-callback-worker
else
build-native-mygo: build-native

build-native-tests: build-native
	@$(MAKE) -C packages/native MACOS_MINIMUM=$(MACOS_MINIMUM) build-host-test
endif

# The sok command line of the debug build, which builds and installs registries outside an application bundle.
build-sok: check-cargo
	@$(CARGO_ENV) $(CARGO) build --locked -p soksak-sok

# The fixture registry (docs/spec/plugin-processes.md#verification-boundaries). Packs every fixture plugin of e2e/fixtures and releases
# every fixture sidecar of e2e/fixtures/sidecars for the current platform, and then creates index.json in target/fixture-registry with
# one pack fixtures of every fixture plugin. It reads no plugin or sidecar repository and no registry index. Each fixture sidecar is
# built first with its own build script, because its release holds the executable that its sidecar.json declares.
# build-fixture-registry-from-sok builds the fixture sidecars and the registry with the sok that FIXTURE_SOK names and builds no sok.
FIXTURE_REGISTRY = target/fixture-registry
FIXTURE_SIDECARS = $(patsubst %/sidecar.json,%,$(wildcard e2e/fixtures/sidecars/*/sidecar.json))

build-fixture-registry: check-cargo build-sok
	@target=$(cargo-target) && $(MAKE) --no-print-directory build-fixture-registry-from-sok FIXTURE_SOK="$$target/debug/sok" FIXTURE_REGISTRY=$(FIXTURE_REGISTRY)

build-fixture-registry-from-sok:
	@case "$(FIXTURE_SOK)" in '') echo "build-fixture-registry-from-sok requires FIXTURE_SOK=PATH" >&2; exit 2;; esac
	@for dir in $(FIXTURE_SIDECARS); do $(CARGO_ENV) pnpm --dir "$$dir" run build || exit 1; done
	@node scripts/fixture-registry.mjs --sok "$(FIXTURE_SOK)" --out "$(FIXTURE_REGISTRY)"

# Stages the frontend. The argument is an extra flag. debug includes the page diagnostic module (--diagnostics) and release does not
# include it. Plugins and sidecars are not put in the bundle; they are installed into the configuration folder. The staged environment.json
# keeps the registry that the application declares, in debug and release builds alike; a window check sets the fixture registry in each
# configuration with `sok registry use` (scripts/test-app.mjs).
copy-wailsv3 = pnpm -F @soksak/wailsv3 exec sok-copy-frontend src/frontend $(1)
copy-tauriv2 = pnpm -F @soksak/tauriv2 exec sok-copy-frontend src/frontend $(1)
# No page runs the workbench on the mygo host, so its staging is the view root.
copy-mygo = pnpm -F @soksak/mygo exec sok-copy-frontend src/frontend --no-main-page $(1)
# The gpuikit application reads the staged page files beside its executable, so its staging folder is the bundle folder.
copy-gpuikit = pnpm -F @soksak/gpuikit exec sok-copy-frontend frontend $(1)

# Staging does not touch the bundle. The bundle is rebuilt only by the build targets. This keeps the executable of the debug app that checks use
# from being removed by the staging of a check target such as test-native.
# The Go sok module embeds the workbench declaration, the shortcut declaration and the plugin category case file, and go:embed reads only
# files inside the module, so the module holds copies of packages/workbench/workbench.json and shortcuts.json and of
# docs/spec/cases/plugin-categories.json. The copies are generated before each build and test of the
# Go sok module and are tracked: check-generated-copies fails when a tracked copy differs from its source. Rust sok includes the sources directly.
copy-sok-json:
	@cp packages/workbench/workbench.json packages/workbench/shortcuts.json docs/spec/cases/plugin-categories.json packages/sok/go/src/

.PHONY: copy-sok-json

# Copies the published contract case files of @soksak/plugin-api from docs/spec/cases with the same bytes: every file of the
# sidecar and layout folders, the status value cases, and each published page-wire and view-wire file from its case file.
# published-cases names this target when a copy differs.
create-published-cases:
	@cp docs/spec/cases/sidecars/* packages/plugin-api/contract/sidecars/
	@cp docs/spec/cases/layout/* packages/plugin-api/contract/layout/
	@cp docs/spec/cases/status-values.json packages/plugin-api/contract/status-values.json
	@for file in packages/plugin-api/contract/page-wire/*.json; do cp docs/spec/cases/page-wire/$$(basename $$file) $$file; done
	@for file in packages/plugin-api/contract/view-wire/*.json; do cp docs/spec/cases/view-wire/$$(basename $$file) $$file; done

.PHONY: create-published-cases

# Regenerates the committed event tables from docs/spec/events.json: the copy of the window-check core catalog and the Go, Rust and
# JavaScript class tables (scripts/generate-event-classes.mjs). Run it after each change of docs/spec/events.json.
create-events:
	@cp docs/spec/events.json packages/window-check/core-events.json
	@node scripts/generate-event-classes.mjs

.PHONY: create-events
build-wailsv3 build-wailsv3-release build-mygo build-mygo-release check-host-debug test-wailsv3 test-mygo: copy-sok-json

copy-frontend-wailsv3: build
	@$(call copy-wailsv3,--diagnostics)

copy-frontend-tauriv2: build
	@$(call copy-tauriv2,--diagnostics)

copy-frontend-mygo: build
	@$(call copy-mygo,--diagnostics)

copy-frontend-gpuikit: build
	@$(call copy-gpuikit,--diagnostics)

ifneq ($(SYSTEM),Linux)
# generate_context! includes the frontend, so this rebuilds the crate.
build-tauriv2: check-cargo build-native copy-frontend-tauriv2
	@$(call bundle-info,$(TAURI_DEBUG_BUNDLE),tauriv2)
	@$(call bundle-dev,$(TAURI_DEBUG_BUNDLE),tauriv2)
	@touch apps/tauriv2/src/main.rs
	@$(CARGO_ENV) $(CARGO) build --locked -p sok-tauriv2 --features $(TAURI_DEBUG_FEATURES)
	@$(call cargo-copy,sok-tauriv2,debug,$(call staging,$(TAURI_DEBUG_BUNDLE))/Contents/MacOS/sok-tauriv2)
	@$(call sok-tauriv2,$(call staging,$(TAURI_DEBUG_BUNDLE)),debug)
	@$(call bundle-sign,$(TAURI_DEBUG_BUNDLE))
	@$(call bundle-install,$(TAURI_DEBUG_BUNDLE))

build-tauriv2-release: check-cargo build-native build
	@$(call bundle-info,$(TAURI_RELEASE_BUNDLE),tauriv2)
	@$(call copy-tauriv2,$(if $(DIAGNOSTIC_RELEASE),--diagnostics))
	@touch apps/tauriv2/src/main.rs
	@$(CARGO_ENV) $(CARGO) build --locked --release -p sok-tauriv2 $(if $(DIAGNOSTIC_RELEASE),--features diagnostics)
	@$(call cargo-copy,sok-tauriv2,release,$(call staging,$(TAURI_RELEASE_BUNDLE))/Contents/MacOS/sok-tauriv2)
	@$(call sok-tauriv2,$(call staging,$(TAURI_RELEASE_BUNDLE)),release)
	@$(call bundle-sign,$(TAURI_RELEASE_BUNDLE))
	@$(call bundle-install,$(TAURI_RELEASE_BUNDLE))

build-wailsv3: check-host-callbacks check-host-api build-native copy-frontend-wailsv3
	@$(call bundle-info,$(WAILS_DEBUG_BUNDLE),wailsv3)
	@$(call bundle-dev,$(WAILS_DEBUG_BUNDLE),wailsv3)
	@$(GO_ENV) go build -C apps/wailsv3 -tags "$(WAILS_DEBUG_TAGS)" -ldflags "$(GO_LINK)" -o ../../$(call staging,$(WAILS_DEBUG_BUNDLE))/Contents/MacOS/sok-wailsv3 ./src
	@$(call sok-wailsv3,$(call staging,$(WAILS_DEBUG_BUNDLE)),debug)
	@$(call bundle-sign,$(WAILS_DEBUG_BUNDLE))
	@$(call bundle-install,$(WAILS_DEBUG_BUNDLE))

build-wailsv3-release: check-host-callbacks check-host-api build-native build
	@$(call bundle-info,$(WAILS_RELEASE_BUNDLE),wailsv3)
	@$(call copy-wailsv3,$(if $(DIAGNOSTIC_RELEASE),--diagnostics))
	@$(GO_ENV) go build -C apps/wailsv3 -trimpath $(if $(DIAGNOSTIC_RELEASE),-tags diagnostics) -ldflags "-s -w $(GO_LINK)" -o ../../$(call staging,$(WAILS_RELEASE_BUNDLE))/Contents/MacOS/sok-wailsv3 ./src
	@$(call sok-wailsv3,$(call staging,$(WAILS_RELEASE_BUNDLE)),release)
	@$(call bundle-sign,$(WAILS_RELEASE_BUNDLE))
	@$(call bundle-install,$(WAILS_RELEASE_BUNDLE))

build-mygo: build-native-mygo copy-frontend-mygo
	@$(call bundle-info,$(MYGO_DEBUG_BUNDLE),mygo)
	@$(call bundle-dev,$(MYGO_DEBUG_BUNDLE),mygo)
	@CGO_ENABLED=0 MACOSX_DEPLOYMENT_TARGET=$(MACOS_MINIMUM) go build -C apps/mygo -tags "diagnostics dev" -ldflags "$(GO_INTERNAL_LINK)" -o ../../$(call staging,$(MYGO_DEBUG_BUNDLE))/Contents/MacOS/sok-mygo ./src
	@mkdir -p $(call staging,$(MYGO_DEBUG_BUNDLE))/Contents/Frameworks
	@cp packages/native/build/mygo/libsoksak-darwin.dylib $(call staging,$(MYGO_DEBUG_BUNDLE))/Contents/Frameworks/
	@$(call sok-mygo,$(call staging,$(MYGO_DEBUG_BUNDLE)),debug)
	@$(call bundle-sign,$(MYGO_DEBUG_BUNDLE))
	@$(call bundle-install,$(MYGO_DEBUG_BUNDLE))

build-gpuikit: check-cargo build-native copy-frontend-gpuikit
	@$(call bundle-info,$(GPUKIT_DEBUG_BUNDLE),gpuikit)
	@$(call bundle-dev,$(GPUKIT_DEBUG_BUNDLE),gpuikit)
	@$(CARGO_ENV) $(CARGO) build --locked -p sok-gpuikit --features gpuikit,$(TAURI_DEBUG_FEATURES)
	@$(call cargo-copy,sok-gpuikit,debug,$(call staging,$(GPUKIT_DEBUG_BUNDLE))/Contents/MacOS/sok-gpuikit)
	@mkdir -p $(call staging,$(GPUKIT_DEBUG_BUNDLE))/Contents/MacOS
	@cp -R apps/gpuikit/frontend $(call staging,$(GPUKIT_DEBUG_BUNDLE))/Contents/MacOS/frontend
	@$(call sok-gpuikit,$(call staging,$(GPUKIT_DEBUG_BUNDLE)),debug)
	@$(call bundle-sign,$(GPUKIT_DEBUG_BUNDLE))
	@$(call bundle-install,$(GPUKIT_DEBUG_BUNDLE))

build-gpuikit-release: check-cargo build-native build
	@$(call bundle-info,$(GPUKIT_RELEASE_BUNDLE),gpuikit)
	@$(call copy-gpuikit,$(if $(DIAGNOSTIC_RELEASE),--diagnostics))
	@$(CARGO_ENV) $(CARGO) build --locked --release -p sok-gpuikit $(if $(DIAGNOSTIC_RELEASE),--features gpuikit$(comma)diagnostics,--features gpuikit)
	@$(call cargo-copy,sok-gpuikit,release,$(call staging,$(GPUKIT_RELEASE_BUNDLE))/Contents/MacOS/sok-gpuikit)
	@cp -R apps/gpuikit/frontend $(call staging,$(GPUKIT_RELEASE_BUNDLE))/Contents/MacOS/frontend
	@$(call sok-gpuikit,$(call staging,$(GPUKIT_RELEASE_BUNDLE)),release)
	@$(call bundle-sign,$(GPUKIT_RELEASE_BUNDLE))
	@$(call bundle-install,$(GPUKIT_RELEASE_BUNDLE))

build-mygo-release: build-native-mygo build
	@$(call bundle-info,$(MYGO_RELEASE_BUNDLE),mygo)
	@$(call copy-mygo,$(if $(DIAGNOSTIC_RELEASE),--diagnostics))
	@CGO_ENABLED=0 MACOSX_DEPLOYMENT_TARGET=$(MACOS_MINIMUM) go build -C apps/mygo -trimpath $(if $(DIAGNOSTIC_RELEASE),-tags diagnostics) -ldflags "-s -w $(GO_INTERNAL_LINK)" -o ../../$(call staging,$(MYGO_RELEASE_BUNDLE))/Contents/MacOS/sok-mygo ./src
	@mkdir -p $(call staging,$(MYGO_RELEASE_BUNDLE))/Contents/Frameworks
	@cp packages/native/build/mygo/libsoksak-darwin.dylib $(call staging,$(MYGO_RELEASE_BUNDLE))/Contents/Frameworks/
	@$(call sok-mygo,$(call staging,$(MYGO_RELEASE_BUNDLE)),release)
	@$(call bundle-sign,$(MYGO_RELEASE_BUNDLE))
	@$(call bundle-install,$(MYGO_RELEASE_BUNDLE))

else
# generate_context! includes the frontend, so this rebuilds the crate.
build-tauriv2: check-cargo build-native copy-frontend-tauriv2
	@$(call folder-prepare,$(TAURI_DEBUG_BUNDLE),tauriv2)
	@touch apps/tauriv2/src/main.rs
	@$(CARGO) build --locked -p sok-tauriv2 --features $(TAURI_DEBUG_FEATURES)
	@$(call cargo-copy,sok-tauriv2,debug,$(call staging,$(TAURI_DEBUG_BUNDLE))/sok-tauriv2)
	@$(call sok-tauriv2,$(call staging,$(TAURI_DEBUG_BUNDLE)),debug)
	@$(call folder-install,$(TAURI_DEBUG_BUNDLE))

build-tauriv2-release: check-cargo build-native build
	@$(call folder-prepare,$(TAURI_RELEASE_BUNDLE),tauriv2)
	@$(call copy-tauriv2,$(if $(DIAGNOSTIC_RELEASE),--diagnostics))
	@touch apps/tauriv2/src/main.rs
	@$(CARGO) build --locked --release -p sok-tauriv2 $(if $(DIAGNOSTIC_RELEASE),--features diagnostics)
	@$(call cargo-copy,sok-tauriv2,release,$(call staging,$(TAURI_RELEASE_BUNDLE))/sok-tauriv2)
	@$(call sok-tauriv2,$(call staging,$(TAURI_RELEASE_BUNDLE)),release)
	@$(call folder-install,$(TAURI_RELEASE_BUNDLE))

# Wails builds without cgo with the build tags purego and gtk3, because its framework adapter runs the purego GTK 3 backend of the
# Wails fork, which loads GTK 3 and WebKitGTK 4.1 as the other hosts do, through the main-thread protocol of the native library
# (docs/spec/hosts.md#main-thread-of-the-wails-host).
build-wailsv3: build-native copy-frontend-wailsv3
	@$(call folder-prepare,$(WAILS_DEBUG_BUNDLE),wailsv3)
	@CGO_ENABLED=0 go build -C apps/wailsv3 -tags "$(WAILS_DEBUG_APP_TAGS)" -ldflags "$(GO_ORIGIN)" -o ../../$(call staging,$(WAILS_DEBUG_BUNDLE))/sok-wailsv3 ./src
	@$(call sok-wailsv3,$(call staging,$(WAILS_DEBUG_BUNDLE)),debug)
	@$(call folder-install,$(WAILS_DEBUG_BUNDLE))

build-wailsv3-release: build-native build
	@$(call folder-prepare,$(WAILS_RELEASE_BUNDLE),wailsv3)
	@$(call copy-wailsv3,$(if $(DIAGNOSTIC_RELEASE),--diagnostics))
	@CGO_ENABLED=0 go build -C apps/wailsv3 -trimpath -tags "purego gtk3$(if $(DIAGNOSTIC_RELEASE), diagnostics)" -ldflags "-s -w $(GO_ORIGIN)" -o ../../$(call staging,$(WAILS_RELEASE_BUNDLE))/sok-wailsv3 ./src
	@$(call sok-wailsv3,$(call staging,$(WAILS_RELEASE_BUNDLE)),release)
	@$(call folder-install,$(WAILS_RELEASE_BUNDLE))

# The Linux mygo application loads the shared object of the Linux build of packages/native, which the other applications load too.
build-mygo: build-native copy-frontend-mygo
	@$(call folder-prepare,$(MYGO_DEBUG_BUNDLE),mygo)
	@CGO_ENABLED=0 go build -C apps/mygo -tags "diagnostics dev" -ldflags "$(GO_ORIGIN)" -o ../../$(call staging,$(MYGO_DEBUG_BUNDLE))/sok-mygo ./src
	@$(call sok-mygo,$(call staging,$(MYGO_DEBUG_BUNDLE)),debug)
	@$(call folder-install,$(MYGO_DEBUG_BUNDLE))

build-mygo-release: build-native build
	@$(call folder-prepare,$(MYGO_RELEASE_BUNDLE),mygo)
	@$(call copy-mygo,$(if $(DIAGNOSTIC_RELEASE),--diagnostics))
	@CGO_ENABLED=0 go build -C apps/mygo -trimpath $(if $(DIAGNOSTIC_RELEASE),-tags diagnostics) -ldflags "-s -w $(GO_ORIGIN)" -o ../../$(call staging,$(MYGO_RELEASE_BUNDLE))/sok-mygo ./src
	@$(call sok-mygo,$(call staging,$(MYGO_RELEASE_BUNDLE)),release)
	@$(call folder-install,$(MYGO_RELEASE_BUNDLE))

# The gpuikit application reads its pages from the folder frontend beside its executable.
build-gpuikit: check-cargo build-native copy-frontend-gpuikit
	@$(call folder-prepare,$(GPUKIT_DEBUG_BUNDLE),gpuikit)
	@$(CARGO) build --locked -p sok-gpuikit --features gpuikit,$(TAURI_DEBUG_FEATURES)
	@$(call cargo-copy,sok-gpuikit,debug,$(call staging,$(GPUKIT_DEBUG_BUNDLE))/sok-gpuikit)
	@cp -R apps/gpuikit/frontend $(call staging,$(GPUKIT_DEBUG_BUNDLE))/frontend
	@$(call sok-gpuikit,$(call staging,$(GPUKIT_DEBUG_BUNDLE)),debug)
	@$(call folder-install,$(GPUKIT_DEBUG_BUNDLE))

build-gpuikit-release: check-cargo build-native build
	@$(call folder-prepare,$(GPUKIT_RELEASE_BUNDLE),gpuikit)
	@$(call copy-gpuikit,$(if $(DIAGNOSTIC_RELEASE),--diagnostics))
	@$(CARGO) build --locked --release -p sok-gpuikit --features gpuikit$(if $(DIAGNOSTIC_RELEASE),$(comma)diagnostics)
	@$(call cargo-copy,sok-gpuikit,release,$(call staging,$(GPUKIT_RELEASE_BUNDLE))/sok-gpuikit)
	@cp -R apps/gpuikit/frontend $(call staging,$(GPUKIT_RELEASE_BUNDLE))/frontend
	@$(call sok-gpuikit,$(call staging,$(GPUKIT_RELEASE_BUNDLE)),release)
	@$(call folder-install,$(GPUKIT_RELEASE_BUNDLE))

endif

run-tauriv2: build-tauriv2
	@./$(TAURI_DEBUG)

run-tauriv2-release: build-tauriv2-release
	@./$(TAURI_RELEASE)

run-wailsv3: build-wailsv3
	@./$(WAILS_DEBUG)

run-wailsv3-release: build-wailsv3-release
	@./$(WAILS_RELEASE)

run-mygo: build-mygo
	@./$(MYGO_DEBUG)

run-mygo-release: build-mygo-release
	@./$(MYGO_RELEASE)

# Unit checks of native code. Runs the shared input check and the host contract check, which runs the tests of the two hosts.
# The checks of a sidecar run in each sidecar repository.
test-native: build-native copy-frontend-wailsv3 copy-frontend-tauriv2
	@$(MAKE) check-rust-format
	@$(MAKE) check-rust-clippy
	@$(MAKE) check-go-format
	@$(MAKE) -C packages/native MACOS_MINIMUM=$(MACOS_MINIMUM) test
	@$(MAKE) test-hosts

# Checks that every Go file the repository tracks is in gofmt form. Reports every file of a different form and fails.
check-go-format:
	@files=$$(git ls-files '*.go'); \
	  unformatted=$$(gofmt -l $$files) || exit 1; \
	  if [ -n "$$unformatted" ]; then echo "Go files not in gofmt format:" >&2; echo "$$unformatted" >&2; exit 1; fi; \
	  echo "Go format check passed: $$(echo $$files | wc -w | tr -d ' ') files"

# Rejects a change of a lockfile or a Go module checksum file against the index. Every CI job that installs dependencies runs it,
# so a change made by the install of a job is refused, and check-preflight lists it.
check-lockfiles:
	@git diff --exit-code -- Cargo.lock pnpm-lock.yaml go.work.sum ':(glob)**/go.mod' ':(glob)**/go.sum'

# Checks every package and test of the Rust workspace in the diagnostic build and the default build without clippy warnings.
# generate_context! of sok-tauriv2 reads the staged frontend (frontendDist), so the check stages it first, as test-native does.
# Both builds name the feature host-test of soksak-host, so the targets and the code that the feature selects are checked by this
# target itself and not only through the dev-dependency of another member that enables it. On macOS the build script of the feature
# links the host test library, so the check builds it first.
check-rust-clippy: check-cargo build-native build-native-tests copy-frontend-tauriv2
	@$(CARGO_ENV) $(CARGO) clippy --locked --workspace --tests --features soksak-host-tauriv2/diagnostics,soksak-host/host-test -- -D warnings
	@$(CARGO_ENV) $(CARGO) clippy --locked --workspace --tests --features soksak-host/host-test -- -D warnings
	@echo "Rust clippy check passed: 1 workspace, diagnostics and default builds, each with the host-test feature of soksak-host"

# Checks that every package of the Rust workspace and every Rust fixture sidecar, each its own workspace, is in rustfmt form.
FIXTURE_RUST_MANIFESTS = $(wildcard e2e/fixtures/sidecars/*/Cargo.toml)
check-rust-format: check-cargo
	@$(CARGO) fmt --all --check
	@for manifest in $(FIXTURE_RUST_MANIFESTS); do $(CARGO) fmt --all --check --manifest-path "$$manifest" || exit 1; done
	@echo "Rust format check passed: 1 workspace and $(words $(FIXTURE_RUST_MANIFESTS)) fixture sidecar workspaces"

# Runs the tests of the hosts in the default configuration and the diagnostic configuration and checks from the results that the host contract cases
# (docs/spec/host-contract.md) run at the same level.
# Host contract tests build their fixture plugins and sidecars under test-owned temporary directories.
test-hosts: check-cargo build-native-mygo build-native-tests copy-frontend-wailsv3 copy-frontend-tauriv2 copy-frontend-mygo copy-sok-json
	@$(TEST_DISPLAY) $(call go-env) $(CARGO_ENV) node scripts/test-hosts.mjs --go-ldflags="$(GO_INTERNAL_LINK)" --cgo-ldflags="$(GO_LINK)"

# Per-language CI checks use the same selected host contract without discovering or building the other host.
test-wailsv3: $(GO_BINDING_CHECKS) build-native build-native-tests copy-frontend-wailsv3
	@$(TEST_DISPLAY) $(call go-env) node scripts/test-hosts.mjs --host wailsv3 --cgo-ldflags="$(GO_LINK)"

test-tauriv2: check-cargo build-native build-native-tests copy-frontend-tauriv2
	@$(TEST_DISPLAY) $(CARGO_ENV) node scripts/test-hosts.mjs --host tauriv2
	@$(CARGO_ENV) node scripts/rust-tests.mjs --manifest apps/tauriv2/Cargo.toml --package sok-tauriv2 --features host-test --test-target test:view_theme_reload_test
	@$(CARGO_ENV) node scripts/rust-tests.mjs --manifest apps/tauriv2/Cargo.toml --package sok-tauriv2 --features host-test --test-target test:view_reload_record_test

# The contract run of the gpuikit host: the Rust language host library, the Rust sok and the GPUI framework adapter.
test-gpuikit: check-cargo build-native build-native-tests
	@$(TEST_DISPLAY) $(CARGO_ENV) node scripts/test-hosts.mjs --host gpuikit

# The contract run of the mygo host, and the unit tests of its workbench and of its application.
test-mygo: build-native-mygo build-native-tests copy-frontend-mygo
	@CGO_ENABLED=0 $(call go-env) node scripts/go-tests.mjs --package './packages/workbench-mygo/...' --count 1 --timeout $(TEST_TIMEOUT) --ldflags='$(GO_INTERNAL_LINK)'
	@$(TEST_DISPLAY) $(call go-env) node scripts/test-hosts.mjs --host mygo --go-ldflags="$(GO_INTERNAL_LINK)"
	@pnpm -F @soksak/mygo test

# The refusal of a release check target on Linux: the check reads Info.plist, Contents/MacOS and the Mach-O load commands of a macOS
# application bundle, and the Linux release publishes folder applications, which it does not read.
release-check-refusal = echo "$(1) reads the macOS application bundles that the macOS release publishes (Info.plist, Contents/MacOS, Mach-O executables); the Linux release publishes folder applications, which it does not read, so it runs on macOS, not on Linux" >&2; exit 1

# Builds release and checks that the staged frontend and the release executables hold no diagnostic code. The check reads the macOS
# application bundles that the macOS release publishes, so on Linux it builds nothing and fails with the reason
# (docs/operations/examples.md#release).
ifneq ($(SYSTEM),Linux)
check-release: build-wailsv3-release build-tauriv2-release build-mygo-release
	@node scripts/check-release.mjs --macos-minimum $(MACOS_MINIMUM) --wailsv3-bundle "$(WAILS_RELEASE_BUNDLE)" --tauriv2-bundle "$(TAURI_RELEASE_BUNDLE)" --mygo-bundle "$(MYGO_RELEASE_BUNDLE)"
else
check-release:
	@$(call release-check-refusal,$@)
endif

# Release host checks build and audit only the selected application bundle; the release reads no registry (docs/spec/verification.md).
# On Linux each builds nothing and fails with the reason of check-release.
ifneq ($(SYSTEM),Linux)
check-release-wailsv3: build-wailsv3-release
	@node scripts/check-release.mjs --host wailsv3 --macos-minimum $(MACOS_MINIMUM) --wailsv3-bundle "$(WAILS_RELEASE_BUNDLE)"

check-release-tauriv2: build-tauriv2-release
	@node scripts/check-release.mjs --host tauriv2 --macos-minimum $(MACOS_MINIMUM) --tauriv2-bundle "$(TAURI_RELEASE_BUNDLE)"

check-release-mygo: build-mygo-release
	@node scripts/check-release.mjs --host mygo --macos-minimum $(MACOS_MINIMUM) --mygo-bundle "$(MYGO_RELEASE_BUNDLE)"
else
check-release-wailsv3 check-release-tauriv2 check-release-mygo:
	@$(call release-check-refusal,$@)
endif

# The window checks drive running applications in sequence through the local endpoint; the harness does not start them.
# The end-to-end checks (docs/operations/examples.md#test-kinds): the window checks of the running applications and the native
# end-to-end tests. They need a display, so they run only locally. test-app-activation runs the checks of the input method of the
# system, which a person approves because they activate the applications and change the input source.
# Each e2e target builds the three debug applications and the fixture registry of e2e/fixtures, and scripts/test-app.mjs runs the
# window-check script and the native end-to-end target of its tier in a new configuration root under target/e2e: it installs every
# fixture plugin into each application, starts the applications, runs the checks and quits the applications.
E2E_BUILD = build-wailsv3 build-tauriv2 build-mygo build-fixture-registry
# The registered Go TestE2E cases currently belong to the mygo adapter. The source
# inventory in test-kinds.test.mjs rejects future cases outside this declared scope.
# Display and activation requirements remain those of each case.
test-app-host-go: build-native-mygo build-native-tests
	@CGO_ENABLED=0 $(call go-env) node scripts/go-tests.mjs --package './packages/host/mygo/tests/...' --tags 'e2e diagnostics mygo' --test '^TestE2E' --count 1 --timeout $(TEST_TIMEOUT) --ldflags='$(GO_INTERNAL_LINK)'

# The end-to-end tests of the Go host library record a shown window through the native library that the library links with
# cgo, so they run through the maintained Go runner with the cgo link instead of the cgo-free runner of the mygo adapter.
test-app-host-go-library: build-native build-native-tests
	@$(call go-env) node scripts/go-tests.mjs --package './packages/host/go/src' --tags 'e2e diagnostics' --test '^TestE2E' --count 1 --timeout $(TEST_TIMEOUT) --cgo-ldflags='$(GO_LINK)'

test-app: check-docs check-app-tests check-exposure $(E2E_BUILD)
	@node scripts/test-app.mjs --script test-app --native test-app

# Focused native application checks; preparation, auditing and cleanup use the ordinary window runner.
test-app-capture-input-close: check-docs check-app-tests check-exposure $(E2E_BUILD)
	@node scripts/test-app.mjs --script test-app:capture-input-close

# The start check on Linux: builds the Tauri and the Wails application, and scripts/test-app.mjs starts each in a run of its own on an
# Xvfb display and a session bus of its own without plugins, checks that its main window becomes ready (e2e/window-ready.test.mjs),
# quits it and fails on a process that remains (docs/operations/examples.md#end-to-end-run). It starts the application folders that
# build-tauriv2 and build-wailsv3 write on Linux. The check of the start needs no plugin, and the fixture registry does not build on
# Linux, because the fixture sidecar agentprobe links the process identity library, which is built for macOS only. Both runs run,
# and the target fails when either fails. The mygo application refuses to start on Linux (docs/spec/installation.md#application-forms).
test-app-start-linux: build-tauriv2 build-wailsv3
	@test "$$(uname -s)" = Linux || { echo "test-app-start-linux starts the Linux applications on a Linux host, not on $$(uname -s)" >&2; exit 1; }
	@status=0; for app in tauriv2 wailsv3; do \
	  node scripts/test-app.mjs --script test-app:start --application $$app --without-plugins || { echo "FAIL: start check of $$app" >&2; status=1; }; \
	done; exit $$status

test-app-activation: $(E2E_BUILD)
	@node scripts/test-app.mjs --script test-app:activation --native test-app-activation

# These targets run one observation, benchmark or repeat against applications that already run; they build and start nothing.
# Leaves stills of the sections in target/section-design for inspection at original resolution.
test-app-section-design: $(E2E_BUILD)
	@node scripts/test-app.mjs --script test-app:section-design

# Captures the component sheet in mygo, Wails and Tauri, light and dark, at 1200 by 800 and zoom 1, and compares its element sizes across
# the hosts within 0.5 (e2e/component-sheet-hosts.test.mjs, F1259-5-3).
test-app-component-sheet-hosts: $(E2E_BUILD)
	@node scripts/test-app.mjs --script test-app:component-sheet-hosts

# Draws rows of the view component kit in boxes 280, 400 and 760 points wide in the WebKit of each host and checks that each row lays out by
# the width of its box: every label drawn, no value past its box (e2e/kit-row-layout.test.mjs, F1865-7).
test-app-kit-row-layout: $(E2E_BUILD)
	@node scripts/test-app.mjs --script test-app:kit-row-layout

# Double-clicks a group name of each host while a person holds the trackpad or a mouse button in another application; the check
# waits for that press (e2e/activation/manual/person-button-elsewhere.test.mjs, F1774-142).
test-app-person-button-elsewhere: $(E2E_BUILD)
	@node scripts/test-app.mjs --script test-app:person-button-elsewhere

# Leaves stills of the activity icons in target/activity-icons for inspection at original resolution.
test-app-activity-icons: $(E2E_BUILD)
	@node scripts/test-app.mjs --script test-app:activity-icons

# The window batch: the title bar height of a start (F1290-11-1-2), the card places of every host (F1290-12) and the cmd rows of the
# shortcut table pressed as keys (F1303-2), run by one window-check script in the same configuration root as the other targets.
test-app-window-batch: check-docs check-app-tests check-exposure $(E2E_BUILD)
	@node scripts/test-app.mjs --script test-app:window-batch

test-app-card-sidebar-current:
	@pnpm -F @soksak/e2e run test-app:card-sidebar-current

test-app-view-focus-current:
	@pnpm -F @soksak/e2e run test-app:view-focus-current

test-app-shutdown:
	@pnpm -F @soksak/e2e run test-app:shutdown

# B3_OUT=FILE writes the B3 output of the benchmark to FILE (e2e/benchmark/cases/b3-run.mjs). The view drag and the resize catch-up
# measure in two states and take with B3_OUT the state TRACE, one of the state names of the benchmark in B3_MEASUREMENTS of
# e2e/benchmark/measurements.mjs: TRACE=0|frame-records for the view drag and TRACE=captured|frame-records for the resize catch-up; the
# view drag takes ACCESSIBILITY=1 and GC_LOOP=1 (e2e/benchmark/cases/view-drag.mjs). The benchmark refuses a value that it does
# not take.
B3_BENCHMARK_ENV = $(if $(B3_OUT),SOKSAK_B3_OUT="$(abspath $(B3_OUT))") $(if $(TRACE),SOKSAK_B3_TRACE="$(TRACE)")
benchmark-view-drag:
	@$(B3_BENCHMARK_ENV) $(if $(ACCESSIBILITY),SOKSAK_ACCESSIBILITY="$(ACCESSIBILITY)") \
	  $(if $(GC_LOOP),SOKSAK_GC_LOOP="$(GC_LOOP)") pnpm -F @soksak/e2e run benchmark:view-drag

benchmark-resize-catch-up:
	@$(B3_BENCHMARK_ENV) pnpm -F @soksak/e2e run benchmark:resize-catch-up

# The benchmark of an empty mygo window (docs/operations/examples.md#empty-window-benchmark): it opens a window of the framework without
# the mygo framework adapter. SECONDS is the time over which it reads the CPU.
benchmark-empty-window:
	@CGO_ENABLED=0 $(call go-env) go -C packages/host/mygo run -ldflags "$(GO_INTERNAL_LINK)" ./benchmark/platform/darwin $(if $(SECONDS),--seconds $(SECONDS))

benchmark-idle-tab:
	@$(B3_BENCHMARK_ENV) pnpm -F @soksak/e2e run benchmark:idle-tab

benchmark-split-load:
	@$(B3_BENCHMARK_ENV) pnpm -F @soksak/e2e run benchmark:split-load

benchmark-plain-view:
	@pnpm -F @soksak/e2e run benchmark:plain-view

# Three benchmarks of cards whose view holds a native image region drawn by a sidecar, the raster probe fixture, against the running
# applications of SOKSAK_APP (all three by default); each reports its figures and judges none. benchmark-click-cpu
# (docs/operations/examples.md#click-cpu-benchmark) clicks ten cards 100 times; benchmark-scroll-cpu
# (docs/operations/examples.md#scroll-cpu-benchmark) scrolls 10000 retained lines with native wheels; benchmark-layout-redraw
# (docs/operations/examples.md#layout-redraw-benchmark) counts the recorded frames in which a card shows none of its raster during a
# balance, a divider drag and a leader change.
benchmark-click-cpu:
	@pnpm -F @soksak/e2e run benchmark:click-cpu

benchmark-scroll-cpu:
	@pnpm -F @soksak/e2e run benchmark:scroll-cpu

benchmark-layout-redraw:
	@pnpm -F @soksak/e2e run benchmark:layout-redraw

# The time from a key to its arrival in the input probe of an open application (docs/operations/examples.md#input-latency): APP names the application, by
# default mygo, and SOKSAK_CONFIG_DIR the configuration folder that the application runs with.
benchmark-input-latency:
	@$(B3_BENCHMARK_ENV) SOKSAK_APP=$(or $(APP),mygo) node scripts/node-tests.mjs --script benchmark:input-latency --concurrency 1 --timeout 600

repeat-app-test:
	@case "$(FILE)" in '') echo "repeat-app-test requires FILE=<test file> NAME=<test name pattern> COUNT=<n>" >&2; exit 2;; esac
	@case "$(COUNT)" in ''|*[!0-9]*|0) echo "repeat-app-test requires COUNT=<n> with n >= 1" >&2; exit 2;; esac
	@pnpm -F @soksak/e2e run repeat --file '$(FILE)' --name '$(NAME)' --count $(COUNT)

# The three-host benchmark B3 (scripts/benchmark-b3.mjs, docs/operations/examples.md#three-host-benchmark): it checks the BASELINE checkout
# against the baseline record b3/baseline.json of the git common directory, builds the release bundles of this checkout and of BASELINE, installs
# the registry index INDEX into the configuration of each current host and BASELINE_INDEX into each baseline host, starts and quits each
# application for each run of each scenario and writes one session folder under b3 of the git common directory for make check-b3. It builds
# no plugin or sidecar; it measures the installed environment and gates no release. It runs
# the accessibility client of S13, which needs the Accessibility permission, so a person runs S13 (F622).
benchmark-b3:
	@case "$(PHASE)" in 1|final) ;; *) echo "benchmark-b3 requires PHASE=1|final RUNS=<n> BASELINE=<checkout> INDEX=<index> BASELINE_INDEX=<index>" >&2; exit 2;; esac
	@case "$(RUNS)" in ''|*[!0-9]*|0*) echo "benchmark-b3 requires PHASE=1|final RUNS=<n> BASELINE=<checkout> INDEX=<index> BASELINE_INDEX=<index>" >&2; exit 2;; esac
	@case "$(BASELINE)" in '') echo "benchmark-b3 requires PHASE=1|final RUNS=<n> BASELINE=<checkout> INDEX=<index> BASELINE_INDEX=<index>" >&2; exit 2;; esac
	@case "$(INDEX)" in '') echo "benchmark-b3 requires PHASE=1|final RUNS=<n> BASELINE=<checkout> INDEX=<index> BASELINE_INDEX=<index>" >&2; exit 2;; esac
	@case "$(BASELINE_INDEX)" in '') echo "benchmark-b3 requires PHASE=1|final RUNS=<n> BASELINE=<checkout> INDEX=<index> BASELINE_INDEX=<index>" >&2; exit 2;; esac
	@node scripts/benchmark-b3.mjs --phase $(PHASE) --runs $(RUNS) --baseline "$(BASELINE)" --index "$(INDEX)" --baseline-index "$(BASELINE_INDEX)"

# Judges a session folder of make benchmark-b3 against docs/spec/performance-goals.json without starting an application and prints each
# value with its runs, its spread and its result (scripts/b3-judge.mjs, docs/operations/examples.md#three-host-benchmark).
check-b3:
	@case "$(SESSION)" in '') echo "check-b3 requires SESSION=<session folder of make benchmark-b3>" >&2; exit 2;; esac
	@node scripts/b3-judge.mjs --session "$(SESSION)"

# The two-profile builds of the three apps and their sizes.
measure-examples-size: build-tauriv2 build-tauriv2-release build-wailsv3-release build-wailsv3 build-mygo build-mygo-release
	@printf "%-10s %10s %10s\n" "" debug release
	@printf "%-10s %9.1fM %9.1fM\n" tauriv2 \
	  $$(echo "$$(stat -f%z $(TAURI_DEBUG))/1048576" | bc -l) \
	  $$(echo "$$(stat -f%z $(TAURI_RELEASE))/1048576" | bc -l)
	@printf "%-10s %9.1fM %9.1fM\n" wailsv3 \
	  $$(echo "$$(stat -f%z $(WAILS_DEBUG))/1048576" | bc -l) \
	  $$(echo "$$(stat -f%z $(WAILS_RELEASE))/1048576" | bc -l)
	@printf "%-10s %9.1fM %9.1fM\n" mygo \
	  $$(echo "$$(stat -f%z $(MYGO_DEBUG))/1048576" | bc -l) \
	  $$(echo "$$(stat -f%z $(MYGO_RELEASE))/1048576" | bc -l)

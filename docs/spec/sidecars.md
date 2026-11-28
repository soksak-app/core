# Sidecars

[한국어](sidecars.ko.md)

A sidecar is a native process that holds functionality for one domain, such as shell sessions. Plugins use it through the native host; the host relays messages and does not interpret their bodies. One sidecar implementation serves both Wails and Tauri.

The approved persistent service contract is defined by [persistent services](persistent-services.md). Its process ownership, transport, close, and recovery rules apply to every sidecar that declares `transport: "persistent"`. Other stdio sidecar domains retain their own lifecycle. [Features](../features.md) records implementation and application verification separately.

## Declaration and startup

A sidecar is a program in its own repository with a `package.json` and a `sidecar.json` file ([repositories](plugins.md#repositories)). The `name` of its `package.json` identifies the sidecar, for example `@soksak/sidecar-shell`. [`validateSidecar`](../../packages/plugin-api/index.js) checks the file:

| Field | Meaning |
| --- | --- |
| `executable` | Path of the built executable inside the sidecar |
| `displayName` | Required process display name in the form `soksak://sidecar/<id>`, where `<id>` is one lowercase identifier component. The sidecar applies this value, embedded from its own versioned `sidecar.json` at build time, to its operating-system process identity. It is independent of the dependency name and executable path. The host does not set this value in the child environment. |
| `protocol` | Message format version. The current version is `1` |
| `helpers` | Optional array of helper programs. Each item has `name` (the `name` of the helper's `package.json`) and `executable` (the path inside the helper's folder) |
| `events` | Optional path inside the package of the file with the event catalog of the sidecar ([logging](logging.md#catalog)); the release packs the file |
| `replay` | Optional `{role, executable, inputs}` of a sidecar that produces screens: `role` is the role of its event files (a lowercase word), `executable` is the path inside the sidecar of its replay executable ([replay](replay.md#replay-executable)), and `inputs` maps each kind of replay input (`output`, `write`, `resize`, `selection`, `viewport`, `theme`) to the name of the event that stores it, a name of the layer `sidecar` that starts with `sidecar.` ([replay](replay.md#records)) |
| `processes` | Optional `true` for a sidecar that starts processes for surfaces ([process identity](#process-identity)); the host sends process queries only to such a sidecar. Absent means that the sidecar starts no process for a surface |
| `grant` | no | `true`: the sidecar serves [folder grant](#folder-grant) requests, and it judges their operations by its own rule ([folder grant](#folder-grant)). Absent means that the sidecar serves none. |

A plugin declares the sidecars its page uses, each with a version range, as the `dependencies` of its `plugin.json` ([plugins](plugins.md#pluginjson)). Installation extracts each sidecar's release into the configuration directory.

`sidecar.json` is a manifest of a versioned release, not user data. Installing another sidecar release extracts its versioned package into a different install path and updates the installed declaration to that package. A release that adds a required manifest field updates its package and its dependent plugin version range; installing that release replaces the old manifest. The current reader rejects an older manifest that lacks `displayName` with the manifest path and missing field. It does not infer a name or read both manifest forms. `protocol` remains the wire-message protocol and does not version the manifest.

The installer does not overwrite an existing sidecar version folder. Removing a plugin removes its package folder and prunes sidecar folders no remaining installed plugin declares; reinstalling then extracts the selected release again. This replaces installed package files, not project documents. A plugin may store its own data outside its package folder, so inspect its declared storage contract before removing it to replace a sidecar.

The host resolves sidecars from the installed plugins ([serving installed plugins](installation.md#serving-installed-plugins)):

1. `plugins/installed.json` lists the enabled plugins with their recorded folders and each sidecar with its recorded folder.
2. The `plugin.json` in each plugin folder lists its sidecars.
3. The `sidecar.json` in each sidecar folder gives the `executable` path, `protocol`, and required `displayName` of the sidecar.

The host declares the sidecars again after each plugin operation ([applying a change](installation.md#applying-a-change)), which replaces a sidecar whose folder changed. The host runs the `executable` inside that folder. An installed sidecar is refused when its `sidecar.json` is missing or does not parse, `installed.json` records no version of it, its `protocol` is not `1`, its `displayName` is missing or not `soksak://sidecar/` followed by one lowercase identifier, its `transport` is neither absent nor `persistent`, its `executable` is not a path inside the sidecar, or its persistent `executable` has the basename of a persistent sidecar declared before it. A refused sidecar is not declared: when the host declares the sidecars it records `sidecar <name>: <error>` at the place `sidecar declaration` of the application log, and a request for that sidecar fails with `sidecar <name>: <error>`, where `<error>` starts with the path of the file that it concerns. The host declares the other sidecars and starts, so one installed sidecar does not stop the application; no reader converts an earlier form of `sidecar.json`. A persistent sidecar of a host without a configuration directory is an error of the host, and the declaration fails. When the host starts and `installed.json` or the `plugin.json` of an enabled plugin cannot be read or checked, the host records `installed plugins: <error>` at the place `installed plugins`, declares no sidecar and starts; `/installed-plugins.json` carries the same error, which the page shows ([serving installed plugins](installation.md#serving-installed-plugins)). It starts a sidecar when a page first sends to it. A request for a sidecar that no plugin declares fails with `sidecar <name> is not declared by any plugin`; a request after the host stops its sidecars also fails.

The host starts a sidecar that uses standard input and output as the leader of a new process group, so the processes that the sidecar starts belong to that group unless they leave it. The end of a sidecar is the exit of its process, which the host learns from the operating system (its wait for the child process), not the end of its outputs: a process that the sidecar started and that inherited its standard output or standard error keeps those pipes open after the sidecar ended. When the sidecar process exits, the host ends the process group of the sidecar with the force-kill signal, reads what the standard output and the standard error of the sidecar hold at that moment, and ends both reads, so a process that keeps a pipe open, also one that left the group, neither holds the end of the sidecar nor writes to the host later. The host reads the exit without reaping the sidecar process, ends the group, and reaps the process after that end: until the reap the pid of the leader names its group and no other process, and after the end of the group the host sends the group no other signal. A group signal is delivered to each process of the group that is neither a zombie nor exiting, and the system refuses it with EPERM when it is delivered to none, also after the leader was reaped; so the host takes EPERM as the end of the group when no process of the group runs, by the process table of the system, and reports EPERM while a process of the group runs as an error that names those processes (`operation not permitted; running: pid <pid>, ...`). A stop closes the standard input of each sidecar that it stops and sends the terminate signal (SIGTERM) to the process group of the sidecar. A sidecar must take either as its stop and end after its last writes; a sidecar that handles the terminate signal ends after the writes that it has begun. A line that the host has not written to the standard input of a sidecar when the terminate signal of the stop ends the process is not written: the host writes `sidecar <name>: the stop ended the process before a line was written` at level `info` and no error line for it. No time limit ends the stop of a sidecar: its end is the exit of its process. Until that exit the host reads the standard output and the standard error of the sidecar, so the sidecar's writes on its way out neither block nor fail. The stop that the quit of the application runs ends with the exit of each process that it stops and the end of the connection of each persistent service, and the host writes `sidecar <name>: the quit waits for the exit of process <pid>` at level `info` for each process; the application exits after that end, and a second quit request force-kills what remains ([process lifecycle](hosts.md#process-lifecycle)). Any other stop, such as the declaration after a plugin operation that removes or replaces a sidecar, returns at once: a process that has not exited stays stopping, and at its exit the host reaps it and writes its exit by the rule below. A stopping process belongs to its process and not to the name of its sidecar: a start of the same sidecar waits for no stopping process of it, and the new process shares neither the outputs, the surfaces nor the exit record of a stopping one. The stop first refuses each image present of its sidecars that waits for the main thread, and each later one, with `the host is stopping its sidecars`: a read thread that presents an image waits for the main thread, and the exit of each host runs the stop on the main thread, so no read thread waits for the thread that waits for the end of that read thread's sidecar. A sidecar that ends during the stop with an exit status other than 0 or by a signal other than the terminate signal of the stop is written to the log as `sidecar <name>: exited while stopping: <exit>`; the host writes no such line for a process that it killed or whose output it stopped reading after a [failure](#failure). `<exit>` is `exit status <code>` or `signal <number>` on both hosts. The stop waits for no start: the host marks its sidecars stopped, ends each wait of a start for the endpoint line or the hello answer of a persistent service, and stops the processes that run; a start that ends after that registers nothing and stops the process that it started by these rules on its own thread, and a request that waited for that start fails as a request after the stop does.

Only a package that has a `sidecar.json` is a sidecar the host runs. Other packages of a sidecar repository are libraries and helper executables that its sidecars share.

## Messages

Each message is one JSON object on one line. A sidecar message on standard output ends with a newline and has at most 67108864 bytes (64 MiB) before the newline; both hosts use this limit. The limit holds a multi-megabyte message, such as a database schema snapshot, with more than ten times headroom, and it bounds the memory that the host holds for one message. The host enforces the limit while it reads: it does not buffer more than the limit and the newline of one message.

| Direction | Message |
| --- | --- |
| Host → sidecar | `{"surface": id, "root": path, "cids": [id, …], "body": value}` for a page request. `cids` is present only when the request continues inputs, and it lists their correlation identifiers (see [logging](logging.md#event)); a sidecar that records the request copies them into its events. `root` is the project directory of the owning window when the host first sends for the surface; later requests for the surface keep that root after the window changes project, because a sidecar may identify a session by root and surface A page request with a folder grant is not a session: it carries the granted folder as its `root`, and the root of the surface stays as it was ([folder grant](#folder-grant)). |
| Host → sidecar | `{"surface": id, "root": path, "closed": true}` when the logical surface leaves every project layout outside persistent `retain` reconciliation, or its window closes, with the surface's root, to each sidecar process that received a request for the surface; a sidecar that never received it gets no notice. Removing only the native view while a project layout retains the surface closes stdio sessions but leaves persistent sessions open |
| Sidecar → host | `{"surface": id, "cids": [id, …], "body": value}`. `cids` is optional and lists the correlation identifiers of the requests that the message answers; a body that is an object with the member `error` states a failed request. The host stores such a message as the event `host.sidecar.reply` ([result form](logging.md#result-form)) |
| Sidecar → host | `{"surface": id, "closed": true}` once the sidecar has released the resources of a closed surface, such as its sessions, processes and watches, or `{"surface": id, "closed": true, "error": text}` when it could not release them |
| Host → sidecar | `{"process": pid, "request": n}`, a process query ([process identity](#process-identity)), sent only to a sidecar that declares `processes`; `request` is a positive integer that the host does not repeat for that process of the sidecar |
| Sidecar → host | `{"process": pid, "request": n, "surface": id, "started": ms}` when the sidecar started the process `pid` for the surface `id`, with `started` the start time of that process in milliseconds since the Unix epoch as the sidecar read it from the process table when it started the process, or `{"process": pid, "request": n, "surface": null}` otherwise |

The host records the window that first sends for a surface and delivers each sidecar message only to that window, as the `sidecar-message` event `{sidecar, surface, cids, body}`, where `sidecar` is the `name` of the sidecar's `package.json` and `cids` is present when the line of the message names it. A request from another window for the same surface fails. When the application exits, the host closes each sidecar's standard input and waits for the process to end.

The host decodes each message line of a sidecar once into its members, the body of a message once into its members, and the member `image` of the body once into its members, and it dispatches the line by these members: a reply of a persistent service, an answer to `closed`, a detached image, an image request, an image frame or a message for the owning window. Reading one member value from them is part of that dispatch. Both hosts count these decodes, so a message without the member `image` costs two decodes and a message with it three.

The host remembers, for each sidecar process, every surface it has sent a request to, until the process ends. A message for such a surface that no longer has an owning window is discarded: the sidecar sent it after the host removed the surface and sent `closed`, before its answer to `closed`. A later request for the same surface may be sent before that answer; the host routes standard-output messages by the surface’s current owner, including a line already buffered before the close answer. The wire identifies the surface and optional request `cids`, not a separate session generation. A line without a line feed at the end of the output of a sidecar, which a process that ended while it wrote leaves, is not a message: the output ends there as the connection does, and the host records the size of the line. A discarded transfer image from a running sidecar is answered `closed` ([image consumption](native-surfaces.md#image-regions)). When the host is stopping a standard-input-and-output sidecar, a transfer image received after stop begins is canceled without a reply. The host records the cancellation and waits for the sidecar process to end; process exit releases the sidecar's transfer-image resources. A persistent service remains connected through `close-owner` and receives `closed` answers for discarded transfer images before the host sends `shutdown` and closes the transport.

Persistent layout reconciliation closes omitted sessions through `retain` and awaits `retained` ([persistent services](persistent-services.md#closing-and-recovery)); it does not require per-surface `closed` envelopes. `host.sidecars.closing` tracks only sent per-surface `closed` envelopes awaiting answers.

A sidecar answers every `closed` it receives. A surface that sends again after its close and is closed again before the answer has one pending close per `closed` sent, and each answer settles one of them. From sending `closed` until the answer, the host lists the surface in the application status `host.sidecars` as `{closing: [{sidecar, surface}]}`, sorted by sidecar and surface, and notifies the connections that watch it when the list changes. An answer with `error` is written to the host log as `sidecar <name>: close <surface>: <error>`; the surface has no owning window that could receive it. When a sidecar process ends or a persistent connection is lost, the host removes that sidecar's surfaces from the list, because their sessions ended with the process or the service completes the recorded close on its own. When the host stops its sidecars, it removes the surfaces of the standard input and output sidecars from the list, because those processes end. Such a sidecar still answers those closes on its way out; the host accepts each answer, writes an answer with `error` to its log as above, and does not treat it as a failure. A persistent service answers the closes that the host sent before the stop ahead of its close-owner reply, so the host keeps those surfaces until each answer arrives or the connection ends, and such an answer is not a failure. A message for a surface that the host never sent to that process is a [failure](#failure). The persistent transport keeps sessions across application processes, so a service may send for a surface that this application process has not sent to yet; it discards a message for a surface without an owning window.

The operation selector in a sidecar request body is an existing transport detail. A plugin manifest does not copy that wire spelling: it declares the readable `background.operation` name, and the workbench sends the corresponding sidecar request at one transport boundary. Missing operations and sidecar errors are failures; they are not replaced or discarded.

The host enqueues each immutable `host.sidecars` value while serializing its state mutation, so a fast answer cannot erase the pending-close transition or reverse notification order. A status read observes closing and outdated services from one state and declaration snapshot. The notification consumer only enqueues the supplied value; it does not read sidecar state or acquire the window registry. Window UI invalidation runs outside the sidecar state lock. Capturing a value under the lock but publishing it afterward does not preserve mutation order, and rereading state in a deferred UI task does not preserve transient values. Declaration replacement and its version-change publication are serialized by the same state lock. A rejected declaration leaves the value unchanged; a declaration with the same visible status sends no change. A stale connection ending cannot remove or announce the current connection. Version-only changes and outdated removal on current connection loss are published independently of pending closes. Stop publishes after removing the running entries. Authoritative retain publishes changed owned-session counts after removing omitted ordinary owners; plugin and state sessions keep their explicit lifecycles. Reusing a surface ID whose owner was removed publishes the restored count even when the process remembers that ID. Repeated operations with no visible status change publish nothing.

A sidecar declares its message form in `sidecar.json` as `message: {form, operationField}`: `form` is `json-object`, and `operationField` names the string field of a request body that selects the operation. A `sidecar.json` with `hostReadOperations` is refused with `<path of sidecar.json>: hostReadOperations is removed`, and the installed document carries only the `message` of each sidecar dependency. `@soksak/plugin-api` checks these declarations (`validateSidecar`).

## Processes of a surface

A process that a sidecar starts for a surface, such as the shell of a session of a tab, carries `SOKSAK_CONFIG_DIR` in its environment, so that `sok` and agents started inside it connect to that application ([the window of an agent](cli.md#the-window-of-an-agent)): the configuration directory of the application that sent the request for the surface, for a sidecar on standard input and output the value of `SOKSAK_CONFIG_DIR` in its own environment, which the host sets when it starts the sidecar, and for a persistent service the `client` of the connection that sent the request ([service transport](persistent-services.md#service-transport)). Every sidecar that starts processes for surfaces sets it, replacing a value that its own environment holds. A process that a session keeps across a reconnection keeps the value of its start. Each sidecar tests this obligation in its own repository with a process that it starts for a surface.

The surface of a process is not a variable of its environment. An environment is copied to every descendant and kept by a descendant that leaves the process tree of the surface, such as a background server that detaches and later runs commands for processes of other surfaces, so a value in it names the surface where the copy was made and not the surface of the process that reads it. The surface of a process comes from its chain of parent processes ([process identity](#process-identity)).

### Process identity

The surface of a process is the surface for which a sidecar started the nearest ancestor of that process whose parent is the sidecar. The endpoint method `agent.surface` ([methods](exposure.md#methods)) answers it for the process of the connection:

1. The host reads the process of the connection from the socket (`getsockopt` with `SOL_LOCAL` and `LOCAL_PEERPID` on macOS), not from a value that the caller sends.
2. It walks the parent processes of that process, starting with the process itself, reading the parent and the start time of each from the process table (`sysctl` `kern.proc.pid`, which describes processes of other users, such as a `sudo` ancestor, which `proc_pidinfo` refuses). The walk stops at the first process A whose parent is the process of a running sidecar of the host: a sidecar on standard input and output that the host started, or the persistent service of its connection.
3. When that sidecar declares `processes`, the host sends it the process query for A. A sidecar records each process that it starts for a surface, with its start time, before it answers a process query that could name that process, and removes it when it reaps the process; it answers a process query without waiting for page requests. Because A is a live child of the sidecar, the answer names the process that the sidecar started and not an earlier process with the same id.
4. The host reads the parent and the start time of every process from the process of the connection to A again. The answer is accepted when they are unchanged and the `started` of the answer equals the start time of A; the host then answers `{surface}`.

The request fails with error 1014 and one of these texts, which `sok` reports with the process of the request:

| Case | Text |
| --- | --- |
| No process of the chain has a running sidecar of the host as its parent, as for a process of a background server that detached from the surface, a process that a terminal multiplexer server or `nohup` reparented, or a process of another application | `process <pid> is not a process of a surface: no parent process of it is a running sidecar of the application that started it for a surface` |
| The sidecar parent declares no `processes` | `process <pid> is a process of sidecar <name>, which declares no processes of surfaces` |
| The answer is `surface` `null`, as for a helper of the sidecar | `process <pid> is not a process of a surface: sidecar <name> did not start process <A> for a surface` |
| A parent or a start time changed during the check, or `started` differs | `process <pid> changed while its surface was checked` |

The wait for the answer ends on the answer or on the failure of the sidecar ([failure](#failure)), as every request to a sidecar does. Process identity is darwin code of the hosts (`platform/darwin`); the Windows host answers `not implemented on windows`.

#### Review

Four review rounds judged the objections to this decision with evidence.

- The defect: an agent that runs its shell commands in a shared background server, which detaches from the terminal that first started it and keeps the environment of that terminal, ran `sok message send` from another tab; `sok` took the surface and the configuration directory of the first terminal from that environment, replaced itself with the `sok` of another application and sent under the first surface. The server documents that its clients use the environment that it inherited at its start and that it provides no environment per client; it puts a thread identifier into the environment of each command, and no declared interface maps that identifier to the client process. Its internal log database stores rows with a thread identifier and a process identifier, but only warning paths of the client write them, and none of 37 threads measured on one machine had a row of a client process, so it is not an interface. The standard way for such an agent is to run without the shared server, so its commands descend from the shell of the tab, and the refusal text of `sok` names that way.
- Accepted: the identity comes from the chain alone, and `SOKSAK_SURFACE` is removed, because a second value is either equal to the chain (redundant) or different (stale); the sidecar answers for the process that it started, instead of the host reading the start environment of another process, which is process memory, refused for some processes and open to change by the process; a query instead of a report, because a report travels on another channel than the request of `sok` and can arrive after it; the answer has its own line form, because a line with a null surface fails a sidecar; the start time in the answer and the second read of the chain, because a pid can be reused between the walk and the answer or after a reap that the sidecar did not observe; the record before an answer and the answer without waiting for page requests, for a sidecar with several threads; `processes` in `sidecar.json`, because a sidecar that does not know the query would fail on it; `agent.surface` answers the surface alone and the window stays with `surface.window`; the replacement of `sok` by the `sok` of the application of `SOKSAK_CONFIG_DIR` keeps its place, and the replacing `sok` asks `agent.surface` first, because a check before the replacement would ask with the `sok` that the replacement exists to avoid; the cases that a terminal multiplexer or `nohup` reparents are named in the refusal text.
- Rejected: a time limit on the wait for the answer, because the wait ends on the answer or on the failure of the sidecar as every request to a sidecar does and a timer would judge it; a check of the chain again at each request of a long-lived `sok mcp` that keeps an earlier answer, because each request asks again and a process whose chain no longer leads to its sidecar no longer belongs to the surface; endpoint cases of `sok` that move to window checks, because the cases are the shared contract cases that the hosts run against their real implementation, and the walk itself is tested in the hosts with real processes.

The host starts every sidecar, on standard input and output or persistent, with `SOKSAK_CONFIG_DIR` set to its configuration directory, whatever the environment of the login shell held. A host created without a configuration directory, which has no folder `logs` either ([log](#log)), starts its sidecars without `SOKSAK_CONFIG_DIR`. The host builds the environment of every sidecar from the `environment` of the login shell that it read ([agents in the application](cli.md#agents-in-the-application)) without `PWD`, `OLDPWD`, `SHLVL` and `_`, which a shell sets for each process it starts, and not from its own environment, so no variable of the process that started the application, such as the session variables of an agent, is passed to a sidecar or a process of a surface, and a sidecar has the same environment whatever started the application. The host also starts every sidecar with the folder of its executable, where the application bundle holds `sok` ([command line](cli.md)), as the first entry of `PATH`, followed by the entries of its own `PATH` without that folder, so every process that a sidecar starts, and an agent inside it, runs the `sok` of that application without a path entry; no plugin or sidecar sets it. At its start, when it creates the channel of its installed sidecars, the host records that folder as one event `host.sidecar.path` with `folder`, the folder that it puts first on `PATH`, and `sok`, the `sok` of the application bundle in that folder; the event is of the class `lifecycle` at the level `info`, so the log holds it when the policy stores that level ([policy](logging.md#policy)). A session started before an update of the application keeps the `PATH` of its start until the service is replaced. The host tests the environment of the fixture sidecar (`docs/spec/cases/sidecars/fixture.sh`).

## Failure

A sidecar that uses standard input and output fails when:

- it sends a line longer than the message limit;
- it sends a line that is not a JSON object with a string `surface` and either a `body` or `closed` true, and is not an answer to a process query (a line with the member `process`);
- it sends an answer to a process query that the host did not send to it, or that names another process than the query;
- it answers `closed` for a surface that the host is not closing and whose close a stop did not remove from the list;
- it sends a message for a surface that the host never sent to that process;
- reading its standard output fails;
- its process exits or its standard output ends while the host is not stopping its sidecars.

The protocol state after a failure is undefined, so the host reads no further messages from that process. The host removes the process from its running sidecars, sends the force-kill signal to its process group, and waits for the exit of the process. It then writes the failure to its log and delivers the `sidecar-failure` event `{sidecar, surface, reason}` to the owning window of each surface that sent a request to that process and still has an owner. `reason` is text that names the cause: `message exceeds 67108864 bytes`, `invalid message: <parser error>`, `unknown surface <surface>`, `unexpected close answer for <surface>`, `read: <error>`, or `output closed: <exit>`, where `<exit>` has the form of the stop rules in [declaration and startup](#declaration-and-startup). A request that the failed process did not answer gets no reply; the page observes the failure instead.

A request of a page for a surface without a session, in a window that shows no project, is refused, because a session has the root of its project. A page outlives the close of its project for a moment, and this is that moment. A send of the host, such as an image detach, is still delivered to the service and starts no session.

A send after a failure follows the start rule: the next request to that sidecar starts a new process, unless the restart limit below stops it. The new process has none of the sessions of the failed process, so a page that keeps a session opens it again. Each surface keeps its owning window and its first root.

The restart limit applies to a sidecar of either transport: the failures of a standard input and output sidecar are the ones above, and the failures of a persistent service are the ones that [persistent services](persistent-services.md#service-transport) names. The host counts the failures of the sidecar by the time of each failure, which is taken when its failure event arrives; no timer runs. A failure more than 300 seconds before a new failure is not counted (a sliding window). When the fourth failure is counted, the host writes `error: sidecar <name>: restart limit: 4 failures within 300 s` to its log, writes the event `host.sidecar.restart-limit` `{sidecar}` at level `error`, and stops the restarts of that sidecar. While the sidecar is stopped, a request from any surface, whether the surface sent to the failed process or was opened later, does not start a process. The host writes `error: sidecar <name>: restart limit: request for <surface> refused`, delivers `sidecar-failure` `{sidecar, surface, reason: "restart limit"}` to the owning window of the surface, and the send fails with `sidecar <name>: restart limit`. The `sidecar-failure` delivery of a refused send is the report of the standard input and output transport; a persistent service reports the refused send through its connection notice, as [persistent services](persistent-services.md#service-transport) names.

Only the person's open of a surface or the person's enable of a plugin clears the stop. When the host creates a surface of a plugin whose `plugin.json` lists the sidecar in `dependencies`, or the person enables such a plugin, the host clears the failure record of that sidecar, writes the event `host.trace.sidecar.restart-reset` at level `debug` with `{sidecar, surface}` for the surface or `{sidecar, plugin}` for the enable, and the next request starts the process. A request from a surface that is already open does not clear the stop, and the creation of a surface of a plugin that does not list the sidecar does not clear it. These two actions are the clear triggers of a sidecar stop.

While the host stops its sidecars, the end of output is not a failure. Any other failure during a stop is written to the host log as `sidecar <name>: failed: <reason>`, and the host sends no failure event, because a send after the stop fails and a page cannot open its session again; the stop rules in [declaration and startup](#declaration-and-startup) then end the process. When the host stops reading a sidecar's output after a failure, during a stop or not, it closes its end of the pipe, so the sidecar's later writes fail instead of blocking. These failure rules, except the restart limit, apply to the standard input and output transport; the persistent transport reports connection loss as [persistent services](persistent-services.md) defines.

## Log

A sidecar writes a line of its standard error as a text record `<time> <level> <layer> <where>: <text>` ([diagnostics](diagnostics.md#forms)) with the layer `sidecar` and its own name as `<where>`. A sidecar that the host starts with standard input and output may write any text: the host reads each line of its standard error and writes it as a record of level `info`. The host writes the last of those records before the exit record of the sidecar, so a stop of the sidecar ends after it. A persistent service opens no pipe to the host, so it writes the form itself, and its file `logs/<executable-name>.log` holds only records of that form.

The host starts every sidecar with the argument `--log-dir <config-dir>/logs`, the folder of its event files, whether the sidecar uses standard input and output or is a persistent service (which also receives `--service-dir`). A sidecar that adopts the [event contract](logging.md#files) writes its event file `<role>-<boot>.jsonl` in that folder; a sidecar started without the argument writes no event file. A host created without a configuration directory has no such folder and passes no argument.

## Folder grant

A plugin page reads a folder outside its project through a sidecar only when the plugin declares a folder grant. Without a grant, the `root` of a page request is the project of the window, as before.

### Declarations

`plugin.json` declares `grants` ([plugin.json](plugins.md#pluginjson)): `[ {"sidecar": "<package>", "setting": "<key>"} ]`.

- `sidecar` names one package of the plugin's `dependencies`, and that sidecar declares `grant: true` in its `sidecar.json`.
- `setting` names a setting of the plugin with the component `Folder` and the scope `global`, so that no project scope changes the folder of a granted root ([settings](settings.md)).
- A `sidecar` that is not a dependency, a `sidecar` whose `sidecar.json` does not declare `grant: true`, a `setting` that is not a global `Folder` setting, a repeated pair of `sidecar` and `setting`, and a `grants` value that is not an array of objects (`null` included) are refused when the manifest is read. The refusal is the grant's, not the plugin's: each grant request of the plugin fails with the refusal text, and its other requests are unchanged. The refusal texts are in the [refusals](#refusals) table.

`sidecar.json` declares `grant` ([declaration](#declaration-and-startup)): `true` for a sidecar that serves folder grant requests. Absent means that the sidecar serves none. The host reads the `sidecar.json` of each installed sidecar that a grant names when the manifest is read, and refuses the grant when it does not declare `grant: true`. The host holds no operation name of any sidecar, so the operations of a grant request are judged by the sidecar itself, as stated below.

### Requests

A page request names one grant by its `setting` key. For that request the host:

1. reads the value of the setting in global scope at that request, so a changed value applies to the next request;
2. refuses the request when a refusal below applies;
3. sends `{"surface": id, "root": folder, "grant": true, "body": …}` to the sidecar, where `folder` is the real path of the value and `body` is the body of the page request.

Only a sidecar that declares `grant: true` receives the `grant` member. Every other sidecar receives the messages of [messages](#messages) unchanged, so protocol version 1 is unchanged for them.

A grant request is not a session. Its `root` is the granted folder, the root of the surface stays the project at its first send ([messages](#messages)), the sidecar must not create or change a session for the request, and the host sends no `closed` message for it. The sidecar resolves every path against the `root` of the request, as it does for a project request.

A grant request holds no watch, snapshot, selection or other state, so a folder removed between two requests fails the next request only.

The granted folder is the value that the person stored in the global setting, and the grant is the person's explicit choice of it: the plugin names the setting, and it cannot name a folder of its own. The grant reads the stored value only. A setting that stores no value, so that the settings page shows its default without storing it, refuses the grant with `folder is not set`.

A grant request also fails when the surface belongs to another window, as every sidecar request does ([messages](#messages)): the owner of the surface is checked before the request is sent.

### Sidecar rule for grant requests

A sidecar with `grant: true` replies to a grant request only with the operations `list`, `read`, `readBytes` and `git`. The `git` operation is `git status` run with `--no-optional-locks`, so it leaves `.git/index` unchanged. It refuses, with the text `grant request refuses operation <operation>`, every other operation: an operation that writes, creates, watches, keeps a snapshot, or keeps a selection or an expansion. The refusal is raised by the dispatch of the sidecar, and it fails the request with that text.

### Refusals

| Refusal | Raised by | Text |
| --- | --- | --- |
| the `grant` setting key is not in `grants` of the plugin for the sidecar that the request names | host, before the send | `plugin <id> grant <key>: not declared` |
| `grants` is not an array, or one of its items is not an object (`null` included) | host, when the manifest is read | `plugin <id>: grants must be an array`, `plugin <id>: grant must be an object` |
| a grant has a field other than `sidecar` and `setting` | host, when the manifest is read | `plugin <id> grant: unknown field <field>` |
| the `sidecar` or the `setting` of a grant is not a string | host, when the manifest is read | `plugin <id>: grant sidecar is not a name`, `plugin <id>: grant setting is not a name` |
| the `sidecar` of a grant is not a dependency of the plugin | host, when the manifest is read | `plugin <id>: grant sidecar <name> is not a dependency` |
| the `setting` of a grant is not a global `Folder` setting of the plugin | host, when the manifest is read | `plugin <id>: grant setting <key> is not a global folder setting` |
| a grant repeats a pair of `sidecar` and `setting` | host, when the manifest is read | `plugin <id>: grant <sidecar> <key> is repeated` |
| a `plugin.json` that is valid JSON but whose members do not decode into the manifest form of grants (a member of the wrong type) | host, when the manifest is read | `<file>: plugin.json does not parse: <decoder error>` |
| the installed sidecar of a grant has no installed version | host, when the manifest is read | `plugin <id>: grant sidecar <name> has no installed version` |
| the `sidecar.json` of the installed sidecar of a grant cannot be read or parsed | host, when the manifest is read | `plugin <id>: grant sidecar <name> declaration is not readable` |
| the sidecar of the grant does not declare `grant: true` in its `sidecar.json` | host, when the manifest is read; a send checks it again | `sidecar <name>: does not serve folder grant requests` |
| the setting is unset or empty | host | `plugin <id> grant <key>: folder is not set` |
| the value is not an absolute path or a path that starts with `~/` (`~user/` included) | host | `plugin <id> grant <key>: <value> is not an absolute path` |
| the value is not a string | host | `plugin <id> grant <key>: <type> is not an absolute path`, where `<type>` is the JSON type name `number`, `boolean`, `array` or `object` |
| the home folder is unknown, which the grant check needs for every value | host | `plugin <id> grant <key>: the home folder is unknown` |
| the value is longer than 2048 characters ([settings](settings.md)) | host | `plugin <id> grant <key>: folder value is longer than 2048 characters` |
| the folder is missing or is not a directory | host | `plugin <id> grant <key>: <path> is not a directory` |
| the folder cannot be read for a reason other than its absence, such as a permission error | host | `plugin <id> grant <key>: <path> cannot be read: <error text>` |
| the real path of the folder is the filesystem root or the home folder, or it is the configuration directory or lies inside it (the plugin data folders lie inside it); a folder inside the home folder is grantable | host | `plugin <id> grant <key>: <path> is not grantable` |
| the real path of the folder is not valid UTF-8 | host | `plugin <id> grant <key>: the real path is not UTF-8` |
| the surface of the request has no committed project | host, for a request from a view | `mounted surface <surface> has no committed project` |
| the view source of the request is not current: its surface has no view at the generation of the request, because the surface is closed or the generation is retired | host, for a request from a view | `view source <surface> generation <generation> is retired` |
| the request comes from a view whose source generation is not the generation of the request | host, for a request from a view | `mounted surface <surface> requires viewSidecarSend with its original source generation` |
| a `sidecarSend` comes from a view webview, which sends only through `viewSidecarSend` | host, for a request from a view | `view sidecar sends require their original source generation` |
| the `source` of the request is empty | host, for a request from a view | `viewSidecarSend requires a non-empty source` |
| the `surface` of the request is empty | host, for a request from a view | `viewSidecarSend requires a non-empty surface` |
| the `sidecar` of the request is empty | host, for a request from a view | `viewSidecarSend requires a non-empty sidecar` |
| the `generation` of the request is 0 | host, for a request from a view | `viewSidecarSend source generation must be positive` |
| the `generation` of the request is above the JavaScript safe integer limit | host, for a request from a view | `viewSidecarSend source generation exceeds the JavaScript safe integer limit` |
| the `surface` of the request differs from its `source` | host, for a request from a view | `surface <source> cannot send to sidecar surface <surface>` |
| the `grant` of the request is an empty name | host, for a request from a view | `viewSidecarSend grant must be a non-empty name` |
| the operation writes, creates, watches, or keeps state | sidecar, for a grant request | `grant request refuses operation <operation>` |
| the file of a `readBytes` or `writeBytes` request is larger than 32 MiB | sidecar | `file is <size> bytes, above the 33554432-byte limit: <path>` |
| a path leaves the folder, through `..` or a symlink whose target lies outside it | sidecar | `path "<path>" leaves the root` |
| a folder with more than 10000 direct entries, for every `list` request | sidecar | `list has more than 10000 entries` |

Every refusal fails the request with its text, which is shown through the error display path ([logging](logging.md#event)).

### Sidecar contract for grant operations

- `list` returns the direct children of the folder, not descendants. A folder with more than 10000 direct entries fails every `list` request, not only a grant request, because the sidecar cannot tell the two apart.
- A symbolic link is followed only when its target lies inside the `root`. Otherwise `list` reports the link's own information, not its target's.
- `readBytes` replies with at most 32 MiB of file content, the limit that the sidecar already enforces for `readBytes` and `writeBytes`; its base64 is about 43 MiB, under the line limit of 64 MiB ([messages](#messages)).
- A read operation of a grant request writes nothing.

### Scope

This grant covers reads of one folder that the user set. Writes outside the project, watches and any operation not listed above need a later decision.

### Review record

Two adversarial reviews judged the first proposal. Each objection below was checked against the cited file and line before its answer.

- Per-request `root` contradicts the root rule (accepted): a grant request is sessionless, and the surface root is unchanged.
- The refusal cited for a path leaving the root was not in `sidecars.md` (accepted): the refusal is in the sidecar `resolve` and is listed with its raiser.
- Scope could disagree with the root (accepted): grant settings are global only.
- The grant member on the wire could break protocol 1 (accepted in part): the member is sent only to a sidecar that declares `grant: true`, so the other sidecars see no change.
- `list` followed symbolic links outside the root (accepted): the contract above follows a link only inside the root.
- Removing a folder mid-session (accepted): no state is held, so the next request is refused.
- Refusals did not name their raisers (accepted): the table above names each raiser.
- Operations outside the grant were unaddressed (accepted): the sidecar refuses operations that write, create, watch, or keep state.
- The operation names were a vocabulary that the host would hardcode (accepted): the host holds no operation name; the sidecar judges its operations.
- `readBytes` could exceed the 64 MiB line limit (accepted): the sidecar already caps the file at 32 MiB, whose base64 fits the line. The first proposal stated a 16 MiB limit, which no code enforces; this section corrects it.
- Account folders and the home or root folder could be granted (accepted): the refusal of configuration, data and root folders.
- `grants` needed a row and a sidecar binding (accepted): each grant names a dependency sidecar that declares `grant: true`.
- `list` was unbounded (accepted): 10000 direct entries, for every `list` request.
- Protocol 1 was asserted, not shown (accepted): the `grant` member goes only to a grant-declaring sidecar, and the other sidecars see no change.
- Reviews found no objection to the `..` check, the in-root symlink check, or the per-request existence check of the files sidecar.

## Page interface

`page.sidecar(name)` takes a sidecar and returns `send(surface, body, cids)`, `on(surface, fn)`, and `onFailure(surface, fn)`; `cids` are the correlation identifiers of the inputs that the request continues, which the host call `sidecarSend` passes to the request line ([logging](logging.md#correlation-identifier)). `on` calls `fn(body, cids)` for each `sidecar-message` event of that sidecar and surface, with an empty `cids` when the event names none, and `onFailure` calls `fn(reason)` for each `sidecar-failure` event of that sidecar and surface. Both return a promise that resolves after the subscription is registered; a page subscribes before its first request. In the application document, the first `on` of a sidecar and surface registers the main page with the host call `sidecarListen` and resolves after the host applied it, and the host sends `sidecar-message` only for the pairs that the main page listens to ([sidecar routes](native-surfaces.md#view-surfaces)). Sends of one sidecar are delivered to the host in call order, and a send that fails rejects its caller, does not stop the sends after it, and is written to the application log as `error workbench sidecar <name>: send failed: <reason>`, by `page.report({level, where, text})` for a document of a surface and by the host call `report` for the main page, the call by which a document of a surface writes a record of the page layer (the host call `report` of the main page does the same).

In the application document, the workbench installs one `sidecar-failure` listener before it sends the first sidecar request. It calls the failure handlers that views and background sessions registered through the workbench for that sidecar and surface. When no handler is registered, the workbench reports the failure as a page error: it dispatches an `error` event to the window, which writes the failure to the application log and shows it in the application error alert.

## Image envelope

A sidecar that supplies images to a [region](native-surfaces.md#image-regions) sends an image envelope to the host:

```json
{
  "surface": "surface-id",
  "body": {
    "image": {
      "name": "region-name",
      "generation": 2,
      "raster": 7,
      "token": {
        "kind": "iosurface-global",
        "id": 12345,
        "nonce": "base64-encoded-16-bytes"
      },
      "width": 800,
      "height": 600,
      "scale": 1.0,
      "format": "bgra8",
      "sequence": 1
    }
  }
}
```

The host validates the envelope and returns a response without an `op` field:

| Condition | Response | Meaning |
| --- | --- | --- |
| Region not declared, generation ended, or sender not authorized | `{"image": {"error": "notAttached", "name": "...", "generation": ..., "raster": ..., "sequence": ...}}` | Region does not exist in the current declared composition, or belongs to a different generation or sidecar |
| Format or token kind not supported, or nonce invalid | `{"image": {"error": "unsupported", "name": "...", "generation": ..., "raster": ..., "sequence": ...}}` | Format must be `bgra8` and token kind must be `iosurface-global`; nonce must be exactly 16 bytes when base64-decoded |
| IOSurface not found or access denied | `{"image": {"error": "notFound", "name": "...", "generation": ..., "raster": ..., "sequence": ...}}` | IOSurface lookup failed or permission denied |
| Declared size does not match the IOSurface's actual size | `{"image": {"error": "size", "name": "...", "generation": ..., "raster": ..., "sequence": ...}}` | Width and height in the envelope must match the actual IOSurface dimensions in pixels |
| Image scale differs from the window's backing scale factor | `{"image": {"error": "scale", "name": "...", "generation": ..., "raster": ..., "sequence": ...}}` | The image must be drawn at the window's current backing scale factor |
| Generation, raster revision, sequence, or expected dimensions are stale | `{"image": {"error": "stale", "name": "...", "generation": ..., "raster": ..., "sequence": ...}}` | The frame cannot replace the current raster |
| Success, `copy` mode | `{"image": {"consumed": {"name": "...", "generation": ..., "raster": ..., "sequence": ...}}}` | The host copied the transfer pixels into immutable host-owned presentation storage |
| Success, `lease` mode | `{"image": {"leased": {"name": "...", "generation": ..., "raster": ..., "sequence": ...}}}` | The host holds the transfer IOSurface and its image layer presents it |

The nonce is a 16-byte value attached to the IOSurface that the host uses to verify the surface's identity when looking it up by global identifier. The generation identifies one page attachment, the raster revision identifies one exact native size and scale, and sequence numbers increase within that pair. The host includes all three in the response.

The host sends the authorized supplier a `configure` body containing the region name, generation, raster revision, exact pixel dimensions, and scale. The supplier must not derive these values from page geometry. The host also sends the supplier the [drawing](native-surfaces.md#image-regions) state of the region as `{"image":{"drawing":{"name":"region-name","generation":2,"drawing":false}}}` at its attachment and at each change; the supplier draws and sends nothing for a region that is not drawing, and the message has no reply. In the `copy` mode the supplier must not modify or reuse a sent transfer surface until `consumed` or an error arrives; the host never binds that mutable transfer surface directly to the presentation layer, and the copy completed before `consumed` is the reuse boundary. In the `lease` mode the host answers `{"image":{"released":{"name","generation","raster","sequence"}}}` when it stops holding a surface that it answered `leased`, and the supplier draws only into a surface that the host does not hold and that `IOSurfaceIsInUse` reports free ([image lease](native-surfaces.md#image-regions)); `released` has no reply.

When the host closes an image region but keeps its sidecar session, it sends `{"image":{"detach":{"request":"opaque-id","name":"region-name","generation":2}}}` to that region's supplier after closing the native region. The supplier replies only after it has removed that generation's render ownership, requested image, and pending configuration. It retains outstanding transfer images until their matching `consumed` or error response, or connection end, under the existing transfer ownership rules. The detach keeps the surface session and its process alive and leaves it headless, so an image-less `open` can continue the same session. The supplier returns one of these results in `image.detached`:

| Condition | Result | State change |
| --- | --- | --- |
| Exact current configured image name and generation | `{ok: true, result: "detached"}` | Removes that image ownership and configuration; retains the session and transfer leases |
| Same generation was already detached and no newer owner exists | `{ok: true, result: "alreadyDetached"}` | None |
| No image, request, or configuration exists for the surface | `{ok: true, result: "alreadyAbsent"}` | None |
| Matching requested image has no configuration yet | `{ok: true, result: "detached"}` | Clears the request and records the detached generation; retains the session |
| Requested image name differs from the current image name | `{ok: false, error: "imageNameMismatch"}` | None |
| Request generation is older than known current or retired generation | `{ok: false, error: "staleGeneration", currentGeneration}` | None |
| Request generation is newer than a configured attachment | `{ok: false, error: "futureGeneration", currentGeneration}` | None |
| Request id was previously used with another surface, image name, or generation | `{ok: false, error: "requestMismatch"}` | None |

Request identifiers must remain unique across application restarts because a persistent supplier can retain its request ledger after its client exits. Every result also echoes the opaque `request`, `name`, and `generation`. A replay of a request id with the same tuple returns its result only while no newer image owner has appeared; reuse with a different tuple is `requestMismatch`. The host associates an acknowledgement with its exact request id, sidecar, surface, image name, and generation; another surface, owner, request, or generation cannot settle it. The host recognizes `image.detached` from its declared path without materializing unrelated JSON members at the root, inside `image`, or inside the acknowledgement object; a deeper unrelated member does not prevent acknowledgement processing or cause the raw acknowledgement to be forwarded as an ordinary message. The host reads each member of an acknowledgement only when it is present and of its declared type, and refuses another acknowledgement while its pending detach keeps waiting, with the error `sidecar <sidecar>: <text>` whose text names the member: `image detach acknowledgement has no object payload` when `image.detached` is not an object, `image detach acknowledgement has no request id` for a `request` that is missing, empty or not a string, and, with the request id, `image detach acknowledgement <request> has no image name`, `... has no valid generation` for a `generation` that is not a positive integer, `... has no boolean result` for an `ok` that is missing or not a boolean, `... has no string result` or `... has no string error` for a present `result` or `error` that is not a string, and `... has no valid current generation` for a refusal whose `currentGeneration` is not a non-negative integer. Page startup does not wait for the detach acknowledgements that a reload causes; the barrier applies to each surface, so one supplier that does not answer holds only the surfaces of its images while every other surface of the window starts at once. The host marks the page not ready, sends each detach, and then builds the [start document](native-host.md#page-start), whose `pendingSurfaces` lists in byte-wise order the surfaces that have a pending detach. Until the last pending detach of a surface ends, the host refuses `imageAttach` of that surface, from the main page and from a view alike, and every sidecar send of a page for that surface with `image detach sidecar <sidecar> surface <surface> image <name> generation <generation> request <request> is pending`; the refusal guards the supplier against a replacement owner, and the page does not depend on it. A reload while a detach of the same sidecar, surface and image name is pending sends no second detach, because no newer generation can have been attached; the host keeps at most one pending detach per image. A pending detach ends at the first of these: its acknowledgement; the end of the supplier connection, which fails the surface with `sidecar-failure` as every sidecar end does; and the end of the surface session when its tab closes. A detach has no limit: a supplier whose connection stays open and that does not answer sends no event, so its detach holds only the surfaces of its images until the end of its connection or the close of their tabs, and the host writes no record while the detach waits. When the last pending detach of a surface ends by its acknowledgement or by the end of the supplier connection, the host sends the window event `image-detach-ended {surface, error}`. `error` is `null` when every detach of the surface succeeded; otherwise it joins with `; `, in byte-wise order of the image names, the failure of each image: `image detach sidecar <sidecar> surface <surface> image <name> generation <generation> request <request> rejected: <reason>`, followed by ` (current generation <n>)` when the supplier reports one, for a refusal, and `image detach sidecar <sidecar> surface <surface> image <name> generation <generation> request <request> ended: the supplier connection ended` for the end of the supplier. The host writes no log record of a failure that the event carries, because the page shows it through its error display, which writes it to the application log. An event that occurs before the page reports ready is sent when it reports ready; a page start discards the events that the previous page did not receive and writes their failures to the application log. The end of the surface session sends no event, because its tab is closed. The page neither places nor mounts a surface of `pendingSurfaces`, nor opens its background session, until its event arrives: while it waits, the tab shows the surface phase `loading`; after an event with `error`, the tab shows the phase `error` with that text and stays unmounted while that page runs; the next page start lists no pending detach for the surface and mounts it. The page ignores an event of a surface that its `pendingSurfaces` did not list. A tab receives a new surface id when it is created: the page draws the random id again while it names a tab of a stored layout, a tab that the page issued before, or a held surface of `pendingSurfaces`, so a pending detach and a persistent session hold only the tab whose surface they name.

## Tests

Each sidecar runs its tests in its own directory. Each host tests its relay, the message limit, and failure delivery in `tests/sidecars_test.*`, whose Go cases that hold only on macOS are in `tests/platform/darwin/system/sidecars_test.go` ([allowed differences](hosts.md#allowed-differences), row H70), and its resolution from staged manifests with the tracked sidecar fixture program, whose replies follow from its control input, and does not start a real sidecar.

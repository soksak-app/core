// The main-thread audit on the C syntax trees that clang makes of its fixtures with the GTK 3 and WebKitGTK 4.1 headers of the
// Linux library (pkg-config package soksak-linux).
import assert from "node:assert/strict";
import test from "node:test";
import { auditMainThreadCalls } from "../../../../check-host-files.mjs";

// The fixtures use the paths of the Linux layer of packages/native, which the audit selects.
const LAYER = "packages/native/src/platform/linux";
const mainThread = [
  "#pragma once",
  "typedef void (*sp_main_thread_task)(void *context);",
  "void hostRunOnWorker(sp_main_thread_task task, void *context);",
  "void hostRunOnMain(sp_main_thread_task task, void *context);",
].join("\n");
const windowHeader = [
  "#pragma once",
  "#include <stdbool.h>",
  "bool sp_window_close(void *window);",
  "unsigned long long sp_mono_ns(void);",
  "bool main_sp_window_close(void *window);",
].join("\n");
const callbacks = "#pragma once\nvoid sp_host_callback_ready(unsigned long context);";

/** The files of a Linux layer whose host API declares the functions `core`, with the host_api_window.c `source`. */
function layer(core, source) {
  return {
    "packages/native/host_api.json": JSON.stringify({ core, diagnostics: [], records: [], constants: [], linux: [] }),
    "packages/native/include/host_callbacks.h": callbacks,
    "packages/native/include/host_api.h": '#pragma once\n#include "window.h"',
    [`${LAYER}/main_thread_linux.h`]: mainThread,
    [`${LAYER}/window.h`]: windowHeader,
    [`${LAYER}/host_api_window.c`]: [
      "#include <gtk/gtk.h>",
      '#include "host_callbacks.h"',
      '#include "main_thread_linux.h"',
      '#include "window.h"',
      source,
    ].join("\n"),
  };
}

test("main-thread audit of the Linux layer accepts native and GTK calls in main tasks and callbacks in worker tasks", { timeout: 30000 }, async () => {
  const files = layer(["main_sp_window_close", "sp_mono_ns"], [
    "typedef struct { void *window; bool closed; } closeCall;",
    "static void readyOnWorker(void *context) { sp_host_callback_ready(*(unsigned long *)context); }",
    "static void closeOnMain(void *context) {",
    "    closeCall *call = context;",
    "    gtk_widget_hide(GTK_WIDGET(call->window));",
    "    call->closed = sp_window_close(call->window);",
    "    unsigned long ready = 1;",
    "    hostRunOnWorker(readyOnWorker, &ready);",
    "}",
    "bool main_sp_window_close(void *window) {",
    "    closeCall call = { window, false };",
    "    hostRunOnMain(closeOnMain, &call);",
    "    return call.closed;",
    "}",
  ].join("\n"));
  assert.deepEqual(await auditMainThreadCalls(files, { platform: "linux" }), []);
});

test("main-thread audit of the Linux layer rejects native and GTK calls outside main tasks and callbacks outside worker tasks", { timeout: 30000 }, async () => {
  const files = layer(["main_sp_window_close", "sp_window_close", "sp_mono_ns"], [
    "static void hide(void *window) { gtk_widget_hide(GTK_WIDGET(window)); }",
    "static void closeOnWorker(void *context) { sp_window_close(context); }",
    "bool main_sp_window_close(void *window) {",
    "    hide(window);",
    "    sp_host_callback_ready(1);",
    "    hostRunOnWorker(closeOnWorker, window);",
    "    return sp_window_close(window);",
    "}",
  ].join("\n"));
  assert.deepEqual(await auditMainThreadCalls(files, { platform: "linux" }), [
    "packages/native/host_api.json: the host API declares the native function sp_window_close, which a host calls directly; list it with its reason in LINUX_MAIN_THREAD_FREE or declare a host API function that runs it through hostRunOnMain",
    `${LAYER}/host_api_window.c:6: sp_window_close runs on the worker in the task closeOnWorker of hostRunOnWorker; run it through hostRunOnMain`,
    `${LAYER}/host_api_window.c:7: the host API function main_sp_window_close calls hide (line 8), which calls the GTK function gtk_widget_hide (line 5) outside a task of hostRunOnMain`,
    `${LAYER}/host_api_window.c:9: sp_host_callback_ready is a registered host callback and is referenced outside a task of hostRunOnWorker`,
  ]);
});

test("main-thread audit of the Linux layer rejects JavaScriptCore calls in worker tasks", { timeout: 30000 }, async () => {
  const files = layer(["sp_mono_ns"], [
    "#include <jsc/jsc.h>",
    "static void readOnWorker(void *context) { jsc_value_is_string(context); }",
    "void sp_window_read(void *value) { hostRunOnWorker(readOnWorker, value); }",
  ].join("\n"));
  assert.deepEqual(await auditMainThreadCalls(files, { platform: "linux" }), [
    `${LAYER}/host_api_window.c:6: jsc_value_is_string runs on the worker in the task readOnWorker of hostRunOnWorker; run it through hostRunOnMain`,
  ]);
});

test("main-thread audit of the Linux layer accepts indirect calls in worker tasks and listed ones", { timeout: 30000 }, async () => {
  const files = layer(["sp_mono_ns"], [
    "typedef void (*changedFunction)(void *context);",
    "typedef struct { changedFunction changed; void *context; } receiver;",
    "static void changedOnWorker(void *context) { receiver *held = context; held->changed(held->context); }",
    "static void runStep(changedFunction step) { step(NULL); }",
    "void sp_window_deliver(receiver *held) {",
    "    hostRunOnWorker(changedOnWorker, held);",
    "    runStep(held->changed);",
    "}",
  ].join("\n"));
  const indirectCalls = [{ reason: "the step is a function of the layer", calls: ["host_api_window.c runStep step"] }];
  assert.deepEqual(await auditMainThreadCalls(files, { platform: "linux", indirectCalls }), []);
});

test("main-thread audit of the Linux layer rejects indirect calls outside worker tasks and list entries without a call or reason", { timeout: 30000 }, async () => {
  const files = layer(["sp_mono_ns"], [
    "typedef void (*changedFunction)(void *context, bool onScreen);",
    "typedef struct { changedFunction changed; void *context; } observation;",
    "static void judge(observation *watched) { watched->changed(watched->context, true); }",
    "void sp_window_judge(observation *watched, changedFunction release) {",
    "    judge(watched);",
    "    (*release)(watched->context, false);",
    "}",
  ].join("\n"));
  const indirectCalls = [
    { reason: "", calls: ["host_api_window.c judge watched->changed"] },
    { reason: "the call was removed", calls: ["host_api_window.c judge removed"] },
  ];
  assert.deepEqual(await auditMainThreadCalls(files, { platform: "linux", indirectCalls }), [
    `${LAYER}/host_api_window.c:10: sp_window_judge calls *release outside a task of hostRunOnWorker; run a host function in a task of hostRunOnWorker or list the call with its reason in LINUX_INDIRECT_CALLS`,
    "scripts/check-host-files.mjs: LINUX_INDIRECT_CALLS names host_api_window.c judge watched->changed without a reason",
    "scripts/check-host-files.mjs: LINUX_INDIRECT_CALLS names host_api_window.c judge removed, which is no indirect call of the Linux layer outside a task of hostRunOnWorker",
  ]);
});

// A declared function that takes a function of a host, and the receiver in which the layer keeps it.
const observation = [
  "#include <stdlib.h>",
  "typedef void (*changedFunction)(void *context, bool onScreen);",
  "typedef struct { changedFunction changed; void *context; } receiver;",
];

test("main-thread audit of the Linux layer follows a function of a host through variables, fields and calls to a worker task", { timeout: 30000 }, async () => {
  const files = layer(["main_sp_window_observe", "sp_mono_ns"], [
    ...observation,
    "typedef struct { receiver *held; bool onScreen; } delivery;",
    "static void changedOnWorker(void *context) { delivery *sent = context; (*sent->held->changed)(sent->held->context, sent->onScreen); }",
    "static receiver *keep(changedFunction changed, void *context) {",
    "    receiver *held = calloc(1, sizeof *held);",
    "    *held = (receiver){changed, context};",
    "    return held;",
    "}",
    "static void deliver(receiver *held) {",
    "    delivery sent = { held, true };",
    "    if (held->changed) hostRunOnWorker(changedOnWorker, &sent);",
    "}",
    "bool main_sp_window_observe(void *window, changedFunction changed, void *context) {",
    "    if (!changed) return false;",
    "    changedFunction kept = changed;",
    "    receiver *held = keep(kept, context);",
    "    deliver(held);",
    "    return window != NULL;",
    "}",
  ].join("\n"));
  assert.deepEqual(await auditMainThreadCalls(files, { platform: "linux" }), []);
});

test("main-thread audit of the Linux layer rejects a function of a host that runs outside a worker task or leaves the audit", { timeout: 30000 }, async () => {
  const files = layer(["main_sp_window_observe", "sp_mono_ns"], [
    ...observation,
    "static receiver kept;",
    "static void judge(void) { kept.changed(kept.context, true); }",
    "static changedFunction same(changedFunction changed) { return changed; }",
    "bool main_sp_window_observe(void *window, changedFunction changed, void *context) {",
    "    changed(context, false);",
    "    kept = (receiver){changed, context};",
    "    judge();",
    "    g_idle_add((GSourceFunc)changed, context);",
    "    same(changed);",
    "    return window != NULL;",
    "}",
  ].join("\n"));
  const origin = "the function changed that a host passes to main_sp_window_observe";
  assert.deepEqual(await auditMainThreadCalls(files, { platform: "linux" }), [
    `${LAYER}/host_api_window.c:9: judge calls kept.changed outside a task of hostRunOnWorker; run a host function in a task of hostRunOnWorker or list the call with its reason in LINUX_INDIRECT_CALLS`,
    `${LAYER}/host_api_window.c:9: judge calls kept.changed, which holds ${origin}, outside a task of hostRunOnWorker; run the function of the host in a task of hostRunOnWorker`,
    `${LAYER}/host_api_window.c:10: same returns ${origin}, so the audit does not follow it`,
    `${LAYER}/host_api_window.c:12: main_sp_window_observe calls changed outside a task of hostRunOnWorker; run a host function in a task of hostRunOnWorker or list the call with its reason in LINUX_INDIRECT_CALLS`,
    `${LAYER}/host_api_window.c:12: main_sp_window_observe calls changed, which holds ${origin}, outside a task of hostRunOnWorker; run the function of the host in a task of hostRunOnWorker`,
    `${LAYER}/host_api_window.c:15: main_sp_window_observe passes ${origin} to g_idle_add, which the Linux layer does not define, so the audit does not follow it`,
  ]);
});

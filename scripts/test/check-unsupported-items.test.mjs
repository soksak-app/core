// Tests of the check that every operation which a platform answers as not implemented has an open checklist item that builds it
// (scripts/check-unsupported-items.mjs).
import assert from "node:assert/strict";
import test from "node:test";
import { checkedSources, unimplementedOperations, missingItems } from "../check-unsupported-items.mjs";

const goSource = `package windows

func (implementation) PreferredLanguage() (string, error) {
	return "", unsupported("preferred language")
}
`;
const rustSource = `pub fn monotonic_ns() -> Result<u64, String> {
    missing("monotonic clock")
}

pub fn raise(_window: Handle) -> Result<(), String> {
    Err("host.window.raise is not implemented on this platform".into())
}
`;

test("the operations that a platform answers as not implemented are read with their functions and their system", () => {
  assert.deepEqual(unimplementedOperations("packages/host/go/src/platform/windows/unsupported.go", goSource), [
    { file: "packages/host/go/src/platform/windows/unsupported.go", line: 4, operation: "preferred language", function: "PreferredLanguage", system: "windows", named: true },
  ]);
  assert.deepEqual(unimplementedOperations("packages/host/rust/src/platform/linux/unsupported.rs", rustSource), [
    { file: "packages/host/rust/src/platform/linux/unsupported.rs", line: 2, operation: "monotonic clock", function: "monotonic_ns", system: "linux", named: true },
    { file: "packages/host/rust/src/platform/linux/unsupported.rs", line: 6, operation: "host.window.raise", function: "raise", system: "linux", named: false },
  ]);
});

test("an operation passes when an open item names it or its function with its system", () => {
  const [entry] = unimplementedOperations("packages/host/go/src/platform/windows/unsupported.go", goSource);
  const open = "  - [ ] F1 — The preferred language is read on Windows. Input: `PreferredLanguage` fails.\n";
  assert.deepEqual(missingItems([entry], open), []);
  const byOperation = "  - [~] F2 — Windows reads the `preferred language`. Remains: the test.\n";
  assert.deepEqual(missingItems([entry], byOperation), []);
});

test("an answer with `are` or without an operation is read, with its function as the operation it names", () => {
  const source = `func (implementation) SettleState() string { return "not implemented on windows" }

func (implementation) DeliveredNotifications(done func(json string)) {
	done("delivered notifications are not implemented on windows")
}
`;
  assert.deepEqual(unimplementedOperations("packages/host/go/src/platform/windows/capture_diagnostics.go", source), [
    { file: "packages/host/go/src/platform/windows/capture_diagnostics.go", line: 1, operation: "SettleState", function: "SettleState", system: "windows", named: true },
    { file: "packages/host/go/src/platform/windows/capture_diagnostics.go", line: 4, operation: "delivered notifications", function: "DeliveredNotifications", system: "windows", named: true },
  ]);
});

test("an item that names the function of one language builds the same operation of the other language", () => {
  const [, monotonic] = [null, ...unimplementedOperations("packages/host/rust/src/platform/windows/unsupported.rs", rustSource)];
  const goItem = "  - [ ] F1 — The clock reads on Windows. Input: `MonotonicNs` fails.\n";
  assert.deepEqual(missingItems([monotonic], goItem), []);
  const partItem = "  - [ ] F1 — The clock reads on Windows. Input: `Monotonic` fails.\n";
  assert.equal(missingItems([monotonic], partItem).length, 1);
});

test("an operation fails when no item names it, or when only a closed item or an item of another system names it", () => {
  const [entry] = unimplementedOperations("packages/host/go/src/platform/windows/unsupported.go", goSource);
  const finding = "packages/host/go/src/platform/windows/unsupported.go:4: `preferred language` (`PreferredLanguage`) is not implemented on windows and no open checklist item builds it";
  assert.deepEqual(missingItems([entry], ""), [finding]);
  assert.deepEqual(missingItems([entry], "  - [o] F1 — `PreferredLanguage` on Windows. Done: it reads.\n"), [finding]);
  assert.deepEqual(missingItems([entry], "  - [ ] F1 — `PreferredLanguage` on Linux.\n"), [finding]);
});

test("an error that names no system fails, whatever the items say", () => {
  const entries = unimplementedOperations("packages/host/rust/src/platform/linux/unsupported.rs", rustSource);
  assert.deepEqual(missingItems(entries.slice(1), "  - [ ] F1 — `raise` on Linux.\n"), [
    "packages/host/rust/src/platform/linux/unsupported.rs:6: `host.window.raise` (`raise`) answers that it is not implemented without naming linux",
  ]);
});

test("shared code that answers not implemented without naming the system fails", () => {
  const shared = `func (h *Host) personAction() error {
	return errors.New("the action of a person is not implemented on this platform")
}
`;
  const entries = unimplementedOperations("packages/host/go/src/diagnostics.go", shared);
  assert.deepEqual(entries, [
    { file: "packages/host/go/src/diagnostics.go", line: 2, operation: "the action of a person", function: "personAction", system: null, named: false },
  ]);
  assert.deepEqual(missingItems(entries, ""), [
    "packages/host/go/src/diagnostics.go:2: `the action of a person` (`personAction`) answers that it is not implemented without naming its system",
  ]);
});

test("the check reads the sources and the support code of the tests, without the test files", () => {
  const paths = [
    "packages/host/rust/src/platform/windows/unsupported.rs",
    "packages/sok/go/src/platform/windows/unsupported.go",
    "scripts/check-unsupported-items.mjs",
    "packages/host/rust/tests/support/platform/windows/application.rs",
    "packages/host/go/tests/platform/main_loop_other.go",
    "packages/host/go/src/platform/windows/unsupported_test.go",
    "scripts/test/check-unsupported-items.test.mjs",
    "packages/workbench/node_modules/platform/windows/index.js",
    "packages/host/rust/src/platform/windows/README.md",
    "docs/spec/hosts.md",
  ];
  assert.deepEqual(checkedSources(paths), [
    "packages/host/rust/src/platform/windows/unsupported.rs",
    "packages/sok/go/src/platform/windows/unsupported.go",
    "scripts/check-unsupported-items.mjs",
    "packages/host/rust/tests/support/platform/windows/application.rs",
    "packages/host/go/tests/platform/main_loop_other.go",
  ]);
});

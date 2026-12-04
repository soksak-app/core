// The key text that the workbench shows on the platform that runs the test (docs/spec/exposure.md#keyboard-shortcuts): the macOS text
// where navigator.platform begins with Mac, and the Linux and Windows text elsewhere.
export const macKeys = navigator.platform.startsWith("Mac");

/** The key text of the platform that runs the test: mac on macOS, other on Linux and Windows. */
export const platformKey = (mac, other) => (macKeys ? mac : other);

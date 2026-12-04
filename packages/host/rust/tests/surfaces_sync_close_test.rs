//! A sync that removes a surface closes the document regions and the image regions of the surface before its surface host
//! (docs/spec/native-surfaces.md). The test runs on the real platform: a real window with its main web view, a surface host and its
//! regions. The native layer runs only on the main thread, so this target runs its tests on the main thread of its process
//! (`harness = false`). The same case runs in the Go host.

use soksak_host_test_support::platform::surfaces_sync_close as system;

fn main() {
    system::main();
}

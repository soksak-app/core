//go:build windows

// Package testmanifest gives a Windows test executable of the platform the manifest that the Rust test executables embed
// (packages/host/rust/tests/platform/windows/test.manifest): it declares Windows 10 and 11, without which Windows refuses a layered
// child window (docs/spec/native-surfaces.md#surface-hosts-on-windows). The tests import it for its object
// manifest_windows_amd64.syso, which scripts/windows-test-manifest.mjs writes; no application imports it.
package testmanifest

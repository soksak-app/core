// Package linux implements the Linux host through the shared native library packages/native.
//
// The window, window facts, dialog, application menu, main window, input, still capture, notification, quit request, memory
// pressure, appearance, event ring, stall watch and core root functions call `libsoksak-linux.so` on GTK 3, WebKitGTK 4.1 and X11
// through purego, as the Rust language host library calls it through its link, so the package builds without cgo for every Go
// framework adapter (docs/spec/hosts.md#linux-state). The local endpoint is a Unix domain socket, and the private files, the process entries, the
// termination signals, the fatal signal records, and the process groups and the exits of child processes use the POSIX and system
// call interfaces of Linux. The directory identity reads the filesystem UUID and the file handle of a directory through the system
// calls of Linux, and the operating system version reads os-release. Every other operation returns a "not
// implemented on linux" error from unsupported.go before it calls the library, whose functions of those operations end the
// process.
package linux

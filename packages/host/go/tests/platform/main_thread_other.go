//go:build !darwin && !linux

package platform

// InstallMainThread has nothing to install: this operating system has no native library with main-thread functions.
func InstallMainThread() {}

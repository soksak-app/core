//go:build !windows

package platform

// RemoveApplicationRegistration removes nothing: macOS and Linux name an application by its bundle and its desktop file, so setting
// its application identifier registers nothing for the user.
func RemoveApplicationRegistration(string) error { return nil }

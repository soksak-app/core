//go:build !windows

package platform

// AbnormalStopExit is a control line of the sidecar fixture that ends the program in a way that is neither a success nor the exit
// by the terminate signal of a stop, and the exit that the host writes for it: on macOS and Linux the signal SIGHUP
// (docs/spec/sidecars.md#declaration-and-startup).
func AbnormalStopExit() (control string, exit string) {
	return "signal HUP", "signal 1"
}

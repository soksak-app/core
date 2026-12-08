package platform

// AbnormalStopExit is a control line of the sidecar fixture that ends the program in a way that is neither a success nor the exit
// by the terminate signal of a stop, and the exit that the host writes for it: Windows has no signals, so the program ends with
// the code of an access violation, 0xC0000005, which the host writes unsigned (docs/spec/sidecars.md#declaration-and-startup).
func AbnormalStopExit() (control string, exit string) {
	return "exit 3221225477", "exit status 3221225477"
}

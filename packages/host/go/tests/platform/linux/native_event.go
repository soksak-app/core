//go:build linux

package linux

import "fmt"

// EmitNativeEvent stores the event name with the class (the order of docs/spec/logging.md#classes-and-policy), the level (0 error to 4 trace) and the
// fields (JSON text) in the native event ring of this process through the producer function of the native library, as a native producer does. It is an
// error when the native library refuses the event, which it counts as lost or gated. The function is the one of the shared native library that the test
// library links and that the host of the tests loads by its soname, so the ring is the ring that the host pulls.
func EmitNativeEvent(eventClass, level uint8, name, fields string) error {
	if err := samplerFunctions(); err != nil {
		return err
	}
	cname := append([]byte(name), 0)
	cfields := append([]byte(fields), 0)
	if !sampler.event(eventClass, level, &cname[0], &cfields[0]) {
		return fmt.Errorf("the native library refused the event %s (class %d, level %d)", name, eventClass, level)
	}
	return nil
}

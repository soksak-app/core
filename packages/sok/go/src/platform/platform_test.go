package platform

import "testing"

// probe is a registered implementation; it answers no operation.
type probe struct{ Platform }

// The current implementation is the registered one; before a registration it is an error that names the missing implementation.
// contract: cli.platform.current-is-the-registered-implementation
func TestTheCurrentImplementationIsTheRegisteredOne(t *testing.T) {
	saved := current
	t.Cleanup(func() { current = saved })
	current = nil
	if got, err := Current(); err == nil || err.Error() != "no platform implementation is registered for this operating system" {
		t.Fatalf("Current() without a registration = %v, %v", got, err)
	}
	registered := &probe{}
	Register(registered)
	got, err := Current()
	if err != nil || got != registered {
		t.Fatalf("Current() = %v, %v; want the registered implementation", got, err)
	}
}

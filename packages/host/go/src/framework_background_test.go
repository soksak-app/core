package host

import (
	"reflect"
	"testing"
)

// The Go Frontend port has SetBackground with the signature of the Rust Frontend port's set_background, so every window of the
// Go hosts sets its background as the Rust hosts do (docs/spec/host-contract.md#contract-cases).
func TestFrontendPortHasSetBackground(t *testing.T) {
	method, ok := reflect.TypeOf((*Frontend)(nil)).Elem().MethodByName("SetBackground")
	if !ok {
		t.Fatal("Frontend port has no SetBackground")
	}
	want := reflect.TypeOf(func(string) error { return nil })
	if method.Type != want {
		t.Fatalf("SetBackground has type %v; want %v", method.Type, want)
	}
}

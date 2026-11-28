package host

import (
	"reflect"
	"testing"
)

// The Go Frontend port has SetBackground(color string) error, so a window of the Go hosts reports a refused colour through its error
// result (window.background.port-refuses-non-rrggbb). The Rust Frontend port takes an Option<Color> and returns a Result as well: the
// Rust hosts parse the colour text before the call, so the parameter types differ while both ports refuse a value with an error.
// contract: host.frontend-port.set-background-takes-a-color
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

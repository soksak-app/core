// Package cgorunpath calls a C function, so its tests build with cgo and link through the external linker.
package cgorunpath

// static int fixtureValue(void) { return 2; }
import "C"

// Value returns the value of the C function.
func Value() int { return int(C.fixtureValue()) }

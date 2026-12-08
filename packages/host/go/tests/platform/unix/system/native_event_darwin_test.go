package system_test

import system "github.com/soksak-app/core/packages/host/go/tests/platform/darwin"

// emitNativeEvent stores an event in the native event ring of this process through the producer function of the native library
// (tests/platform/darwin/native_event.go).
var emitNativeEvent = system.EmitNativeEvent

package host

import (
	"reflect"
	"strings"
	"testing"
	"unsafe"
)

// viewHostCallSurfaces returns the surfaces of one registered view whose page is the probe plugin, so a view call reaches the
// view channel of the host without a window.
func viewHostCallSurfaces(t *testing.T) *Surfaces {
	t.Helper()
	s := &Surfaces{
		documents:     NewDocuments(),
		sourceOrigins: newSourceOrigins(),
		views:         map[string]*nativeWebview{},
		events:        func(string, any) {},
	}
	generation, err := s.sourceOriginState().create("probe-surface")
	if err != nil {
		t.Fatal(err)
	}
	handle := unsafe.Pointer(new(int))
	s.documents.registerView("probe-surface", "probe", generation, handle)
	key := DocumentKey{Surface: "probe-surface", Name: viewRegionName}
	if err := s.documents.Reserve(key); err != nil || !s.documents.Set(key, handle) {
		t.Fatalf("the document of the registered view: %v", err)
	}
	s.invoke = func(task func()) { task() }
	s.views["probe-surface"] = &nativeWebview{handle: handle}
	return s
}

// A plugin view may call only exposureReply through runtime.native.call, so the host refuses any other host call of a view on its own
// side, with the text of the workbench page (docs/spec/host-contract.md#contract-cases, settings.secret.host-calls). Each secret host
// call is refused this way, so a view reads, writes and removes no secret.
// contract: settings.secret.host-calls
func TestAViewRefusesEachSecretHostCallOnTheHostSide(t *testing.T) {
	for _, name := range []string{"secretSet", "secretGet", "secretDelete"} {
		s := viewHostCallSurfaces(t)
		err := s.ViewMessage("probe-surface", `{"message":{"sok":1,"id":8,"command":"runtime.native.call","params":{"name":"`+name+`","payload":{"plugin":"probe","key":"token","value":"x"}}}}`)
		if err == nil || !strings.Contains(err.Error(), "host call "+name+" is not served to plugins") {
			t.Fatalf("a view call of the host call %s answered %v; want the refusal host call %s is not served to plugins", name, err, name)
		}
	}
}

// The refusal reaches the view as the reply of its call: the calls of the page take a reply only as {id, result} or {id, error}
// (packages/plugin-api/calls.js), the form that ViewReplyMessage gives the replies of the main page.
// contract: settings.secret.host-calls
func TestTheRefusalOfAViewHostCallIsTheReplyOfTheCall(t *testing.T) {
	want, err := ViewReplyMessage(ViewReplyRequest{Page: "main", ID: 8, Error: &ViewReplyError{Code: -32000, Message: "host call secretGet is not served to plugins"}})
	if err != nil {
		t.Fatal(err)
	}
	got := viewCallRefusal(8, "host call secretGet is not served to plugins")
	delete(got, "sok")
	if !reflect.DeepEqual(got, want) {
		t.Fatalf("the refusal of view call 8 is %v; want the reply of the call %v", got, want)
	}
}

// A plugin view may send the host calls that the runtime grants to surface webviews, so the host forwards each of them to the main
// page instead of refusing it (docs/spec/host-contract.md#contract-cases, host-calls.view.forwards-surface-set).
// contract: host-calls.view.forwards-surface-set
func TestAViewForwardsEachHostCallOfTheSurfaceSetOnTheHostSide(t *testing.T) {
	for _, name := range []string{"documentCapture", "imageAttach", "compositionPlace", "sidecarSend", "exposureRegister", "exposureReply", "viewEvent"} {
		s := viewHostCallSurfaces(t)
		err := s.ViewMessage("probe-surface", `{"message":{"sok":1,"id":9,"command":"runtime.native.call","params":{"name":"`+name+`","payload":{}}}}`)
		if err != nil && strings.Contains(err.Error(), "is not served to plugins") {
			t.Fatalf("a view call of the host call %s was refused: %v", name, err)
		}
	}
}

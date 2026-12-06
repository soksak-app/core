package host

import (
	"context"
	"encoding/json"
	"testing"
)

// contract: view.call.reply
// The close of a window removes the window from the host before it ends the views of its surfaces, and the workbench of the
// window still answers the calls of those views while it closes. Such a reply has no view to go to: it is discarded as the reply
// of a view generation that is not current is, and the call does not fail (docs/spec/native-surfaces.md#view-surfaces).
func TestTheReplyOfAViewOfAClosingWindowIsDiscardedWithoutAFailure(t *testing.T) {
	h := &Host{windows: map[uint]*Surfaces{}, endpoint: &Endpoint{}}
	closing := WithFrontend(context.Background(), &followWindow{id: 7})
	reply := json.RawMessage(`{"page":"6eeeec1f-49f0-448b-a693-982a754ec3f2","surface":"spc-fztqq5/left/layoutprobe.alpha","generation":1,"id":8,"result":null}`)
	if err := h.ViewReply(closing, reply); err != nil {
		t.Fatalf("the reply of a view of a closing window failed: %v", err)
	}
}

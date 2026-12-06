package workbench

import (
	"context"
	"encoding/json"
	"testing"

	host "github.com/soksak-app/core/packages/host/go/src"
)

// contract: native-host.folder-save.refuses-a-name-that-is-not-a-path-element
func TestHostCallsAnswerFolderSaveWithTheNameRefusal(t *testing.T) {
	call, ok := hostCalls(&host.Host{})["folderSave"]
	if !ok {
		t.Fatal("hostCalls has no folderSave")
	}
	_, err := call(context.Background(), json.RawMessage(`{"suggestedName":"a/b"}`))
	want := "folder save: name a/b is not a file name"
	if err == nil || err.Error() != want {
		t.Fatalf("folderSave error %v; want %q", err, want)
	}
}

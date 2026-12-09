package workbench

import "testing"

// The status reader accepts the source that covers a login: a text of 1 to 80 characters or null (docs/spec/plugins.md#accounts).
func TestTheStatusReaderAcceptsASourceOfOneToEightyCharactersOrNull(t *testing.T) {
	for _, stdout := range []string{
		`{"login":true,"source":"환경 인증","until":null,"usage":[]}`,
		`{"login":null,"source":null,"until":null,"usage":[]}`,
	} {
		if _, reason := statusReason(stdout); reason != "" {
			t.Fatalf("the status %s is refused with %q, want it accepted", stdout, reason)
		}
	}
	_, reason := statusReason(`{"login":null,"source":"","until":null,"usage":[]}`)
	if want := "printed a source that is not a text of 1 to 80 characters or null"; reason != want {
		t.Fatalf("the empty source is refused with %q, want %q", reason, want)
	}
}

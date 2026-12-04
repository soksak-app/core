//go:build windows && diagnostics

package windows

import (
	"encoding/json"
	"reflect"
	"testing"
	"unicode/utf16"
)

// contract: platform.windows.input-reference.document-holds-the-composition-at-the-caret
func TestTheDocumentOfTheReferenceHoldsTheCompositionAtTheCaret(t *testing.T) {
	text := utf16.Encode([]rune("a😀b"))
	document, selected, marked := referenceDocument(text, 1, 3, nil, 0)
	if document != "a😀b" || selected != (referenceRange{1, 2}) || marked != nil {
		t.Fatalf("without a composition the reference reads %q %v %v", document, selected, marked)
	}
	document, selected, marked = referenceDocument(text, 3, 3, utf16.Encode([]rune("한")), 1)
	if document != "a😀한b" || selected != (referenceRange{4, 0}) || marked == nil || *marked != (referenceRange{3, 1}) {
		t.Fatalf("with a composition the reference reads %q %v %v", document, selected, marked)
	}
}

// contract: platform.windows.input-reference.place-is-inset-and-bounded
func TestThePlaceOfTheReferenceIsInsetAndBounded(t *testing.T) {
	if frame, err := referencePlace(800, 600); err != nil || frame != (referenceFrame{20, 20, 360, 160}) {
		t.Fatalf("a large content area places %v %v", frame, err)
	}
	if frame, err := referencePlace(100, 90); err != nil || frame != (referenceFrame{20, 20, 60, 50}) {
		t.Fatalf("a small content area places %v %v", frame, err)
	}
	if _, err := referencePlace(79, 600); err == nil || err.Error() != "input reference requires a content area of at least 80 by 80 points" {
		t.Fatalf("a narrow content area answered %v", err)
	}
}

// contract: platform.windows.input-reference.requests-are-judged-before-the-window
func TestARequestOfTheReferenceIsJudgedBeforeTheWindow(t *testing.T) {
	answer := func(action string, document *string) (string, string) {
		var reply json.RawMessage
		var failure error
		(implementation{}).InputReference(0, action, document, func(value json.RawMessage, err error) { reply, failure = value, err })
		if failure != nil {
			return "", failure.Error()
		}
		return string(reply), ""
	}
	expected := "a"
	cases := []struct {
		action   string
		document *string
		reply    string
		failure  string
	}{
		{"type", nil, "", "input reference action must be open, read, focus, wait-document, wait or close"},
		{"read", &expected, "", "input reference document is required only for wait-document and wait and must be valid UTF-8"},
		{"wait", nil, "", "input reference document is required only for wait-document and wait and must be valid UTF-8"},
		{"read", nil, `{"open":false}`, ""},
		{"close", nil, `{"open":false}`, ""},
		{"focus", nil, "", "input reference is closed"},
		{"wait-document", &expected, "", "input reference is closed"},
	}
	for _, c := range cases {
		reply, failure := answer(c.action, c.document)
		if !reflect.DeepEqual([2]string{reply, failure}, [2]string{c.reply, c.failure}) {
			t.Fatalf("%s answered %q %q, want %q %q", c.action, reply, failure, c.reply, c.failure)
		}
	}
}

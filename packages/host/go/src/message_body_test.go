package host

import (
	"encoding/json"
	"testing"
)

// An object body gives its member error and the members of its member image, with one decode of the body and one of the image
// (docs/spec/sidecars.md#messages).
// contract: sidecars.message-body.object-gives-its-error-and-image-members
func TestAnObjectBodyGivesItsErrorAndTheMembersOfItsImage(t *testing.T) {
	before := MessageDecodes()
	body := ReadMessageBody(json.RawMessage(`{"error":"refused","image":{"name":"frame","width":640}}`))
	if got := MessageDecodes() - before; got != 2 {
		t.Fatalf("the read made %d decodes, want 2: the body and its image", got)
	}
	if string(body.errorMember) != `"refused"` {
		t.Fatalf("the member error is %s, want \"refused\"", body.errorMember)
	}
	if body.image == nil || body.imageMalformed {
		t.Fatalf("the image is %v, malformed %t; want its members", body.image, body.imageMalformed)
	}
	if string(body.image.Name) != `"frame"` || string(body.image.Width) != "640" {
		t.Fatalf("the image members are name %s and width %s, want \"frame\" and 640", body.image.Name, body.image.Width)
	}
	if string(body.imageRaw) != `{"name":"frame","width":640}` {
		t.Fatalf("the image as written is %s", body.imageRaw)
	}
}

// A body that is not an object holds neither an error nor an image and keeps its text as written.
// contract: sidecars.message-body.non-object-keeps-its-text
func TestABodyThatIsNotAnObjectHoldsNeitherAnErrorNorAnImage(t *testing.T) {
	for _, raw := range []string{`"text"`, `[1,2]`, `7`, `null`} {
		before := MessageDecodes()
		body := ReadMessageBody(json.RawMessage(raw))
		if got := MessageDecodes() - before; got != 1 {
			t.Fatalf("%s: the read made %d decodes, want 1", raw, got)
		}
		if string(body.Raw) != raw || body.errorMember != nil || body.image != nil || body.imageRaw != nil || body.imageMalformed {
			t.Fatalf("%s: the body is %+v, want only its text", raw, body)
		}
	}
}

// An image member that is not an object is malformed: the body keeps it as written and holds no image members.
// contract: sidecars.message-body.non-object-image-is-malformed
func TestAnImageThatIsNotAnObjectIsMalformed(t *testing.T) {
	body := ReadMessageBody(json.RawMessage(`{"image":"frame"}`))
	if !body.imageMalformed || body.image != nil {
		t.Fatalf("the image is %v, malformed %t; want malformed without members", body.image, body.imageMalformed)
	}
	if string(body.imageRaw) != `"frame"` {
		t.Fatalf("the image as written is %s, want \"frame\"", body.imageRaw)
	}
}

// A message line is a JSON object, counted as one decode; a line of another type is an error.
// contract: sidecars.message-line.is-an-object
func TestAMessageLineIsAnObject(t *testing.T) {
	before := MessageDecodes()
	line, err := decodeSidecarLine([]byte(`{"surface":"tab","body":{"a":1},"cids":["c1"]}`))
	if err != nil {
		t.Fatal(err)
	}
	if got := MessageDecodes() - before; got != 1 {
		t.Fatalf("the line made %d decodes, want 1", got)
	}
	output, err := line.output()
	if err != nil {
		t.Fatal(err)
	}
	if output.Surface == nil || *output.Surface != "tab" || string(output.Body) != `{"a":1}` || len(output.Cids) != 1 || output.Cids[0] != "c1" {
		t.Fatalf("the output is %+v, want surface tab, body {\"a\":1} and cids [c1]", output)
	}
	if _, err := decodeSidecarLine([]byte(`["surface"]`)); err == nil {
		t.Fatal("a line that is an array was decoded")
	}
}

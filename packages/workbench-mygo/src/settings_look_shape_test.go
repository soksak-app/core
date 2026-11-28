package workbench

import "testing"

// The shape group of the page Look has the description of the specification (docs/spec/settings.md#pages).
func TestTheShapeGroupHasTheSpecifiedDescription(t *testing.T) {
	for _, group := range lookModel(t) {
		if group.name != "형태" {
			continue
		}
		if want := "테마가 준 값에서 시작한다."; group.text != want {
			t.Fatalf("the description of 형태 is %q; want %q", group.text, want)
		}
		return
	}
	t.Fatal("the look page has no group 형태")
}

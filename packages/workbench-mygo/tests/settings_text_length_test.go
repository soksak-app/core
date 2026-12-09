package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"
)

// A Text field of a declared maxLength holds at most that many characters, Unicode scalar values: a longer typed text keeps its first
// maxLength characters, and a text that an input method composes is cut only when the composition ends
// (docs/spec/settings.md#controls).

// typeAndStore selects the text of the field acme.name, runs steps on the tester, presses Enter and returns the stored value of
// acme.name; the errors that a refused value shows are read, so a refusal fails on the value.
func typeAndStore(f *shellFixture, steps func()) any {
	f.t.Helper()
	f.click("core.settings-tab.text", "acme.name")
	f.tester.Key(ui.Cmd, ui.KeyA)
	steps()
	f.tester.Key(0, ui.KeyEnter)
	f.shownErrors()
	return f.settingValues()["acme.name"]
}

func TestATextFieldKeepsTheFirstMaxLengthCharactersOfATypedText(t *testing.T) {
	f := declaredPluginPage(t, `{"component":"Text","label":"이름","key":"name","kind":"text","maxLength":3,"default":"ab"}`)
	if got := typeAndStore(f, func() { f.tester.Type("😀😀😀😀") }); got != "😀😀😀" {
		t.Fatalf("typing four wide characters into a field of maxLength 3 stored %q, want the first three", got)
	}
}

func TestATextFieldCutsAComposedTextWhenTheCompositionEnds(t *testing.T) {
	f := declaredPluginPage(t, `{"component":"Text","label":"이름","key":"name","kind":"text","maxLength":3,"default":"ab"}`)
	got := typeAndStore(f, func() {
		f.tester.Type("가나")
		f.tester.Compose("だい", 2)
		f.tester.Frame()
		f.tester.Type("だい")
		f.tester.Frame()
	})
	if got != "가나だ" {
		t.Fatalf("a composition of two characters after two typed ones in a field of maxLength 3 stored %q, want 가나だ", got)
	}
}

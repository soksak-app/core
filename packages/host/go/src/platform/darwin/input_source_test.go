//go:build darwin && diagnostics

package darwin

import "testing"

// A role or an identifier with a NUL byte, and a role that names no input source of macOS, are answered to the adoption at once,
// with an end that does nothing, and no selection starts.
// contract: platform.darwin.input-source-selection-refuses-what-names-no-source
func TestASelectionOfNoSourceIsRefusedAtOnce(t *testing.T) {
	saved := diagnosticNative.InputSourceSelectAndAwait
	t.Cleanup(func() { diagnosticNative.InputSourceSelectAndAwait = saved })
	diagnosticNative.InputSourceSelectAndAwait = func(*byte, uintptr) { t.Error("a refused selection reached the library") }
	for _, step := range []struct {
		name  string
		start func(adopted func(error)) func(string)
		want  string
	}{
		{"a role with NUL", func(adopted func(error)) func(string) {
			return (implementation{}).SelectInputSource("hangul\x00", adopted)
		}, "input source role contains NUL"},
		{"an unknown role", func(adopted func(error)) func(string) {
			return (implementation{}).SelectInputSource("no-such-role", adopted)
		}, `the input source role "no-such-role" has no input source on macOS`},
		{"an identifier with NUL", func(adopted func(error)) func(string) {
			return (implementation{}).RestoreInputSource("com.apple.keylayout.ABC\x00", adopted)
		}, "input source identifier contains NUL"},
	} {
		var answers []string
		end := step.start(func(err error) {
			if err == nil {
				answers = append(answers, "adopted")
			} else {
				answers = append(answers, err.Error())
			}
		})
		end("the test ended")
		if len(answers) != 1 || answers[0] != step.want {
			t.Fatalf("%s answered %q, want [%q]", step.name, answers, step.want)
		}
	}
}

//go:build darwin && diagnostics

package darwin

// The wait for the exit of a process of the Go module against the answers of the native library. The library answers on the main
// thread, which a test of this package does not run, so the test replaces the bound functions with ones that record their handles
// and calls the answer function of the library itself.

import "testing"

// Each wait hands the library a handle of its own, its end ends the wait of that handle, and each answer of the library reaches
// the done of its handle.
// contract: platform.darwin.process-exit-wait-answers-the-end-or-its-own-end
func TestAProcessExitWaitAnswersThroughTheCallbackOfItsHandleAndItsEnd(t *testing.T) {
	savedWait, savedEnd := diagnosticNative.WhenExited, diagnosticNative.EndExitWait
	t.Cleanup(func() { diagnosticNative.WhenExited, diagnosticNative.EndExitWait = savedWait, savedEnd })
	handles := map[int32]uintptr{}
	diagnosticNative.WhenExited = func(pid int32, handle uintptr) { handles[pid] = handle }
	var ended []uintptr
	diagnosticNative.EndExitWait = func(handle uintptr) { ended = append(ended, handle) }
	var answers []string
	answer := func(pid string) func(bool) {
		return func(exited bool) {
			if exited {
				answers = append(answers, pid+" exited")
			} else {
				answers = append(answers, pid+" runs")
			}
		}
	}
	(implementation{}).WhenProcessExited(31, answer("31"))
	end := (implementation{}).WhenProcessExited(37, answer("37"))
	if len(handles) != 2 || handles[31] == 0 || handles[37] == 0 || handles[31] == handles[37] {
		t.Fatalf("the library received the handles %v, want one distinct handle for each pid", handles)
	}
	end()
	if len(ended) != 1 || ended[0] != handles[37] {
		t.Fatalf("the end reached the library with %v, want [%d]", ended, handles[37])
	}
	goHost_process_exit_answered(handles[37], false)
	goHost_process_exit_answered(handles[31], true)
	if len(answers) != 2 || answers[0] != "37 runs" || answers[1] != "31 exited" {
		t.Fatalf("the waits answered %q, want [37 runs 31 exited]", answers)
	}
}

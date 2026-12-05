//go:build linux && diagnostics

package linux

import (
	"testing"
)

// contract: platform.linux.process-exit-wait-answers-the-end-or-its-own-end
func TestAProcessExitWaitAnswersThroughTheCallbackOfItsHandleAndItsEnd(t *testing.T) {
	savedWait, savedEnd := whenExited, endExitWait
	t.Cleanup(func() { whenExited, endExitWait = savedWait, savedEnd })
	handles := map[int32]uintptr{}
	whenExited = func(pid int32, handle uintptr) { handles[pid] = handle }
	var ended []uintptr
	endExitWait = func(handle uintptr) { ended = append(ended, handle) }
	var answers []string
	(implementation{}).WhenProcessExited(31, func(exited bool) {
		if exited {
			answers = append(answers, "31 exited")
		} else {
			answers = append(answers, "31 runs")
		}
	})
	end := (implementation{}).WhenProcessExited(37, func(exited bool) {
		if exited {
			answers = append(answers, "37 exited")
		} else {
			answers = append(answers, "37 runs")
		}
	})
	if len(handles) != 2 || handles[31] == 0 || handles[37] == 0 || handles[31] == handles[37] {
		t.Fatalf("the library received the handles %v, want one distinct handle for each pid", handles)
	}
	end()
	if len(ended) != 1 || ended[0] != handles[37] {
		t.Fatalf("the end reached the library with %v, want [%d]", ended, handles[37])
	}
	answered := diagnosticArrival(t, "process_exit_answered").(func(uintptr, bool))
	answered(handles[37], false)
	answered(handles[31], true)
	if len(answers) != 2 || answers[0] != "37 runs" || answers[1] != "31 exited" {
		t.Fatalf("the waits answered %q, want [37 runs 31 exited]", answers)
	}
}

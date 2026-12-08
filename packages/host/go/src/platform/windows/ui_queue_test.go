package windows

import (
	"errors"
	"reflect"
	"strings"
	"testing"
)

// queuedUI is a queue whose wakes succeed until a test sets refuse.
func queuedUI() (q *uiQueue, refuse *error) {
	refuse = new(error)
	q = &uiQueue{wake: func() error { return *refuse }}
	return q, refuse
}

// contract: platform.windows.ui-queue.tasks-run-in-order-once
func TestUITasksRunInTheirOrderOnce(t *testing.T) {
	q, _ := queuedUI()
	var ran []string
	for _, name := range []string{"a", "b", "c"} {
		if err := q.add(func() { ran = append(ran, name) }); err != nil {
			t.Fatal(err)
		}
	}
	if len(ran) != 0 {
		t.Fatalf("ran %v before the step", ran)
	}
	q.run()
	q.run()
	if want := []string{"a", "b", "c"}; !reflect.DeepEqual(ran, want) {
		t.Fatalf("ran %v, want %v", ran, want)
	}
}

// contract: platform.windows.ui-queue.task-queued-by-task-waits-for-later-step
func TestAUITaskThatATaskQueuesWaitsForALaterStep(t *testing.T) {
	q, _ := queuedUI()
	var ran []string
	if err := q.add(func() {
		ran = append(ran, "first")
		if err := q.add(func() { ran = append(ran, "second") }); err != nil {
			t.Error(err)
		}
	}); err != nil {
		t.Fatal(err)
	}
	q.run()
	if want := []string{"first"}; !reflect.DeepEqual(ran, want) {
		t.Fatalf("ran %v, want %v", ran, want)
	}
	q.run()
	if want := []string{"first", "second"}; !reflect.DeepEqual(ran, want) {
		t.Fatalf("ran %v, want %v", ran, want)
	}
}

// contract: platform.windows.ui-queue.refused-task-never-runs
func TestAUITaskThatTheQueueRefusesNeverRuns(t *testing.T) {
	q, refuse := queuedUI()
	*refuse = errors.New("full")
	ran := false
	err := q.add(func() { ran = true })
	if err == nil || !strings.Contains(err.Error(), "full") {
		t.Fatalf("error %v", err)
	}
	*refuse = nil
	q.run()
	if ran {
		t.Fatal("a refused task ran")
	}
}

// contract: platform.windows.ui-queue.refuses-before-its-thread
func TestAUIQueueBeforeItsThreadRefusesATask(t *testing.T) {
	q := &uiQueue{}
	if err := q.add(func() {}); err == nil {
		t.Fatal("add succeeded")
	}
}

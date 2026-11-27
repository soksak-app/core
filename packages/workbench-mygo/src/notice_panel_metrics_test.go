package workbench

import "testing"

// The notice panel reads its shadows, its unread dot and its progress bar from the declared chrome metrics (docs/spec/notifications.md).
func TestTheNoticePanelReadsItsDeclaredMetrics(t *testing.T) {
	declared, err := ReadDeclarations()
	if err != nil {
		t.Fatal(err)
	}
	want := map[string]float64{
		"notice-shadow-y": 14, "notice-shadow-blur": 36, "notice-shadow-alpha": 0.32,
		"notice-drawer-shadow-x": -12, "notice-drawer-shadow-y": 0, "notice-drawer-shadow-blur": 32, "notice-drawer-shadow-alpha": 0.25,
		"notice-entry-dot-size": 5, "notice-prog-h": 4, "notice-prog-radius": 2, "button-disabled-opacity": 0.45,
	}
	for name, value := range want {
		got, ok := declared.Metric(name)
		if !ok || got != value {
			t.Errorf("chrome metric %s is %v (declared %t), want %v", name, got, ok, value)
		}
	}
}

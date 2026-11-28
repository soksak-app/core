package workbench

import "testing"

// The tone of the state badge of a setup part: ok for ready, warn for a part that needs the person's action, err for a failure or an absent
// part, and neutral for a switched-off part (docs/spec/settings.md#agents).
func TestTheStateBadgeToneOfASetupPart(t *testing.T) {
	off := false
	cases := []struct {
		name    string
		state   string
		absent  bool
		enabled *bool
		want    string
	}{
		{"ready part", "ok", false, nil, "ok"},
		{"differing part", "missing", false, nil, "warn"},
		{"absent part", "missing", true, nil, "err"},
		{"failed part", "error", false, nil, "err"},
		{"switched-off path", "missing", true, &off, "neutral"},
	}
	for _, tc := range cases {
		if got := setupStateTone(tc.state, tc.absent, tc.enabled); got != tc.want {
			t.Errorf("%s: tone %q, want %q", tc.name, got, tc.want)
		}
	}
}

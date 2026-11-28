package main

import "testing"

func TestResolveRefusesAPathThatLeavesTheRootWithTheContractText(t *testing.T) {
	root := t.TempDir()
	_, err := resolve(root, "../escape")
	want := `path "../escape" leaves the root`
	if err == nil || err.Error() != want {
		t.Fatalf("err = %v, want %q", err, want)
	}
}

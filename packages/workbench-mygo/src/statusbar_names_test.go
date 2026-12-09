package workbench

import "testing"

// TestStatusBarNamesAreDeclared checks that the names that the two status bars carry as the labels of their groups, which the element
// tree reports, are declared element names of the workbench.
func TestStatusBarNamesAreDeclared(t *testing.T) {
	declared, err := ReadDeclarations()
	if err != nil {
		t.Fatal(err)
	}
	for _, name := range []string{workStatusBarName, homeStatusBarName} {
		if !declared.Elements[name] {
			t.Errorf("the status bar group %s is not a declared element", name)
		}
	}
}

package workbench

import "testing"

// The icon of a picker item draws in the view box of its icon, so a 24-unit tool icon fills the slot as a 16-unit plugin mark does; an item
// that names no box draws its icon in the 16-unit box of a plugin mark, the default bounds of pickerItemElement of the page.
func TestThePickerItemIconDrawsInTheBoxOfItsIcon(t *testing.T) {
	if got := (pickerItem{Icon: "<path/>", ViewBox: "0 0 24 24"}).iconBox(); got != "0 0 24 24" {
		t.Fatalf("the icon box of a 24-unit item is %q", got)
	}
	if got := (pickerItem{Icon: "<path/>"}).iconBox(); got != "0 0 16 16" {
		t.Fatalf("the icon box of an item of no box is %q", got)
	}
}

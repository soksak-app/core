//go:build windows && diagnostics

package windows

import (
	"testing"
)

// contract: platform.windows.input-source.identifier-names-its-profile
func TestTheIdentifierOfAnInputProfileNamesItsProfile(t *testing.T) {
	for _, role := range sourceRoles {
		profile, err := parseIdentifier(role.identifier)
		if err != nil {
			t.Fatalf("the identifier of %s: %v", role.name, err)
		}
		if back := profileIdentifier(profile.kind, profile.language, profile.class, profile.profile, profile.layout); back != role.identifier {
			t.Fatalf("the identifier of %s is %q, read back as %q", role.name, role.identifier, back)
		}
		if found, ok := roleOfIdentifier(role.identifier); !ok || found.name != role.name {
			t.Fatalf("the identifier of %s names the role %q", role.name, found.name)
		}
	}
	korean, _ := parseIdentifier(sourceRoles[1].identifier)
	if korean.kind != profileTypeInputProcessor || korean.language != 0x0412 || korean.class.Data1 != 0xA028AE76 ||
		korean.profile.Data4 != [8]byte{0x9C, 0x03, 0xC5, 0x68, 0xF2, 0x3C, 0x99, 0xA1} {
		t.Fatalf("the Korean profile reads as %+v", korean)
	}
	latin, _ := parseIdentifier(sourceRoles[0].identifier)
	if latin.kind != profileTypeKeyboardLayout || latin.language != 0x0409 || latin.layout != 0x04090409 {
		t.Fatalf("the Latin profile reads as %+v", latin)
	}
}

// contract: platform.windows.input-source.identifier-that-is-no-profile-is-refused
func TestAnIdentifierThatIsNoInputProfileIsRefused(t *testing.T) {
	for _, identifier := range []string{"", "layout:409:04090409", "layout:0409", "tip:0412:A028AE76:B5FE1F02",
		"tip:0412:A028AE76-01B1-46C2-99C4-ACD9858AE02F:B5FE1F02-D5F2-4445-9C03-C568F23C99AZ", "com.apple.keylayout.US"} {
		if _, err := parseIdentifier(identifier); err == nil || err.Error() != `"`+identifier+`" is no input profile of windows` {
			t.Fatalf("%q answered %v", identifier, err)
		}
	}
	if _, ok := roleOf("greek"); ok {
		t.Fatal("the role greek has an input source")
	}
	if _, ok := roleOfIdentifier("layout:0407:04070407"); ok {
		t.Fatal("the German layout has a role")
	}
}

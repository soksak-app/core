//go:build windows && diagnostics

package windows

// Reads and selects the keyboard input source through the input profiles of TSF, the input method framework of Windows: the
// profile manager (ITfInputProcessorProfileMgr) gives the active keyboard profile and activates a profile for the session, as the
// language switch of the taskbar does, and the profile activation sink of the UI thread (activity_observers.go) reports the profile
// that the thread adopted. An input method starts in the mode that it last had, so a selection of korean or japanese also opens the
// input method of the focus of the foreground window of the application in its native mode, through the default IME window of that
// focus, which answers WM_IME_CONTROL for another process as well. It is included only in diagnostic builds.

import (
	"errors"
	"fmt"
	"strconv"
	"strings"
	"unsafe"

	sys "golang.org/x/sys/windows"
)

var (
	imm32                    = sys.NewLazySystemDLL("imm32.dll")
	procImmGetDefaultIMEWnd  = imm32.NewProc("ImmGetDefaultIMEWnd")
	procSendInputMethodOrder = user32.NewProc("SendMessageW")
)

const profileTypeInputProcessor = 1 // TF_PROFILETYPE_INPUTPROCESSOR

const (
	tsfActivateProfile  = 3  // ITfInputProcessorProfileMgr::ActivateProfile
	tsfGetActiveProfile = 10 // ITfInputProcessorProfileMgr::GetActiveProfile

	profileForSession   = 0x20000000 // TF_IPPMF_FORSESSION
	profileAnyLanguage  = 0x4        // TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE
	wmIMEControl        = 0x0283     // WM_IME_CONTROL
	imcSetConversion    = 0x0002     // IMC_SETCONVERSIONMODE
	imcSetOpenStatus    = 0x0006     // IMC_SETOPENSTATUS
	conversionNative    = 0x0001     // IME_CMODE_NATIVE, Hangul for Korean and kana for Japanese
	conversionFullShape = 0x0008     // IME_CMODE_FULLSHAPE
	conversionRoman     = 0x0010     // IME_CMODE_ROMAN
)

var (
	clsidProfileManager  = sys.GUID{Data1: 0x33c53a50, Data2: 0xf456, Data3: 0x4884, Data4: [8]byte{0xb0, 0x49, 0x85, 0xfd, 0x64, 0x3e, 0xcf, 0xed}}
	iidProfileManagerTSF = sys.GUID{Data1: 0x71c6e74c, Data2: 0x0f28, Data3: 0x11d8, Data4: [8]byte{0xa8, 0x2a, 0x00, 0x06, 0x5b, 0x84, 0x43, 0x5c}}
	categoryKeyboardTip  = sys.GUID{Data1: 0x34745c63, Data2: 0xb2f0, Data3: 0x4784, Data4: [8]byte{0x8b, 0x67, 0x5e, 0x12, 0xc8, 0x70, 0x1a, 0x31}}
)

// sourceProfile is TF_INPUTPROCESSORPROFILE.
type sourceProfile struct {
	kind                  uint32
	language              uint16
	class, profile, catID sys.GUID
	substitute            uintptr
	capabilities          uint32
	layout                uintptr
	flags                 uint32
}

// sourceRole is the input source of a role: its profile and the conversion mode that its input method composes in, 0 for a
// keyboard layout, which has no input method.
type sourceRole struct {
	name       string
	identifier string
	conversion uintptr
}

// sourceRoles are the input sources of the roles of diagnostics.input.source: the keyboard layout of the United States, the
// Microsoft IME of Korean, whose default layout is the 2-set layout, in Hangul mode, and the Microsoft IME of Japanese in hiragana
// mode with romaji input.
var sourceRoles = []sourceRole{
	{"latin", "layout:0409:04090409", 0},
	{"korean", "tip:0412:A028AE76-01B1-46C2-99C4-ACD9858AE02F:B5FE1F02-D5F2-4445-9C03-C568F23C99A1", conversionNative},
	{"japanese", "tip:0411:03B5835F-F03C-411B-9CE2-AA23E1171E36:A76C93D9-5523-4E90-AAFA-4DB112F9AC76",
		conversionNative | conversionFullShape | conversionRoman},
}

// roleOf is the input source of the role name, or false.
func roleOf(name string) (sourceRole, bool) {
	for _, role := range sourceRoles {
		if role.name == name {
			return role, true
		}
	}
	return sourceRole{}, false
}

// roleOfIdentifier is the role whose input source has identifier, or false.
func roleOfIdentifier(identifier string) (sourceRole, bool) {
	for _, role := range sourceRoles {
		if role.identifier == identifier {
			return role, true
		}
	}
	return sourceRole{}, false
}

// parseGUID reads a GUID in the digits of guidText.
func parseGUID(text string) (sys.GUID, error) {
	parts := strings.Split(text, "-")
	if len(parts) != 5 || len(parts[0]) != 8 || len(parts[1]) != 4 || len(parts[2]) != 4 || len(parts[3]) != 4 || len(parts[4]) != 12 {
		return sys.GUID{}, fmt.Errorf("%q is no GUID", text)
	}
	tail, err := strconv.ParseUint(parts[3]+parts[4], 16, 64)
	if err != nil {
		return sys.GUID{}, fmt.Errorf("%q is no GUID", text)
	}
	first, err1 := strconv.ParseUint(parts[0], 16, 32)
	second, err2 := strconv.ParseUint(parts[1], 16, 16)
	third, err3 := strconv.ParseUint(parts[2], 16, 16)
	if err1 != nil || err2 != nil || err3 != nil {
		return sys.GUID{}, fmt.Errorf("%q is no GUID", text)
	}
	id := sys.GUID{Data1: uint32(first), Data2: uint16(second), Data3: uint16(third)}
	for i := range id.Data4 {
		id.Data4[i] = byte(tail >> (56 - 8*i))
	}
	return id, nil
}

// parseIdentifier reads the profile of an identifier that profileIdentifier wrote.
func parseIdentifier(identifier string) (sourceProfile, error) {
	parts := strings.Split(identifier, ":")
	refused := fmt.Errorf("%q is no input profile of windows", identifier)
	switch {
	case len(parts) == 3 && parts[0] == "layout":
		language, err := strconv.ParseUint(parts[1], 16, 16)
		layout, err2 := strconv.ParseUint(parts[2], 16, 32)
		if err != nil || err2 != nil || len(parts[1]) != 4 || len(parts[2]) != 8 {
			return sourceProfile{}, refused
		}
		return sourceProfile{kind: profileTypeKeyboardLayout, language: uint16(language), layout: uintptr(layout)}, nil
	case len(parts) == 4 && parts[0] == "tip":
		language, err := strconv.ParseUint(parts[1], 16, 16)
		class, err2 := parseGUID(parts[2])
		profile, err3 := parseGUID(parts[3])
		if err != nil || err2 != nil || err3 != nil || len(parts[1]) != 4 {
			return sourceProfile{}, refused
		}
		return sourceProfile{kind: profileTypeInputProcessor, language: uint16(language), class: class, profile: profile}, nil
	}
	return sourceProfile{}, refused
}

// profileManagerTSF creates the profile manager of TSF. Call it on the UI thread and release it after use.
func profileManagerTSF() (uintptr, error) {
	var manager uintptr
	// silent: CoCreateInstance reports its failure in the HRESULT that it returns, which is checked, and not through GetLastError.
	result, _, _ := procCoCreateInstance.Call(uintptr(unsafe.Pointer(&clsidProfileManager)), 0, classContextInProcess,
		uintptr(unsafe.Pointer(&iidProfileManagerTSF)), uintptr(unsafe.Pointer(&manager)))
	if failedResult(result) {
		return 0, resultError("CoCreateInstance of the TSF profile manager", result)
	}
	return manager, nil
}

// activeIdentifier is the identifier of the active keyboard profile of the UI thread.
func activeIdentifier() (string, error) {
	manager, err := profileManagerTSF()
	if err != nil {
		return "", err
	}
	defer comCall(manager, slotRelease)
	var active sourceProfile
	if result := comCall(manager, tsfGetActiveProfile, uintptr(unsafe.Pointer(&categoryKeyboardTip)), uintptr(unsafe.Pointer(&active))); failedResult(result) {
		return "", resultError("GetActiveProfile of the keyboard", result)
	}
	return profileIdentifier(active.kind, active.language, active.class, active.profile, active.layout), nil
}

// InputSource returns the role of the active keyboard profile, "" for a profile without a role, and its identifier. Call it on the
// UI thread.
func (implementation) InputSource() (string, string, error) {
	identifier, err := activeIdentifier()
	if err != nil {
		return "", "", err
	}
	// default: a profile without a role has the empty role name.
	role, _ := roleOfIdentifier(identifier)
	return role.name, identifier, nil
}

// sourceWait is a selection that waits for the profile activation sink to report its profile.
type sourceWait struct {
	identifier string
	conversion uintptr
	adopted    func(error)
}

// sourceWaits are the selections that wait. Only the UI thread reads and changes them.
var sourceWaits []*sourceWait

// profileAdopted answers the selections that wait for identifier, which the UI thread adopted.
func profileAdopted(identifier string) {
	kept := sourceWaits[:0]
	var answered []*sourceWait
	for _, wait := range sourceWaits {
		if wait.identifier == identifier {
			answered = append(answered, wait)
		} else {
			kept = append(kept, wait)
		}
	}
	sourceWaits = kept
	for _, wait := range answered {
		wait.adopted(openInputMethod(wait.conversion))
	}
}

// openInputMethod opens the input method of the focus of the foreground window of the application in conversion, through the
// default IME window of that focus. A keyboard layout (conversion 0) and an application without the foreground have no input method
// to open: the selection then completes with the global selection.
func openInputMethod(conversion uintptr) error {
	if conversion == 0 {
		return nil
	}
	foreground := sys.GetForegroundWindow()
	var process uint32
	thread, err := sys.GetWindowThreadProcessId(foreground, &process)
	if foreground == 0 || err != nil || process != sys.GetCurrentProcessId() {
		return nil
	}
	info := sys.GUIThreadInfo{}
	info.Size = uint32(unsafe.Sizeof(info))
	if err := sys.GetGUIThreadInfo(thread, &info); err != nil {
		return fmt.Errorf("the focus of the foreground window %#x: %w", foreground, err)
	}
	if info.Focus == 0 {
		return nil
	}
	window, _, err := procImmGetDefaultIMEWnd.Call(uintptr(info.Focus))
	if window == 0 {
		return fmt.Errorf("the default IME window of the focus %#x: %w", info.Focus, err)
	}
	// An input method answers IMC_SETOPENSTATUS and IMC_SETCONVERSIONMODE of WM_IME_CONTROL with 0 when it made the change, also for
	// the value that it already has, and with another value when it refused it.
	order := func(command uintptr, name string, value uintptr) error {
		// default: SendMessageW sets no error that GetLastError reads for a message that the window answered, so its value is the answer.
		if answer, _, _ := procSendInputMethodOrder.Call(window, wmIMEControl, command, value); answer != 0 {
			return fmt.Errorf("the input method of the focus %#x refused %s %#x: it answered %d", info.Focus, name, value, int(answer))
		}
		return nil
	}
	if err := order(imcSetOpenStatus, "IMC_SETOPENSTATUS", 1); err != nil {
		return err
	}
	return order(imcSetConversion, "IMC_SETCONVERSIONMODE", conversion)
}

// selectSource activates the profile of identifier for the session and answers adopted when the UI thread adopted it. Call it on
// the UI thread.
func selectSource(identifier string, conversion uintptr, adopted func(error)) func(string) {
	profile, err := parseIdentifier(identifier)
	if err != nil {
		adopted(err)
		return func(string) {}
	}
	current, err := activeIdentifier()
	if err != nil {
		adopted(err)
		return func(string) {}
	}
	if current == identifier {
		adopted(openInputMethod(conversion))
		return func(string) {}
	}
	if profileActivated == nil {
		profileActivated = profileAdopted
	}
	wait := &sourceWait{identifier: identifier, conversion: conversion, adopted: adopted}
	// The sink may report the activation inside ActivateProfile, so the wait is registered before the call.
	sourceWaits = append(sourceWaits, wait)
	manager, err := profileManagerTSF()
	if err == nil {
		defer comCall(manager, slotRelease)
		if result := comCall(manager, tsfActivateProfile, uintptr(profile.kind), uintptr(profile.language),
			uintptr(unsafe.Pointer(&profile.class)), uintptr(unsafe.Pointer(&profile.profile)), profile.layout,
			profileForSession|profileAnyLanguage); failedResult(result) {
			err = resultError("ActivateProfile of "+identifier, result)
		}
	}
	if err != nil {
		if dropWait(wait) {
			adopted(err)
		}
		return func(string) {}
	}
	return func(reason string) {
		if !dropWait(wait) {
			return
		}
		held, err := activeIdentifier()
		if err != nil {
			held = err.Error()
		}
		adopted(fmt.Errorf("the key view's text input context holds %s, not %s, before %s", held, identifier, reason))
	}
}

// dropWait removes wait, and tells whether it still waited.
func dropWait(wait *sourceWait) bool {
	for i, each := range sourceWaits {
		if each == wait {
			sourceWaits = append(sourceWaits[:i], sourceWaits[i+1:]...)
			return true
		}
	}
	return false
}

// SelectInputSource selects the input source of role and answers adopted when the UI thread adopted it. Call it on the UI thread.
func (implementation) SelectInputSource(role string, adopted func(error)) func(string) {
	if adopted == nil {
		panic("input source selection requires an adoption callback")
	}
	source, ok := roleOf(role)
	if !ok {
		adopted(fmt.Errorf("the input source role %q has no input source on windows", role))
		return func(string) {}
	}
	return selectSource(source.identifier, source.conversion, adopted)
}

// RestoreInputSource selects the input source whose identifier is source, with the conversion mode of its role, and answers adopted
// as SelectInputSource does. Call it on the UI thread.
func (implementation) RestoreInputSource(source string, adopted func(error)) func(string) {
	if adopted == nil {
		panic("input source selection requires an adoption callback")
	}
	if source == "" {
		adopted(errors.New("input source identifier is empty"))
		return func(string) {}
	}
	// default: a source without a role has no input method to open.
	role, _ := roleOfIdentifier(source)
	return selectSource(source, role.conversion, adopted)
}

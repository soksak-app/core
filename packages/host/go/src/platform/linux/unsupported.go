//go:build linux

package linux

import (
	"fmt"
	"os"
	"os/exec"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// unsupported returns the error for the operation name, which is not implemented on Linux.
func unsupported(name string) error {
	return fmt.Errorf("%s is not implemented on linux", name)
}

// unreachable fails in an operation that has no error result. Such an operation takes an object that only an operation of this
// file makes (a web view, a document, an image, a surface host or a shape), and that operation returns the not implemented error,
// so this operation is not called. If it is called, that contract is broken, so it stops with an error that names the operation.
func unreachable(name string) {
	panic(unsupported(name))
}

func (implementation) Fullscreen(platform.Window, bool, func(platform.FullscreenResult, string)) error {
	return unsupported("full screen")
}

func (implementation) HoldDialogs(platform.Window, func(uint64, string)) (unsafe.Pointer, error) {
	return nil, unsupported("dialog hold")
}

func (implementation) ReleaseDialogs(unsafe.Pointer) {}

func (implementation) AnswerDialog(_ uint64, _ []string, _ bool, answered func(string)) {
	answered(unsupported("dialog answer").Error())
}

func (implementation) CollectGarbage(unsafe.Pointer) error {
	return unsupported("JavaScript garbage collection")
}

func (implementation) ClipboardRead(string) (platform.ClipboardValue, error) {
	return platform.ClipboardValue{}, unsupported("clipboard read")
}
func (implementation) ClipboardWriteText(string) error { return unsupported("clipboard text write") }
func (implementation) OpenLink(string) error           { return unsupported("link open") }

func (implementation) WindowHit(platform.Window, float64, float64) (string, error) {
	return "", unsupported("window hit testing")
}

func (implementation) MoveWindow(platform.Window, float64, float64) error {
	return unsupported("window placement")
}

func (implementation) RaiseWindow(platform.Window) error {
	return unsupported("window raise")
}

func (implementation) LowerWindow(platform.Window) error {
	return unsupported("window lower")
}

func (implementation) Screens() (string, error) {
	return "", unsupported("display list")
}

func (implementation) DockItems() (string, error) {
	return "", unsupported("Dock menu")
}

func (implementation) MenuItems() (string, error) {
	return "", unsupported("application menu")
}

func (implementation) OSVersion() (string, error) {
	return "", unsupported("operating system version")
}

func (implementation) MenuSelect(platform.Window, string, string) error {
	return unsupported("application menu")
}

func (implementation) MainWindow() (platform.Window, error) {
	return 0, unsupported("main window")
}

func (implementation) DockSelect(string) error {
	return unsupported("Dock menu")
}

func (implementation) CreateWebview(platform.Window, platform.WebviewOptions) (unsafe.Pointer, error) {
	return nil, unsupported("native webview")
}

func (implementation) NavigateWebview(unsafe.Pointer, string) bool {
	unreachable("native webview navigation")
	return false
}

func (implementation) SetWebviewBounds(unsafe.Pointer, float64, float64, float64, float64) {
	unreachable("native webview bounds")
}

func (implementation) SetWebviewHidden(unsafe.Pointer, bool) {
	unreachable("native webview visibility")
}

func (implementation) SetWebviewBackground(unsafe.Pointer, bool) {
	unreachable("native webview background")
}

func (implementation) EvaluateScript(unsafe.Pointer, string) {
	unreachable("native webview script evaluation")
}

func (implementation) CreateDocument(unsafe.Pointer, platform.DocumentOptions, func(string)) (unsafe.Pointer, error) {
	return nil, unsupported("document view")
}

func (implementation) SetViewMessage(unsafe.Pointer, func(string)) error {
	return unsupported("view channel")
}

func (implementation) SetViewEnded(unsafe.Pointer, func()) error {
	return unsupported("view channel")
}

func (implementation) SetViewResponsiveness(unsafe.Pointer, func(bool)) error {
	return unsupported("view channel")
}

func (implementation) TakeDocumentBinary(unsafe.Pointer, string) ([]byte, error) {
	return nil, unsupported("document region")
}

func (implementation) PutDocumentBinary(unsafe.Pointer, []byte, string) (string, error) {
	return "", unsupported("document region")
}

func (implementation) AddDocumentScript(unsafe.Pointer, string) error {
	return unsupported("view channel")
}

func (implementation) SetDocumentEvent(unsafe.Pointer, func(string)) error {
	return unsupported("document events")
}

func (implementation) SetDocumentMessage(unsafe.Pointer, func(string)) error {
	return unsupported("document messages")
}

func (implementation) SetDocumentStream(unsafe.Pointer, func(string)) error {
	return unsupported("document streams")
}

func (implementation) SetDocumentStreamOn(unsafe.Pointer, string, bool) bool {
	unreachable("document streams")
	return false
}

func (implementation) AckDocumentStream(unsafe.Pointer, uint64) bool {
	unreachable("document streams")
	return false
}

func (implementation) PostDocument(unsafe.Pointer, string) bool {
	unreachable("document messages")
	return false
}

func (implementation) LoadDocument(unsafe.Pointer, string) bool {
	unreachable("document navigation")
	return false
}

func (implementation) ZoomDocument(unsafe.Pointer, float64) bool {
	unreachable("document zoom")
	return false
}

func (implementation) GoDocument(unsafe.Pointer, int, int) bool {
	unreachable("document history")
	return false
}

func (implementation) QueryDocument(unsafe.Pointer, func(string)) {
	unreachable("document query")
}

func (implementation) BoxDocument(unsafe.Pointer, string, string, func(string)) {
	unreachable("document boxes")
}

func (implementation) CaptureDocument(unsafe.Pointer, string, string, func(string)) {
	unreachable("document capture")
}

func (implementation) DocumentInteractionState(unsafe.Pointer) (string, bool) {
	unreachable("document interaction state")
	return "", false
}

func (implementation) RestoreDocument(unsafe.Pointer, string) error {
	return unsupported("document restore")
}

func (implementation) PlaceDocument(unsafe.Pointer, float64, float64, float64, float64, bool) {
	unreachable("document placement")
}

func (implementation) SetDocumentBackground(unsafe.Pointer, bool) {
	unreachable("document background")
}

func (implementation) SetDocumentAppearance(unsafe.Pointer, bool) {
	unreachable("document appearance")
}

func (implementation) SetDocumentViewportMarker(unsafe.Pointer, bool) ([3]uint8, float64, error) {
	return [3]uint8{}, 0, unsupported("native document viewport marker")
}

func (implementation) DrawDocumentsCovered(unsafe.Pointer, bool) error {
	return unsupported("covered drawing of document regions")
}

func (implementation) CloseDocument(unsafe.Pointer) {
	unreachable("document removal")
}

func (implementation) CloseWebview(unsafe.Pointer) {
	unreachable("native webview close")
}

func (implementation) NativeView(platform.Window) unsafe.Pointer {
	unreachable("native view")
	return nil
}

func (implementation) RetainView(unsafe.Pointer) {
	unreachable("view retention")
}

func (implementation) ReleaseView(unsafe.Pointer) {
	unreachable("view retention")
}

func (implementation) CreateSurface(platform.Window) (unsafe.Pointer, error) {
	return nil, unsupported("surface host")
}

func (implementation) CloseSurface(unsafe.Pointer) {
	unreachable("surface host removal")
}

func (implementation) MarkDialogSurface(unsafe.Pointer) error {
	return unsupported("dialog surface host")
}

func (implementation) SetSurfaceBounds(unsafe.Pointer, float64, float64, float64, float64) {
	unreachable("surface host placement")
}

func (implementation) SurfaceFrame(unsafe.Pointer) platform.Rect {
	unreachable("surface host frame")
	return platform.Rect{}
}

func (implementation) SetSurfaceClip(unsafe.Pointer, bool, float64, float64, float64, float64) {
	unreachable("surface host clip")
}

func (implementation) SetSurfaceHiddenHandle(unsafe.Pointer, bool) {
	unreachable("surface visibility")
}

func (implementation) FocusSurface(unsafe.Pointer) {
	unreachable("surface keyboard")
}

func (implementation) FocusSurfaceForRegion(unsafe.Pointer) {
	unreachable("surface keyboard")
}

func (implementation) SetSurfaceAlphaHandle(unsafe.Pointer, float64) {
	unreachable("surface opacity")
}

func (implementation) SetWindowOverlays(unsafe.Pointer, []platform.WindowOverlay) error {
	return unsupported("window DOM overlays")
}

func (implementation) SetSurfaceOverlays(unsafe.Pointer, []platform.DOMOverlay) {
	unreachable("surface DOM overlays")
}

func (implementation) ConfigureModal(unsafe.Pointer, string, float64) {
	unreachable("modal configuration")
}

func (implementation) FocusModal(unsafe.Pointer, bool) {
	unreachable("modal focus")
}

func (implementation) AlignRect(platform.Window, platform.Rect) (platform.Rect, float64, error) {
	return platform.Rect{}, 0, unsupported("pixel alignment")
}

func (implementation) CreateShape(platform.Window, float64, float64, float64, float64) (unsafe.Pointer, error) {
	return nil, unsupported("native shapes")
}

func (implementation) SetShapeFrame(unsafe.Pointer, float64, float64, float64, float64) {
	unreachable("native shape frame")
}

func (implementation) SetShapeStyle(unsafe.Pointer, float64, float64, [4]float64, [4]float64) {
	unreachable("native shape style")
}

func (implementation) RaiseShape(unsafe.Pointer) {
	unreachable("native shape raise")
}

func (implementation) DestroyShape(unsafe.Pointer) {
	unreachable("native shape destroy")
}

func (implementation) WaitServiceProcessEnd(int, <-chan struct{}) (bool, error) {
	return false, unsupported("service process wait")
}

func (implementation) NewProcessGroup(*exec.Cmd) error {
	return unsupported("new process group")
}

func (implementation) EndProcessGroup(int) error {
	return unsupported("process group end")
}

func (implementation) TerminateProcessGroup(int) error {
	return unsupported("process group termination")
}

func (implementation) WaitProcessExit(int) error {
	return unsupported("process exit wait")
}

func (implementation) CreateImage(unsafe.Pointer, string, func(string), func(uint64, uint64, int)) (unsafe.Pointer, error) {
	return nil, unsupported("image view")
}

func (implementation) PlaceImage(unsafe.Pointer, float64, float64, float64, float64, bool) {
	unreachable("image placement")
}

func (implementation) SurfacePlacedImage(unsafe.Pointer) bool {
	unreachable("image surface placement")
	return false
}

func (implementation) RasterImage(unsafe.Pointer) (int, int, float64, bool) {
	unreachable("image raster geometry")
	return 0, 0, 0, false
}

func (implementation) PresentImage(unsafe.Pointer, uint32, [16]byte, float64, float64, float64, uint64, uint64, int) error {
	return unsupported("image presentation")
}

func (implementation) FocusImage(unsafe.Pointer) {
	unreachable("image focus")
}

func (implementation) CaretImage(unsafe.Pointer, float64, float64, float64, float64) {
	unreachable("image caret")
}

func (implementation) TextImage(unsafe.Pointer, string) {
	unreachable("image text")
}

func (implementation) SetImageBackground(unsafe.Pointer, bool) {
	unreachable("image background")
}

func (implementation) FactsImage(unsafe.Pointer) (string, error) {
	return "", unsupported("image facts")
}

func (implementation) CloseImage(unsafe.Pointer) {
	unreachable("image removal")
}

func (implementation) WantImageFrame(unsafe.Pointer) error {
	return unsupported("image frame request")
}

func (implementation) WindowRefreshRate(platform.Window) (*int, error) {
	return nil, unsupported("window refresh rate")
}

func (implementation) WindowContentSize(platform.Window) (float64, float64, error) {
	return 0, 0, unsupported("window content size")
}

func (implementation) WindowColorSpace(platform.Window) (string, error) {
	return "", unsupported("window color space")
}

func (implementation) ProcessFootprint(int) (platform.ProcessFootprint, error) {
	return platform.ProcessFootprint{}, unsupported("process footprint")
}

func (implementation) SecretSet(string, string, []byte) error {
	return unsupported("secret store")
}

func (implementation) SecretGet(string, string) ([]byte, bool, error) {
	return nil, false, unsupported("secret store")
}

func (implementation) SecretDelete(string, string) error {
	return unsupported("secret store")
}

func (implementation) SampleThreads(string) error {
	return unsupported("thread sampling")
}

func (implementation) WatchInput(platform.Window, platform.Input) (uintptr, error) {
	return 0, unsupported("surface input watch")
}

func (implementation) UnwatchInput(uintptr) {
	unreachable("surface input watch end")
}

func (implementation) InjectText(platform.Window, int, string, int, int, int, int) (platform.PointerResult, error) {
	return platform.PointerRejected, unsupported("text input")
}

// directoryIdentityForm names the absence of an identity: no Linux function of this module gives one.
const directoryIdentityForm = "no directory identity on linux"

func (implementation) DirectoryIdentityForm() string { return directoryIdentityForm }

// ValidDirectoryIdentity answers that no identity is valid, because DirectoryIdentity gives none on Linux.
func (implementation) ValidDirectoryIdentity(string) bool { return false }

func (implementation) DirectoryIdentity(string, os.FileInfo) (string, error) {
	return "", unsupported("directory identity")
}

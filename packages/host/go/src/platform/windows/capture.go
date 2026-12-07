//go:build windows && diagnostics

package windows

// The window numbers and the stills of the diagnostics on Windows (docs/spec/endpoint.md, diagnostics.capture.still). A still is the
// picture of a window and of the windows that it owns that the desktop window manager composed, with their frames and their child
// windows (the WebView2), at device-pixel resolution, and without the windows of other applications over them, also while those
// windows cover them. The module takes it through Windows.Graphics.Capture, the interface of Windows that captures a window as the
// desktop window manager composes it: a capture item of each window (IGraphicsCaptureItemInterop.CreateForWindow), a free-threaded
// frame pool and a capture session. The desktop window manager delivers a frame of a window each time it composes a new picture of
// the window, and the session keeps the newest one: the window shows that frame from its composition until the next frame, so a
// still that reads the newest frame holds what the window showed at its request. The windows of a still are drawn into one picture
// in their order on the screen (capture_frame.go). Windows.Graphics.Capture takes only the windows that the task switcher lists, so a
// window that another window owns, such as a dialog over it, is drawn by PrintWindow with PW_RENDERFULLCONTENT (framedWindow,
// printedPicture).
//
// Windows.Graphics.Capture is a Windows Runtime interface. No maintained Go library calls it: golang.org/x/sys/windows and go-ole give
// COM and IInspectable but no projection of Windows.Graphics.Capture and no Direct3D 11, so the module activates the classes through
// RoGetActivationFactory and calls the slots of their interfaces, whose order and identifiers come from the Windows metadata
// (Windows.Graphics.Capture.winmd, windows.graphics.capture.interop.h, windows.graphics.directx.direct3d11.interop.h, d3d11.h), as
// the notifications do (notifications.go).
//
// The capture needs Windows 10 version 2004 (build 19041): CreateForWindow came with version 1903, and from version 2004 the session
// leaves the pointer out of its frames (IsCursorCaptureEnabled). From Windows 10 build 20348, the version of Windows 11, the session
// also draws no border around the captured window on the screen (IsBorderRequired); before it the system draws a yellow border around
// the window on the screen while the session runs, which the frames do not hold.

import (
	"errors"
	"fmt"
	"os"
	"runtime"
	"sync"
	"syscall"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	sys "golang.org/x/sys/windows"
)

var (
	d3d11                                    = sys.NewLazySystemDLL("d3d11.dll")
	procD3D11CreateDevice                    = d3d11.NewProc("D3D11CreateDevice")
	procCreateDirect3D11DeviceFromDXGIDevice = d3d11.NewProc("CreateDirect3D11DeviceFromDXGIDevice")
	procCreateDCW                            = gdi32.NewProc("CreateDCW")
	procDeleteDC                             = gdi32.NewProc("DeleteDC")
	procGetICMProfileW                       = gdi32.NewProc("GetICMProfileW")
	procSetThreadDpiAwarenessContext         = user32.NewProc("SetThreadDpiAwarenessContext")
	procPrintWindow                          = user32.NewProc("PrintWindow")
	procSetLastError                         = kernel32.NewProc("SetLastError")
	procCreateCompatibleDC                   = gdi32.NewProc("CreateCompatibleDC")
	procCreateDIBSection                     = gdi32.NewProc("CreateDIBSection")
	procSelectObject                         = gdi32.NewProc("SelectObject")
)

// printWindowRenderFullContent is PW_RENDERFULLCONTENT, and wsExAppWindow is WS_EX_APPWINDOW.
const (
	printWindowRenderFullContent = 2
	wsExAppWindow                = 0x00040000
)

// dpiAwarenessPerMonitorV2 is DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, the handle -4.
const dpiAwarenessPerMonitorV2 = ^uintptr(3)

// The classes and the interfaces of Windows.Graphics.Capture, of its interoperation with Win32 and of Direct3D 11 that the module
// uses. The two event handlers are TypedEventHandler<Direct3D11CaptureFramePool, Object> and TypedEventHandler<GraphicsCaptureItem,
// Object>, whose identifiers the Windows Runtime derives from their signatures.
var (
	classGraphicsCaptureItem          = "Windows.Graphics.Capture.GraphicsCaptureItem"
	classDirect3D11CaptureFramePool   = "Windows.Graphics.Capture.Direct3D11CaptureFramePool"
	iidGraphicsCaptureItemInterop     = sys.GUID{Data1: 0x3628e81b, Data2: 0x3cac, Data3: 0x4c60, Data4: [8]byte{0xb7, 0xf4, 0x23, 0xce, 0x0e, 0x0c, 0x33, 0x56}}
	iidGraphicsCaptureItem            = sys.GUID{Data1: 0x79c3f95b, Data2: 0x31f7, Data3: 0x4ec2, Data4: [8]byte{0xa4, 0x64, 0x63, 0x2e, 0xf5, 0xd3, 0x07, 0x60}}
	iidFramePoolStatics2              = sys.GUID{Data1: 0x589b103f, Data2: 0x6bbc, Data3: 0x5df5, Data4: [8]byte{0xa9, 0x91, 0x02, 0xe2, 0x8b, 0x3b, 0x66, 0xd5}}
	iidCaptureSession2                = sys.GUID{Data1: 0x2c39ae40, Data2: 0x7d2e, Data3: 0x5044, Data4: [8]byte{0x80, 0x4e, 0x8b, 0x67, 0x99, 0xd4, 0xcf, 0x9e}}
	iidCaptureSession3                = sys.GUID{Data1: 0xf2cdd966, Data2: 0x22ae, Data3: 0x5ea1, Data4: [8]byte{0x95, 0x96, 0x3a, 0x28, 0x93, 0x44, 0xc3, 0xbe}}
	iidClosable                       = sys.GUID{Data1: 0x30d5a829, Data2: 0x7fa4, Data3: 0x4026, Data4: [8]byte{0x83, 0xbb, 0xd7, 0x5b, 0xae, 0x4e, 0xa9, 0x9e}}
	iidDirect3DDxgiInterfaceAccess    = sys.GUID{Data1: 0xa9b3d012, Data2: 0x3df2, Data3: 0x4ee3, Data4: [8]byte{0xb8, 0xd1, 0x86, 0x95, 0xf4, 0x57, 0xd3, 0xc1}}
	iidTexture2D                      = sys.GUID{Data1: 0x6f15aaf2, Data2: 0xd208, Data3: 0x4e89, Data4: [8]byte{0x9a, 0xb4, 0x48, 0x95, 0x35, 0xd3, 0x4f, 0x9c}}
	iidDXGIDevice                     = sys.GUID{Data1: 0x54ec77fa, Data2: 0x1377, Data3: 0x44e6, Data4: [8]byte{0x8c, 0x32, 0x88, 0xfd, 0x5f, 0x44, 0xc8, 0x4c}}
	iidDirect3DDevice                 = sys.GUID{Data1: 0xa37624ab, Data2: 0x8d5f, Data3: 0x4650, Data4: [8]byte{0x9d, 0x3e, 0x9e, 0xae, 0x3d, 0x9b, 0xc6, 0x70}}
	iidFramePoolFrameArrivedHandler   = sys.GUID{Data1: 0x51a947f7, Data2: 0x79cf, Data3: 0x5a3e, Data4: [8]byte{0xa3, 0xa5, 0x12, 0x89, 0xcf, 0xa6, 0xdf, 0xe8}}
	iidGraphicsCaptureItemClosedEvent = sys.GUID{Data1: 0xe9c610c0, Data2: 0xa68c, Data3: 0x5bd9, Data4: [8]byte{0x80, 0x21, 0x85, 0x89, 0x34, 0x6e, 0xee, 0xe2}}
)

// The vtable slots of the interfaces (after the three slots of IUnknown or the six slots of IInspectable), the values of Direct3D 11
// and of DXGI that the module passes, and the attribute of the frame bounds of the desktop window manager.
const (
	interopCreateForWindow          = 3
	itemSize                        = 7
	itemAddClosed                   = 8
	itemRemoveClosed                = 9
	framePoolStaticsCreateFree      = 6
	framePoolRecreate               = 6
	framePoolTryGetNextFrame        = 7
	framePoolAddFrameArrived        = 8
	framePoolRemoveFrameArrived     = 9
	framePoolCreateCaptureSession   = 10
	frameSurface                    = 6
	frameContentSize                = 8
	sessionStartCapture             = 6
	session2PutCursorCaptureEnable  = 7
	session3PutBorderRequired       = 7
	closableClose                   = 6
	dxgiInterfaceAccessGetInterface = 3
	deviceCreateTexture2D           = 5
	contextMap                      = 14
	contextUnmap                    = 15
	contextCopyResource             = 47
	texture2DGetDesc                = 10

	d3dDriverTypeHardware    = 1
	d3d11CreateDeviceBGRA    = 0x20
	d3d11SDKVersion          = 7
	d3d11UsageStaging        = 3
	d3d11CPUAccessRead       = 0x20000
	d3d11MapRead             = 1
	pixelFormatB8G8R8A8      = 87 // DXGI_FORMAT_B8G8R8A8_UNORM and DirectXPixelFormat.B8G8R8A8UIntNormalized
	framePoolBuffers         = 2
	dwmwaExtendedFrameBounds = 9
	ownerChainLimit          = 64
)

// textureDesc is a D3D11_TEXTURE2D_DESC.
type textureDesc struct {
	width, height, mipLevels, arraySize, format uint32
	sampleCount, sampleQuality                  uint32
	usage, bindFlags, cpuAccessFlags, miscFlags uint32
}

// mappedSubresource is a D3D11_MAPPED_SUBRESOURCE.
type mappedSubresource struct {
	data                 uintptr
	rowPitch, depthPitch uint32
}

// sizeInt32 is a Windows.Graphics.SizeInt32. A call passes it by value as one 64-bit register, its width in the low half.
type sizeInt32 struct{ width, height int32 }

func (s sizeInt32) register() uintptr {
	return uintptr(uint32(s.width)) | uintptr(uint32(s.height))<<32
}

// release releases one reference of a COM object; an object of 0 is none.
func release(object uintptr) {
	if object != 0 {
		// default: Release answers the count of the references left, which tells nothing to the caller.
		comCall(object, slotRelease)
	}
}

// closeObject closes a Windows Runtime object through IClosable.
func closeObject(object uintptr, name string) error {
	closable, err := queryInterface(object, &iidClosable, name+" IClosable")
	if err != nil {
		return err
	}
	defer release(closable)
	if result := comCall(closable, closableClose); failedResult(result) {
		return resultError(name+" Close", result)
	}
	return nil
}

// captureDevice is the Direct3D 11 device of the frames of a still or of a recording, with its immediate context and the Windows
// Runtime device that the frame pools take. The immediate context runs one call at a time, so mu guards each use of it.
type captureDevice struct {
	mu                       sync.Mutex
	device, context, runtime uintptr
}

// newCaptureDevice creates a hardware device that supports BGRA surfaces, which Windows.Graphics.Capture needs.
func newCaptureDevice() (*captureDevice, error) {
	d := &captureDevice{}
	// default: D3D11CreateDevice reports its failure in the HRESULT that it returns, not through GetLastError.
	result, _, _ := procD3D11CreateDevice.Call(0, d3dDriverTypeHardware, 0, d3d11CreateDeviceBGRA, 0, 0, d3d11SDKVersion,
		uintptr(unsafe.Pointer(&d.device)), 0, uintptr(unsafe.Pointer(&d.context)))
	if failedResult(result) {
		return nil, resultError("D3D11CreateDevice", result)
	}
	dxgi, err := queryInterface(d.device, &iidDXGIDevice, "IDXGIDevice")
	if err != nil {
		d.release()
		return nil, err
	}
	defer release(dxgi)
	var inspectable uintptr
	// default: the function reports its failure in the HRESULT that it returns, not through GetLastError.
	if result, _, _ := procCreateDirect3D11DeviceFromDXGIDevice.Call(dxgi, uintptr(unsafe.Pointer(&inspectable))); failedResult(result) {
		d.release()
		return nil, resultError("CreateDirect3D11DeviceFromDXGIDevice", result)
	}
	defer release(inspectable)
	if d.runtime, err = queryInterface(inspectable, &iidDirect3DDevice, "IDirect3DDevice"); err != nil {
		d.release()
		return nil, err
	}
	return d, nil
}

func (d *captureDevice) release() {
	release(d.runtime)
	release(d.context)
	release(d.device)
}

// read copies the top left width × height pixels of texture, a B8G8R8A8 frame of a capture, through a staging texture that the
// processor reads.
func (d *captureDevice) read(texture uintptr, width, height int) (stillImage, error) {
	var desc textureDesc
	// default: GetDesc returns nothing.
	comCall(texture, texture2DGetDesc, uintptr(unsafe.Pointer(&desc)))
	if desc.format != pixelFormatB8G8R8A8 {
		return stillImage{}, fmt.Errorf("the frame has the DXGI format %d, not B8G8R8A8_UNORM", desc.format)
	}
	width, height = min(width, int(desc.width)), min(height, int(desc.height))
	if width <= 0 || height <= 0 {
		return stillImage{}, fmt.Errorf("the frame holds no pixel (%d × %d)", width, height)
	}
	staging := textureDesc{width: desc.width, height: desc.height, mipLevels: 1, arraySize: 1, format: desc.format, sampleCount: 1,
		usage: d3d11UsageStaging, cpuAccessFlags: d3d11CPUAccessRead}
	d.mu.Lock()
	defer d.mu.Unlock()
	var copied uintptr
	if result := comCall(d.device, deviceCreateTexture2D, uintptr(unsafe.Pointer(&staging)), 0, uintptr(unsafe.Pointer(&copied))); failedResult(result) {
		return stillImage{}, resultError("ID3D11Device.CreateTexture2D", result)
	}
	defer release(copied)
	// default: CopyResource returns nothing.
	comCall(d.context, contextCopyResource, copied, texture)
	var mapped mappedSubresource
	if result := comCall(d.context, contextMap, copied, 0, d3d11MapRead, 0, uintptr(unsafe.Pointer(&mapped))); failedResult(result) {
		return stillImage{}, resultError("ID3D11DeviceContext.Map", result)
	}
	still := stillImage{width: width, height: height, pixels: make([]byte, width*height*4)}
	for row := range height {
		// default: RtlMoveMemory returns nothing and sets no error.
		procRtlMoveMemory.Call(uintptr(unsafe.Pointer(&still.pixels[row*width*4])), mapped.data+uintptr(row)*uintptr(mapped.rowPitch),
			uintptr(width*4))
	}
	// default: Unmap returns nothing.
	comCall(d.context, contextUnmap, copied, 0)
	return still, nil
}

// windowSource is the capture of one window: its capture item, its frame pool and its session, and the newest frame of the window.
// The pool is free-threaded, so the system delivers the arrival of a frame on a thread of its own; changed announces each change of
// the frame, of the close of the window and of the failure. A printed source is a window that Windows.Graphics.Capture does not take
// (framedWindow), whose picture PrintWindow draws at each read.
type windowSource struct {
	window                        uintptr
	device                        *captureDevice
	printed                       bool
	item, pool, session           uintptr
	arrivedHandler, closedHandler uintptr
	arrivedToken, closedToken     int64

	mu      sync.Mutex
	changed *sync.Cond
	// frame is the newest IDirect3D11CaptureFrame, 0 before the first; size is the size that the pool allocates its frames at.
	frame    uintptr
	size     sizeInt32
	closed   bool
	onClosed func()
	failure  error
	released bool
	// readers counts the stills that copy frame without mu (picture); a frame that a newer one replaces while they read it waits in
	// retired until the last of them ended.
	readers int
	retired []uintptr
}

// framedWindow reports whether Windows.Graphics.Capture takes window: CreateForWindow accepts the windows that the task switcher
// lists, a window without an owner or with WS_EX_APPWINDOW that is no tool window, and answers E_INVALIDARG for an owned window,
// such as a dialog over its owner, and for a tool window (measured on Windows 10 build 19045).
func framedWindow(window uintptr) bool {
	// default: GetWindowLongPtrW answers the style, 0 for a window that is gone, whose capture then fails at its start.
	style, _, _ := procGetWindowLongPtrW.Call(window, gwlExStyle)
	if style&wsExToolWindow != 0 {
		return false
	}
	// default: GetWindow answers 0 for a window without an owner and sets no error that matters here.
	owner, _, _ := procGetWindow.Call(window, gwOwner)
	return owner == 0 || style&wsExAppWindow != 0
}

// openSource starts the capture of window on device. The first frame arrives after the call returns. A window that
// Windows.Graphics.Capture does not take is printed at each read (printedPicture).
func openSource(device *captureDevice, window uintptr) (source *windowSource, err error) {
	s := &windowSource{window: window, device: device, printed: !framedWindow(window)}
	s.changed = sync.NewCond(&s.mu)
	if s.printed {
		return s, nil
	}
	defer func() {
		if err != nil {
			err = errors.Join(fmt.Errorf("the capture of window %d did not start: %w", window, err), s.release())
		}
	}()
	interop, err := activationFactory(classGraphicsCaptureItem, &iidGraphicsCaptureItemInterop)
	if err != nil {
		return nil, err
	}
	result := comCall(interop, interopCreateForWindow, window, uintptr(unsafe.Pointer(&iidGraphicsCaptureItem)), uintptr(unsafe.Pointer(&s.item)))
	release(interop)
	if failedResult(result) {
		return nil, resultError("IGraphicsCaptureItemInterop.CreateForWindow", result)
	}
	if result := comCall(s.item, itemSize, uintptr(unsafe.Pointer(&s.size))); failedResult(result) {
		return nil, resultError("GraphicsCaptureItem.Size", result)
	}
	statics, err := activationFactory(classDirect3D11CaptureFramePool, &iidFramePoolStatics2)
	if err != nil {
		return nil, err
	}
	result = comCall(statics, framePoolStaticsCreateFree, device.runtime, pixelFormatB8G8R8A8, framePoolBuffers, s.size.register(),
		uintptr(unsafe.Pointer(&s.pool)))
	release(statics)
	if failedResult(result) {
		return nil, resultError("Direct3D11CaptureFramePool.CreateFreeThreaded", result)
	}
	s.arrivedHandler = newDelegate(iidFramePoolFrameArrivedHandler, func(_, _ uintptr) { s.arrived() })
	if result := comCall(s.pool, framePoolAddFrameArrived, s.arrivedHandler, uintptr(unsafe.Pointer(&s.arrivedToken))); failedResult(result) {
		return nil, resultError("Direct3D11CaptureFramePool.FrameArrived", result)
	}
	s.closedHandler = newDelegate(iidGraphicsCaptureItemClosedEvent, func(_, _ uintptr) { s.windowClosed() })
	if result := comCall(s.item, itemAddClosed, s.closedHandler, uintptr(unsafe.Pointer(&s.closedToken))); failedResult(result) {
		return nil, resultError("GraphicsCaptureItem.Closed", result)
	}
	if result := comCall(s.pool, framePoolCreateCaptureSession, s.item, uintptr(unsafe.Pointer(&s.session))); failedResult(result) {
		return nil, resultError("Direct3D11CaptureFramePool.CreateCaptureSession", result)
	}
	session2, err := queryInterface(s.session, &iidCaptureSession2, "IGraphicsCaptureSession2")
	if err != nil {
		return nil, err
	}
	result = comCall(session2, session2PutCursorCaptureEnable, 0)
	release(session2)
	if failedResult(result) {
		return nil, resultError("GraphicsCaptureSession.IsCursorCaptureEnabled", result)
	}
	if err := withoutBorder(s.session); err != nil {
		return nil, err
	}
	if result := comCall(s.session, sessionStartCapture); failedResult(result) {
		return nil, resultError("GraphicsCaptureSession.StartCapture", result)
	}
	return s, nil
}

// withoutBorder asks the session to draw no border around the window on the screen. A system before Windows 10 build 20348 has no
// IGraphicsCaptureSession3 and draws the border; the frames do not hold it.
func withoutBorder(session uintptr) error {
	var session3 uintptr
	result := comCall(session, slotQueryInterface, uintptr(unsafe.Pointer(&iidCaptureSession3)), uintptr(unsafe.Pointer(&session3)))
	if uint32(result) == resultNoInterface {
		return nil
	}
	if failedResult(result) {
		return resultError("IGraphicsCaptureSession3", result)
	}
	defer release(session3)
	if result := comCall(session3, session3PutBorderRequired, 0); failedResult(result) {
		return resultError("GraphicsCaptureSession.IsBorderRequired", result)
	}
	return nil
}

// arrived takes the frames that the pool holds and keeps the newest; the earlier ones go back to the pool. A content size that is not
// the size of the pool allocates the frames after it at that size, so they hold the whole window. The pool calls this handler while
// it holds the lock of the device, so the handler takes mu only around its changes of the state and makes no call to the pool, a
// frame or the device while it holds it; a still that reads a frame takes the lock of the device without mu (picture), so the two
// locks are never taken in the other order.
func (s *windowSource) arrived() {
	s.mu.Lock()
	if s.released || s.failure != nil {
		s.mu.Unlock()
		return
	}
	size := s.size
	s.mu.Unlock()
	frame, size, err := s.newestFrame(size)
	var closing []uintptr
	s.mu.Lock()
	switch {
	case err != nil:
		s.failure = err
	case frame == 0:
		// The pool announces its frames, so an announcement whose frames an earlier take emptied finds none.
	case s.released:
		closing = append(closing, frame)
	default:
		s.size = size
		if s.frame != 0 && s.readers > 0 {
			s.retired = append(s.retired, s.frame)
		} else if s.frame != 0 {
			closing = append(closing, s.frame)
		}
		s.frame = frame
	}
	s.changed.Broadcast()
	s.mu.Unlock()
	s.closeFrames(closing)
}

// newestFrame is the newest frame that the pool holds, 0 for none, with the size that the pool allocates its frames at after it; the
// earlier frames go back to the pool, and a content size that is not size recreates the pool at that size. Call it without mu.
func (s *windowSource) newestFrame(size sizeInt32) (uintptr, sizeInt32, error) {
	var newest uintptr
	for {
		var frame uintptr
		if result := comCall(s.pool, framePoolTryGetNextFrame, uintptr(unsafe.Pointer(&frame))); failedResult(result) {
			return 0, size, closeFailure(newest, resultError("Direct3D11CaptureFramePool.TryGetNextFrame", result))
		}
		if frame == 0 {
			break
		}
		if newest != 0 {
			if err := closeFrame(newest); err != nil {
				return 0, size, closeFailure(frame, err)
			}
		}
		newest = frame
	}
	if newest == 0 {
		return 0, size, nil
	}
	var content sizeInt32
	if result := comCall(newest, frameContentSize, uintptr(unsafe.Pointer(&content))); failedResult(result) {
		return 0, size, closeFailure(newest, resultError("Direct3D11CaptureFrame.ContentSize", result))
	}
	if content == size || content.width <= 0 || content.height <= 0 {
		return newest, size, nil
	}
	if result := comCall(s.pool, framePoolRecreate, s.device.runtime, pixelFormatB8G8R8A8, framePoolBuffers, content.register()); failedResult(result) {
		return 0, size, closeFailure(newest, resultError("Direct3D11CaptureFramePool.Recreate", result))
	}
	return newest, content, nil
}

// closeFrame gives frame back to the pool and releases it.
func closeFrame(frame uintptr) error {
	defer release(frame)
	return closeObject(frame, "Direct3D11CaptureFrame")
}

// closeFailure is err, with the failure of the close of frame when a frame is given back to the pool and its close fails.
func closeFailure(frame uintptr, err error) error {
	if frame == 0 {
		return err
	}
	return errors.Join(err, closeFrame(frame))
}

// closeFrames gives frames back to the pool without mu; a failed close is the failure of the frames.
func (s *windowSource) closeFrames(frames []uintptr) {
	var failures []error
	for _, frame := range frames {
		failures = append(failures, closeFrame(frame))
	}
	err := errors.Join(failures...)
	if err == nil {
		return
	}
	s.mu.Lock()
	if s.failure == nil {
		s.failure = err
	}
	s.changed.Broadcast()
	s.mu.Unlock()
}

// windowClosed records that the window of the item closed and calls the function that whenClosed gave.
func (s *windowSource) windowClosed() {
	s.mu.Lock()
	s.closed = true
	closed := s.onClosed
	s.onClosed = nil
	s.changed.Broadcast()
	s.mu.Unlock()
	if closed != nil {
		closed()
	}
}

// whenClosed calls closed once the window closes, at once when it closed already.
func (s *windowSource) whenClosed(closed func()) {
	s.mu.Lock()
	if s.closed {
		s.mu.Unlock()
		closed()
		return
	}
	s.onClosed = closed
	s.mu.Unlock()
}

// withoutFirstFrame reports whether the window has shown no frame, without the close of the window or a failure of its frames.
func (s *windowSource) withoutFirstFrame() bool {
	s.mu.Lock()
	defer s.mu.Unlock()
	return s.frame == 0 && !s.closed && s.failure == nil
}

// wake makes a wait for a frame read its end again.
func (s *windowSource) wake() {
	s.mu.Lock()
	s.changed.Broadcast()
	s.mu.Unlock()
}

// picture waits until the window has a frame and copies the newest one. ended answers the end of the wait, an empty text while it
// waits: a frame, the close of the window, a failure of the frames and that end end it. The copy takes the lock of the device, which
// the pool holds while it calls arrived, so it runs without mu; the frame stays open until the copy ended, because a newer frame
// moves it to retired while the source has readers.
func (s *windowSource) picture(ended func() string) (stillImage, error) {
	if s.printed {
		return printedPicture(s.window)
	}
	s.mu.Lock()
	end := ""
	for s.frame == 0 && !s.closed && s.failure == nil {
		if end = ended(); end != "" {
			break
		}
		s.changed.Wait()
	}
	var err error
	switch {
	case s.failure != nil:
		err = fmt.Errorf("the frames of window %d failed: %w", s.window, s.failure)
	case s.frame == 0 && s.closed:
		err = fmt.Errorf("window %d closed before its first frame", s.window)
	case s.frame == 0:
		err = fmt.Errorf("window %d showed no frame before %s", s.window, end)
	}
	if err != nil {
		s.mu.Unlock()
		return stillImage{}, err
	}
	frame := s.frame
	s.readers++
	s.mu.Unlock()
	picture, err := s.copyFrame(frame)
	s.mu.Lock()
	s.readers--
	var retired []uintptr
	if s.readers == 0 {
		retired, s.retired = s.retired, nil
	}
	s.mu.Unlock()
	s.closeFrames(retired)
	return picture, err
}

// copyFrame copies the pixels of frame. Call it without mu.
func (s *windowSource) copyFrame(frame uintptr) (stillImage, error) {
	var content sizeInt32
	if result := comCall(frame, frameContentSize, uintptr(unsafe.Pointer(&content))); failedResult(result) {
		return stillImage{}, resultError("Direct3D11CaptureFrame.ContentSize", result)
	}
	var surface uintptr
	if result := comCall(frame, frameSurface, uintptr(unsafe.Pointer(&surface))); failedResult(result) {
		return stillImage{}, resultError("Direct3D11CaptureFrame.Surface", result)
	}
	defer release(surface)
	access, err := queryInterface(surface, &iidDirect3DDxgiInterfaceAccess, "IDirect3DDxgiInterfaceAccess")
	if err != nil {
		return stillImage{}, err
	}
	defer release(access)
	var texture uintptr
	if result := comCall(access, dxgiInterfaceAccessGetInterface, uintptr(unsafe.Pointer(&iidTexture2D)), uintptr(unsafe.Pointer(&texture))); failedResult(result) {
		return stillImage{}, resultError("IDirect3DDxgiInterfaceAccess.GetInterface(ID3D11Texture2D)", result)
	}
	defer release(texture)
	return s.device.read(texture, int(content.width), int(content.height))
}

// release ends the capture of the window and gives its objects back; the parts that openSource did not make are skipped.
func (s *windowSource) release() error {
	// The frames are closed without mu, which arrived takes while the pool holds the lock of the device.
	s.mu.Lock()
	s.released = true
	closing := s.retired
	s.retired = nil
	if s.frame != 0 {
		closing = append(closing, s.frame)
		s.frame = 0
	}
	s.mu.Unlock()
	var failures []error
	for _, frame := range closing {
		failures = append(failures, closeFrame(frame))
	}
	if s.arrivedToken != 0 {
		if result := comCall(s.pool, framePoolRemoveFrameArrived, uintptr(s.arrivedToken)); failedResult(result) {
			failures = append(failures, resultError("Direct3D11CaptureFramePool.RemoveFrameArrived", result))
		}
	}
	if s.closedToken != 0 {
		if result := comCall(s.item, itemRemoveClosed, uintptr(s.closedToken)); failedResult(result) {
			failures = append(failures, resultError("GraphicsCaptureItem.RemoveClosed", result))
		}
	}
	if s.session != 0 {
		failures = append(failures, closeObject(s.session, "GraphicsCaptureSession"))
	}
	if s.pool != 0 {
		failures = append(failures, closeObject(s.pool, "Direct3D11CaptureFramePool"))
	}
	for _, object := range []uintptr{s.session, s.pool, s.item, s.arrivedHandler, s.closedHandler} {
		release(object)
	}
	if err := errors.Join(failures...); err != nil {
		return fmt.Errorf("the capture of window %d did not end: %w", s.window, err)
	}
	return nil
}

// frameBounds is the rectangle of window on the screen in pixels without its shadow, which the frames of its capture hold.
func frameBounds(window uintptr) (rect, error) {
	var bounds rect
	// default: DwmGetWindowAttribute reports its failure in the HRESULT that it returns, not through GetLastError.
	if result, _, _ := procDwmGetWindowAttribute.Call(window, dwmwaExtendedFrameBounds, uintptr(unsafe.Pointer(&bounds)), unsafe.Sizeof(bounds)); failedResult(result) {
		return rect{}, resultError(fmt.Sprintf("DwmGetWindowAttribute(DWMWA_EXTENDED_FRAME_BOUNDS) of window %d", window), result)
	}
	return bounds, nil
}

// bitmapInfoHeader is a BITMAPINFOHEADER.
type bitmapInfoHeader struct {
	size                    uint32
	width, height           int32
	planes, bitCount        uint16
	compression, imageSize  uint32
	xPerMeter, yPerMeter    int32
	colorsUsed, colorsKnown uint32
}

// printedPicture is the picture of window that PrintWindow draws with PW_RENDERFULLCONTENT, the content that the desktop window
// manager composes for the window, also its web view and also while other windows cover it: the picture of a window that
// Windows.Graphics.Capture does not take. PrintWindow draws the rectangle of GetWindowRect, which holds the invisible resize border,
// so the picture is cut to the frame bounds, the rectangle that the frames of the other windows hold.
func printedPicture(window uintptr) (picture stillImage, err error) {
	var outer rect
	if err := inPixels(func() error {
		var err error
		outer, err = windowRect(window)
		return err
	}); err != nil {
		return stillImage{}, err
	}
	bounds, err := frameBounds(window)
	if err != nil {
		return stillImage{}, err
	}
	width, height := int(outer.right-outer.left), int(outer.bottom-outer.top)
	if width <= 0 || height <= 0 {
		return stillImage{}, fmt.Errorf("window %d has no pixel (%d × %d)", window, width, height)
	}
	context, _, err := procCreateCompatibleDC.Call(0)
	if context == 0 {
		return stillImage{}, fmt.Errorf("the print of window %d: CreateCompatibleDC: %w", window, err)
	}
	var bitmap uintptr
	// The device context is deleted before the bitmap that it selects, because a selected bitmap cannot be deleted.
	defer func() {
		if deleted, _, deleteErr := procDeleteDC.Call(context); deleted == 0 {
			err = errors.Join(err, fmt.Errorf("the print of window %d: DeleteDC: %w", window, deleteErr))
		}
		if bitmap == 0 {
			return
		}
		if deleted, _, deleteErr := procDeleteObject.Call(bitmap); deleted == 0 {
			err = errors.Join(err, fmt.Errorf("the print of window %d: DeleteObject: %w", window, deleteErr))
		}
	}()
	// A negative height makes the rows run from the top down, as the rows of the frames do.
	header := bitmapInfoHeader{size: uint32(unsafe.Sizeof(bitmapInfoHeader{})), width: int32(width), height: -int32(height), planes: 1,
		bitCount: 32}
	var bits uintptr
	bitmap, _, err = procCreateDIBSection.Call(context, uintptr(unsafe.Pointer(&header)), 0, uintptr(unsafe.Pointer(&bits)), 0, 0)
	if bitmap == 0 {
		return stillImage{}, fmt.Errorf("the print of window %d: CreateDIBSection: %w", window, err)
	}
	if selected, _, err := procSelectObject.Call(context, bitmap); selected == 0 {
		return stillImage{}, fmt.Errorf("the print of window %d: SelectObject: %w", window, err)
	}
	if printed, _, err := procPrintWindow.Call(window, context, printWindowRenderFullContent); printed == 0 {
		return stillImage{}, fmt.Errorf("the print of window %d: PrintWindow: %w", window, err)
	}
	left, top := max(0, int(bounds.left-outer.left)), max(0, int(bounds.top-outer.top))
	cut := stillImage{width: min(int(bounds.right-bounds.left), width-left), height: min(int(bounds.bottom-bounds.top), height-top)}
	if cut.width <= 0 || cut.height <= 0 {
		return stillImage{}, fmt.Errorf("window %d has no pixel inside its frame bounds", window)
	}
	cut.pixels = make([]byte, cut.width*cut.height*4)
	for row := range cut.height {
		// default: RtlMoveMemory returns nothing and sets no error.
		procRtlMoveMemory.Call(uintptr(unsafe.Pointer(&cut.pixels[row*cut.width*4])), bits+uintptr(((top+row)*width+left)*4),
			uintptr(cut.width*4))
	}
	return cut, nil
}

// ownedBy reports whether owner owns window, directly or through the windows that own it.
func ownedBy(window, owner uintptr) (bool, error) {
	for range ownerChainLimit {
		next, err := ownerOf(window)
		// A window that is gone is owned by no window, and the enumeration that listed it reads it no further.
		if errors.Is(err, sys.ERROR_INVALID_WINDOW_HANDLE) {
			return false, nil
		}
		if err != nil || next == 0 {
			return false, err
		}
		if next == owner {
			return true, nil
		}
		window = next
	}
	return false, nil
}

// ownerOf is the owner of window, 0 for a window without an owner. GetWindow answers 0 both for a window without an owner, for which
// it keeps the last error of the thread (measured on Windows 10 build 19045), and for a failure, which sets the last error, so the
// last error is cleared before the call, on the thread of the call.
func ownerOf(window uintptr) (uintptr, error) {
	runtime.LockOSThread()
	defer runtime.UnlockOSThread()
	// SetLastError returns no value.
	procSetLastError.Call(0)
	owner, _, err := procGetWindow.Call(window, gwOwner)
	if owner == 0 && err != sys.ERROR_SUCCESS {
		return 0, fmt.Errorf("the owner of window %#x: GetWindow: %w", window, err)
	}
	return owner, nil
}

// processOf is the process of window, 0 for a window that is gone.
func processOf(window uintptr) uint32 {
	var process uint32
	// A window that is gone leaves process 0, which is no process of a window.
	if _, err := sys.GetWindowThreadProcessId(sys.HWND(window), &process); err != nil {
		return 0
	}
	return process
}

// union is the smallest rectangle that holds a and b; an empty a holds nothing.
func union(a, b rect) rect {
	if a.right <= a.left || a.bottom <= a.top {
		return b
	}
	return rect{min(a.left, b.left), min(a.top, b.top), max(a.right, b.right), max(a.bottom, b.bottom)}
}

// meets reports whether a and b share a pixel.
func meets(a, b rect) bool {
	return a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom
}

// stillWindows are the windows that a still of window takes, from the front to the back, and the rectangle of the screen that the
// still holds: the window and the windows on the screen that it owns, directly or through another owned window, in the rectangle that
// holds them all; with display, every window of this process on the screen that meets the monitor that holds the most of window, in
// the rectangle of that monitor. A window that is not on the screen has no still.
func stillWindows(window uintptr, display bool) ([]uintptr, rect, error) {
	shown, err := onScreen(window)
	if err != nil {
		return nil, rect{}, fmt.Errorf("window %d: %w", window, err)
	}
	if !shown {
		return nil, rect{}, fmt.Errorf("window %d is not on screen", window)
	}
	var monitor rect
	if display {
		if monitor, err = monitorOf(window); err != nil {
			return nil, rect{}, err
		}
	}
	process := processOf(window)
	var windows []uintptr
	var area rect
	var failure error
	err = eachTopLevelWindow(func(each uintptr) {
		if failure != nil {
			return
		}
		if each != window {
			member := display && processOf(each) == process
			if !display {
				owned, err := ownedBy(each, window)
				if err != nil {
					failure = err
					return
				}
				member = owned
			}
			if !member || !windowExists(each) {
				return
			}
			shown, err := onScreen(each)
			if err != nil || !shown {
				failure = err
				return
			}
		}
		bounds, err := frameBounds(each)
		if err != nil {
			failure = err
			return
		}
		if display && !meets(bounds, monitor) {
			return
		}
		windows = append(windows, each)
		area = union(area, bounds)
	})
	if err = errors.Join(err, failure); err != nil {
		return nil, rect{}, err
	}
	if display {
		area = monitor
	}
	return windows, area, nil
}

// monitorOf is the rectangle in pixels of the monitor that holds the most of window.
func monitorOf(window uintptr) (area rect, err error) {
	err = inPixels(func() error {
		// default: MonitorFromWindow with MONITOR_DEFAULTTONEAREST always answers a monitor and sets no error.
		monitor, _, _ := procMonitorFromWindow.Call(window, monitorDefaultToNearest)
		info := monitorInfo{size: uint32(unsafe.Sizeof(monitorInfo{}))}
		if got, _, err := procGetMonitorInfoW.Call(monitor, uintptr(unsafe.Pointer(&info))); got == 0 {
			return fmt.Errorf("the monitor of window %d: GetMonitorInfoW: %w", window, err)
		}
		area = info.monitor
		return nil
	})
	return area, err
}

// inPixels runs read on a thread that is aware of the DPI of each monitor, so the coordinates that it reads are pixels of the screen,
// the coordinates of the frames and of DWMWA_EXTENDED_FRAME_BOUNDS, whatever DPI awareness the process declares. The thread gets its
// earlier awareness back after read.
func inPixels(read func() error) error {
	runtime.LockOSThread()
	defer runtime.UnlockOSThread()
	previous, _, err := procSetThreadDpiAwarenessContext.Call(dpiAwarenessPerMonitorV2)
	if previous == 0 {
		return fmt.Errorf("SetThreadDpiAwarenessContext: %w", err)
	}
	defer func() {
		// default: the previous context that the first call answered is valid, so this call sets it.
		procSetThreadDpiAwarenessContext.Call(previous)
	}()
	return read()
}

// windowNumbers is window and the windows on the screen that it owns, directly or through another owned window, from the front to
// the back, the window first.
func windowNumbers(window uintptr) ([]int, error) {
	numbers := []int{int(window)}
	var failure error
	err := eachTopLevelWindow(func(each uintptr) {
		if failure != nil || each == window {
			return
		}
		owned, err := ownedBy(each, window)
		if err != nil {
			failure = err
			return
		}
		if !owned || !windowExists(each) {
			return
		}
		shown, err := onScreen(each)
		if err != nil {
			failure = err
			return
		}
		if shown {
			numbers = append(numbers, int(each))
		}
	})
	if err = errors.Join(err, failure); err != nil {
		return nil, fmt.Errorf("window numbers: %w", err)
	}
	return numbers, nil
}

// takeLayers takes the newest frame of each source with the place of its window on the screen. ended ends the waits for a first
// frame, as picture reads it.
func takeLayers(sources []*windowSource, ended func() string) ([]stillLayer, error) {
	layers := make([]stillLayer, 0, len(sources))
	for _, source := range sources {
		picture, err := source.picture(ended)
		if err != nil {
			return nil, err
		}
		bounds, err := frameBounds(source.window)
		if err != nil {
			return nil, err
		}
		layers = append(layers, stillLayer{x: int(bounds.left), y: int(bounds.top), image: picture})
	}
	return layers, nil
}

// displayProfile is the ICC profile of the monitor that holds the most of window, which names the colour space of the pixels that the
// desktop window manager sends to it: GetICMProfileW of a device context of that monitor names the file of the profile.
func displayProfile(window uintptr) ([]byte, error) {
	// default: MonitorFromWindow with MONITOR_DEFAULTTONEAREST always answers a monitor and sets no error.
	monitor, _, _ := procMonitorFromWindow.Call(window, monitorDefaultToNearest)
	info := monitorInfoEx{monitorInfo: monitorInfo{size: uint32(unsafe.Sizeof(monitorInfoEx{}))}}
	if got, _, err := procGetMonitorInfoExW.Call(monitor, uintptr(unsafe.Pointer(&info))); got == 0 {
		return nil, fmt.Errorf("the colour profile of the display of window %d: GetMonitorInfoW: %w", window, err)
	}
	device := syscall.UTF16ToString(info.device[:])
	// silent: the constant text holds no NUL, so the conversion has no error.
	driver, _ := sys.UTF16PtrFromString("DISPLAY")
	context, _, err := procCreateDCW.Call(uintptr(unsafe.Pointer(driver)), uintptr(unsafe.Pointer(&info.device[0])), 0, 0)
	if context == 0 {
		return nil, fmt.Errorf("the colour profile of the display %s: CreateDCW: %w", device, err)
	}
	profile, err := profileOf(context, device)
	if deleted, _, deleteErr := procDeleteDC.Call(context); deleted == 0 {
		err = errors.Join(err, fmt.Errorf("the device context of the display %s was not deleted: %w", device, deleteErr))
	}
	if err != nil {
		return nil, err
	}
	return profile, nil
}

// profileOf is the ICC profile that GetICMProfileW names for the device context of the display device.
func profileOf(context uintptr, device string) ([]byte, error) {
	size := uint32(syscall.MAX_PATH)
	for {
		name := make([]uint16, size)
		got, _, err := procGetICMProfileW.Call(context, uintptr(unsafe.Pointer(&size)), uintptr(unsafe.Pointer(&name[0])))
		if got == 0 && size > uint32(len(name)) {
			continue
		}
		if got == 0 {
			return nil, fmt.Errorf("the colour profile of the display %s: GetICMProfileW: %w", device, err)
		}
		path := syscall.UTF16ToString(name)
		profile, err := os.ReadFile(path)
		if err != nil {
			return nil, fmt.Errorf("the colour profile of the display %s: %w", device, err)
		}
		return profile, nil
	}
}

// stillWaits holds the sources of the stills that wait for their first frames, which the end of the wait of a still wakes.
var stillWaits struct {
	mu      sync.Mutex
	sources map[*windowSource]bool
}

// wakeStills makes the stills that wait for a frame read the ends of their waits again (captureEndWait).
func wakeStills() {
	stillWaits.mu.Lock()
	defer stillWaits.mu.Unlock()
	for source := range stillWaits.sources {
		source.wake()
	}
}

// waitForStill adds the sources of a still to stillWaits and answers the function that removes them.
func waitForStill(sources []*windowSource) func() {
	stillWaits.mu.Lock()
	defer stillWaits.mu.Unlock()
	if stillWaits.sources == nil {
		stillWaits.sources = map[*windowSource]bool{}
	}
	for _, source := range sources {
		stillWaits.sources[source] = true
	}
	return func() {
		stillWaits.mu.Lock()
		defer stillWaits.mu.Unlock()
		for _, source := range sources {
			delete(stillWaits.sources, source)
		}
	}
}

// stillEnded is the end of the wait of the request of a still, with the reason that the windows gave no frame.
type stillEnded struct{ reason string }

func (e stillEnded) Error() string { return e.reason }

// stillStep records the step of a still that begins, the event native.capture.still, so the log names the step at which a still
// that does not answer waits; the step end carries the error of a still that failed.
func stillStep(step string, window uintptr, failure error) {
	level := "debug"
	var text any
	if failure != nil {
		level, text = "warn", failure.Error()
	}
	platform.RecordNative(level, "native.capture.still", map[string]any{"step": step, "window": uint64(window), "error": text})
}

// captureStill writes the still of window and of the windows that it owns to path as a PNG named by the ICC profile of its display.
// The wait for the first frame of each window ends by that frame, by the close of the window or by the end of token, the end of the
// request of the still (diagnostics.capture.still): the desktop window manager delivers no frame of a window that it does not
// compose, such as a minimized window, so no frame ends that wait.
func captureStill(window uintptr, path string, token uint64) error {
	return answerStill(window, token, func(token uint64) error { return still(window, path, token) })
}

// answerStill runs the still of window with the end of token and answers its result: `still capture did not answer before <end>:
// <reason>` for a still that the end of its request ended, and `still capture failed: <failure>` for a failed step.
func answerStill(window uintptr, token uint64, run func(token uint64) error) error {
	keepStillEnd(token)
	err := run(token)
	forgetStillEnd(token)
	var ended stillEnded
	switch {
	case err == nil:
	case errors.As(err, &ended):
		err = errors.New("still capture did not answer before " + err.Error())
	default:
		err = fmt.Errorf("still capture failed: %w", err)
	}
	stillStep("end", window, err)
	return err
}

func still(window uintptr, path string, token uint64) error {
	stillStep("windows", window, nil)
	windows, area, err := stillWindows(window, false)
	if err != nil {
		return err
	}
	return stillOf(window, windows, area, path, token)
}

// stillOf writes the still of windows, the windows that stillWindows chose for window, in area to path; the end of token ends the
// waits for their first frames.
func stillOf(window uintptr, windows []uintptr, area rect, path string, token uint64) (err error) {
	stillStep("device", window, nil)
	device, err := newCaptureDevice()
	if err != nil {
		return err
	}
	defer device.release()
	sources := make([]*windowSource, 0, len(windows))
	defer func() {
		var released []error
		for _, source := range sources {
			if failure := source.release(); failure != nil {
				released = append(released, failure)
			}
		}
		if len(released) == 0 {
			return
		}
		joined := errors.Join(released...)
		var ended stillEnded
		if errors.As(err, &ended) {
			err = stillEnded{reason: ended.reason + "; " + joined.Error()}
			return
		}
		err = errors.Join(err, joined)
	}()
	for _, each := range windows {
		stillStep("source", each, nil)
		source, err := openSource(device, each)
		if err != nil {
			return err
		}
		sources = append(sources, source)
	}
	defer waitForStill(sources)()
	ended := func() string { return endOf(token) }
	layers := make([]stillLayer, 0, len(sources))
	for _, source := range sources {
		step := "frame"
		if source.printed {
			step = "print"
		}
		stillStep(step, source.window, nil)
		picture, err := source.picture(ended)
		if err != nil {
			if end := endOf(token); end != "" && source.withoutFirstFrame() {
				return stillEnded{reason: end + ": " + withoutFrame(source.window)}
			}
			return err
		}
		bounds, err := frameBounds(source.window)
		if err != nil {
			return err
		}
		layers = append(layers, stillLayer{x: int(bounds.left), y: int(bounds.top), image: picture})
	}
	stillStep("profile", window, nil)
	profile, err := displayProfile(window)
	if err != nil {
		return err
	}
	stillStep("write", window, nil)
	data, err := stillPNG(composeStill(area, layers), profile)
	if err != nil {
		return err
	}
	return os.WriteFile(path, data, 0o600)
}

// withoutFrame is why window showed no frame when the end of the request of its still came: it left the screen, it stayed on the
// screen without a frame, or it is gone.
func withoutFrame(window uintptr) string {
	shown, err := onScreen(window)
	switch {
	case err != nil:
		return fmt.Sprintf("window %d showed no frame: %v", window, err)
	case !shown:
		return fmt.Sprintf("window %d left the screen before its first frame", window)
	default:
		return fmt.Sprintf("window %d showed no frame while it was on the screen", window)
	}
}

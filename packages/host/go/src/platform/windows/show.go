package windows

// The commands of ShowWindow.
const (
	swShowNoActivate = 4
	swShow           = 5
)

// showCommand is the command that shows a window: only an application that holds the foreground may take it.
func showCommand(holdsForeground bool) int {
	if holdsForeground {
		return swShow
	}
	return swShowNoActivate
}

// The commands of ShowWindow that minimize a window and restore it.
const (
	swMinimize = 6
	swRestore  = 9
)

// minimizeCommand is the ShowWindow command that brings a window that is minimized or not to the asked state, 0 when it is in it.
func minimizeCommand(minimized, iconic bool) int {
	switch {
	case minimized && !iconic:
		return swMinimize
	case !minimized && iconic:
		return swRestore
	}
	return 0
}

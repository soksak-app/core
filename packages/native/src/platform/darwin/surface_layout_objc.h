#pragma once

// The Objective-C part of the layout transaction (surface_layout.h): the observers of the events that reach
// -[NSApplication sendEvent:].
#include "surface_layout.h"

@class NSEvent;
// Adds an observer of the actions of the user: observer(event) runs on the main thread for every press (a mouse down of any
// button) and every key event (key down, key up, modifier change) that reaches -[NSApplication sendEvent:], a synthetic event
// sent through it included, before any monitor, gate or view sees the event, and once for each event: an event that a wait kept
// is not told again when it comes back. The end of the layout hold is one observer
// (docs/spec/native-surfaces.md#layout-transaction). An observer stays for the life of the process.
void surfaceInputActionObserve(void (^observer)(NSEvent *event));
// Adds an observer of the moves and scrolls of the pointer: observer(event) runs on the main thread for every mouse move
// (NSEventTypeMouseMoved) and every scroll that reaches -[NSApplication sendEvent:], before any monitor, gate or view sees the
// event, and once for each event: an event that the hold kept is not told again when it comes back. These events are not told to
// the observers of surfaceInputActionObserve, so they end no hold (docs/spec/native-surfaces.md#layout-transaction). An observer
// stays for the life of the process.
void surfaceInputPointerObserve(void (^observer)(NSEvent *event));

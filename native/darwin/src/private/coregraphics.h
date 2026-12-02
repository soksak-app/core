// Private CoreGraphics declarations that this library uses.
// List and conditions of use: docs/operations/private-native-apis.md
#import <CoreGraphics/CoreGraphics.h>

// Number of the window that the event belongs to. +[NSEvent eventWithCGEvent:] sets NSEvent.window from this value.
static const CGEventField kSPEventWindowNumberField = (CGEventField)51;

// Event location relative to the top-left of the window. +[NSEvent eventWithCGEvent:] uses it as locationInWindow.
extern void CGEventSetWindowLocation(CGEventRef event, CGPoint location);

// The connection of the process to the window server, and its notifications (CoreGraphicsSPI.h of WebKit). WebKit treats a page as
// visually idle while the window server reports that the window modifications of the application connection have stopped
// (WindowServerConnection.mm of WebKit), and renders it at half the display rate.
typedef int CGSConnectionID;
typedef uint32_t CGSNotificationType;
static const CGSNotificationType kSPConnectionWindowModificationsStarted = (CGSNotificationType)906;
static const CGSNotificationType kSPConnectionWindowModificationsStopped = (CGSNotificationType)907;
typedef void (*CGSNotifyConnectionProcPtr)(CGSNotificationType type, void *data, uint32_t length, void *argument, CGSConnectionID connection);
// The connection of the process.
extern CGSConnectionID CGSMainConnectionID(void);
// Turns on the window modification notifications of the connection and answers whether the connection is idle now, that is
// whether its window modifications have stopped.
extern CGError CGSPackagesEnableConnectionWindowModificationNotifications(CGSConnectionID connection, bool enable, bool *idle);
// Adds a procedure for a notification type of the connection; several procedures of one type are each called.
extern CGError CGSRegisterConnectionNotifyProc(CGSConnectionID connection, CGSNotifyConnectionProcPtr procedure, CGSNotificationType type, void *argument);

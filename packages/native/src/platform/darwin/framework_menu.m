#import <Cocoa/Cocoa.h>
#include <pthread.h>
#include <stdlib.h>
#include <string.h>

#import "framework_menu.h"

// The target of the items of the host of one bar. A menu item does not retain its target, so the bar holds it, and the installed
// bar stays in installedTarget until another bar is installed.
@interface SPFrameworkMenuTarget : NSObject {
@public
    void (*selected)(void *context, uint64_t item);
    void *context;
}
@end

@implementation SPFrameworkMenuTarget
- (void)select:(NSMenuItem *)sender {
    selected(context, (uint64_t)sender.tag);
}
@end

// A bar under construction: the menu of the bar and the target of its items of the host.
@interface SPFrameworkMenuBar : NSObject
@property(nonatomic, retain) NSMenu *menu;
@property(nonatomic, retain) SPFrameworkMenuTarget *target;
@end

@implementation SPFrameworkMenuBar
- (void)dealloc {
    [_menu release];
    [_target release];
    [super dealloc];
}
@end

// The target of the installed bar, read and set on the main thread only.
static SPFrameworkMenuTarget *installedTarget;

static bool refuse(char **failure, const char *reason) {
    *failure = strdup(reason);
    return false;
}

static bool done(char **failure) {
    *failure = NULL;
    return true;
}

// Whether a call may run: a call off the main thread or without a bar sets *failure to its reason and may not, and a missing
// failure address is a defect of the caller, which ends the process.
static bool admitted(const void *bar, char **failure) {
    if (!failure) abort();
    if (!pthread_main_np()) return refuse(failure, "the menu is built on the main thread");
    if (!bar) return refuse(failure, "the menu bar is missing");
    return true;
}

// The text of a C text, or nil after a refusal when the text is missing or no UTF-8 text.
static NSString *textOf(const char *text, const char *what, char **failure) {
    if (!text) {
        char *reason = NULL;
        if (asprintf(&reason, "the %s is missing", what) < 0) abort();
        *failure = reason;
        return nil;
    }
    NSString *string = [NSString stringWithUTF8String:text];
    if (!string) {
        char *reason = NULL;
        if (asprintf(&reason, "the %s is no UTF-8 text", what) < 0) abort();
        *failure = reason;
    }
    return string;
}

// The last menu of the bar, which takes the items that are added, or nil when the bar has no menu.
static NSMenu *lastMenu(SPFrameworkMenuBar *bar) {
    return bar.menu.itemArray.lastObject.submenu;
}

bool sp_framework_menu_bar_create(void (*selected)(void *context, uint64_t item), void *context, void **bar, char **failure) {
    if (!failure) abort();
    if (!pthread_main_np()) return refuse(failure, "the menu is built on the main thread");
    if (!selected) return refuse(failure, "the selection function of the menu is missing");
    if (!bar) return refuse(failure, "the menu bar address is missing");
    SPFrameworkMenuBar *created = [[SPFrameworkMenuBar alloc] init];
    NSMenu *menu = [[NSMenu alloc] initWithTitle:@""];
    // The items of the host are always enabled, as the menus of the language host library have no enabled state.
    menu.autoenablesItems = NO;
    created.menu = menu;
    [menu release];
    SPFrameworkMenuTarget *target = [[SPFrameworkMenuTarget alloc] init];
    target->selected = selected;
    target->context = context;
    created.target = target;
    [target release];
    *bar = created;
    return done(failure);
}

bool sp_framework_menu_bar_add_menu(void *handle, const char *title, char **failure) {
    if (!admitted(handle, failure)) return false;
    NSString *text = textOf(title, "menu title", failure);
    if (!text) return false;
    NSMenu *menu = [[NSMenu alloc] initWithTitle:text];
    NSMenuItem *item = [[NSMenuItem alloc] initWithTitle:text action:NULL keyEquivalent:@""];
    item.submenu = menu;
    [((SPFrameworkMenuBar *)handle).menu addItem:item];
    [item release];
    [menu release];
    return done(failure);
}

bool sp_framework_menu_bar_add_separator(void *handle, char **failure) {
    if (!admitted(handle, failure)) return false;
    NSMenu *menu = lastMenu((SPFrameworkMenuBar *)handle);
    if (!menu) return refuse(failure, "the menu bar has no menu for the separator");
    [menu addItem:NSMenuItem.separatorItem];
    return done(failure);
}

bool sp_framework_menu_bar_add_item(void *handle, const char *title, const char *key, uint32_t modifiers, uint64_t number,
    char **failure) {
    if (!admitted(handle, failure)) return false;
    SPFrameworkMenuBar *bar = (SPFrameworkMenuBar *)handle;
    NSMenu *menu = lastMenu(bar);
    if (!menu) return refuse(failure, "the menu bar has no menu for the item");
    NSString *text = textOf(title, "item title", failure);
    if (!text) return false;
    NSString *equivalent = @"";
    if (key) {
        equivalent = textOf(key, "item key", failure);
        if (!equivalent) return false;
    } else if (modifiers) {
        return refuse(failure, "the item has modifiers without a key");
    }
    uint32_t known = SP_FRAMEWORK_MENU_COMMAND | SP_FRAMEWORK_MENU_SHIFT | SP_FRAMEWORK_MENU_CONTROL | SP_FRAMEWORK_MENU_OPTION;
    if (modifiers & ~known) return refuse(failure, "the item has an unknown modifier bit");
    if (number > (uint64_t)NSIntegerMax) return refuse(failure, "the item number exceeds the tag of a menu item");
    NSEventModifierFlags mask = 0;
    if (modifiers & SP_FRAMEWORK_MENU_COMMAND) mask |= NSEventModifierFlagCommand;
    if (modifiers & SP_FRAMEWORK_MENU_SHIFT) mask |= NSEventModifierFlagShift;
    if (modifiers & SP_FRAMEWORK_MENU_CONTROL) mask |= NSEventModifierFlagControl;
    if (modifiers & SP_FRAMEWORK_MENU_OPTION) mask |= NSEventModifierFlagOption;
    NSMenuItem *item = [[NSMenuItem alloc] initWithTitle:text action:@selector(select:) keyEquivalent:equivalent];
    item.keyEquivalentModifierMask = mask;
    item.target = bar.target;
    item.tag = (NSInteger)number;
    [menu addItem:item];
    [item release];
    return done(failure);
}

// The standard action of a role, NULL for services and for an unknown role.
static SEL actionOf(const char *role) {
    static const struct {
        const char *role;
        const char *action;
    } actions[] = {
        {"about", "orderFrontStandardAboutPanel:"},
        {"hide", "hide:"},
        {"hide-others", "hideOtherApplications:"},
        {"show-all", "unhideAllApplications:"},
        {"close-window", "performClose:"},
        {"undo", "undo:"},
        {"redo", "redo:"},
        {"cut", "cut:"},
        {"copy", "copy:"},
        {"paste", "paste:"},
        {"select-all", "selectAll:"},
        {"fullscreen", "toggleFullScreen:"},
        {"bring-all-to-front", "arrangeInFront:"},
    };
    for (size_t index = 0; index < sizeof actions / sizeof actions[0]; index++) {
        if (strcmp(actions[index].role, role) == 0) return NSSelectorFromString(@(actions[index].action));
    }
    return NULL;
}

bool sp_framework_menu_bar_add_role(void *handle, const char *role, const char *title, char **failure) {
    if (!admitted(handle, failure)) return false;
    NSMenu *menu = lastMenu((SPFrameworkMenuBar *)handle);
    if (!menu) return refuse(failure, "the menu bar has no menu for the item");
    if (!role) return refuse(failure, "the item role is missing");
    NSString *text = @"";
    if (title) {
        text = textOf(title, "item title", failure);
        if (!text) return false;
    }
    bool services = strcmp(role, "services") == 0;
    SEL action = services ? NULL : actionOf(role);
    if (!services && !action) {
        char *reason = NULL;
        if (asprintf(&reason, "the menu has unknown item \"%s\"", role) < 0) abort();
        *failure = reason;
        return false;
    }
    NSMenuItem *item = [[NSMenuItem alloc] initWithTitle:text action:action keyEquivalent:@""];
    if (services) {
        // The system fills the menu that the application names as its services menu.
        NSMenu *servicesMenu = [[NSMenu alloc] initWithTitle:text];
        item.submenu = servicesMenu;
        NSApplication.sharedApplication.servicesMenu = servicesMenu;
        [servicesMenu release];
    }
    [menu addItem:item];
    [item release];
    return done(failure);
}

bool sp_framework_menu_bar_install(void *handle, char **failure) {
    if (!admitted(handle, failure)) return false;
    SPFrameworkMenuBar *bar = (SPFrameworkMenuBar *)handle;
    NSApplication.sharedApplication.mainMenu = bar.menu;
    [installedTarget release];
    installedTarget = [bar.target retain];
    [bar release];
    return done(failure);
}

void sp_framework_menu_bar_discard(void *handle) { [(SPFrameworkMenuBar *)handle release]; }

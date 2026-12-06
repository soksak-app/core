// Checks the menu bar of the gpuikit framework adapter (framework_menu.h): the installed main menu holds the menus and the items
// in the order of the adapter, an item of the host carries its key and its modifier flags of AppKit and calls the selection
// function with its number, a role sends its standard action, and the refusals change nothing. The check does not activate the
// application.
#import <Cocoa/Cocoa.h>
#import "framework_menu.h"

static int failures;
static void check(BOOL condition, NSString *message) {
    fprintf(condition ? stdout : stderr, "%s: %s\n", condition ? "PASS" : "FAIL", message.UTF8String);
    if (!condition) failures++;
}

static bool refusedWith(bool done, char *failure, const char *reason) {
    bool refused = !done && failure && strcmp(failure, reason) == 0;
    free(failure);
    return refused;
}

// The numbers of the chosen items, in order.
static void selected(void *context, uint64_t item) {
    [(NSMutableArray<NSNumber *> *)context addObject:@(item)];
}

int main(void) { @autoreleasepool {
    NSApplication *application = [NSApplication sharedApplication];
    NSMutableArray<NSNumber *> *chosen = [NSMutableArray array];
    char *failure = NULL;
    void *bar = NULL;
    bool done = sp_framework_menu_bar_create(selected, chosen, &bar, &failure);
    check(done && bar && !failure, @"a bar is created");
    check(refusedWith(sp_framework_menu_bar_add_item(bar, "Early", NULL, 0, 0, &failure), failure,
        "the menu bar has no menu for the item"), @"an item before the first menu is refused");
    done = sp_framework_menu_bar_add_menu(bar, "Soksak", &failure)
        && sp_framework_menu_bar_add_role(bar, "about", "About Soksak", &failure)
        && sp_framework_menu_bar_add_role(bar, "services", "Services", &failure)
        && sp_framework_menu_bar_add_separator(bar, &failure)
        && sp_framework_menu_bar_add_item(bar, "Quit Soksak", "q", SP_FRAMEWORK_MENU_COMMAND, 0, &failure)
        && sp_framework_menu_bar_add_menu(bar, "File", &failure)
        && sp_framework_menu_bar_add_item(bar, "New Window", "n", SP_FRAMEWORK_MENU_COMMAND | SP_FRAMEWORK_MENU_SHIFT, 1, &failure)
        && sp_framework_menu_bar_add_item(bar, "Plain", NULL, 0, 2, &failure);
    check(done && !failure, @"the menus, the roles and the items are added");
    check(refusedWith(sp_framework_menu_bar_add_role(bar, "unknown", NULL, &failure), failure, "the menu has unknown item \"unknown\""),
        @"an unknown role is refused");
    check(refusedWith(sp_framework_menu_bar_add_item(bar, "Bare", NULL, SP_FRAMEWORK_MENU_COMMAND, 3, &failure), failure,
        "the item has modifiers without a key"), @"a modifier without a key is refused");
    check(refusedWith(sp_framework_menu_bar_add_item(bar, "Odd", "o", 1u << 7, 3, &failure), failure,
        "the item has an unknown modifier bit"), @"an unknown modifier bit is refused");
    done = sp_framework_menu_bar_install(bar, &failure);
    check(done && !failure, @"the bar is installed");

    NSMenu *main = application.mainMenu;
    check(main.numberOfItems == 2 && [[main itemAtIndex:0].submenu.title isEqual:@"Soksak"]
        && [[main itemAtIndex:1].submenu.title isEqual:@"File"], @"the main menu holds the menus in order");
    NSMenu *app = [main itemAtIndex:0].submenu;
    check(app.numberOfItems == 4 && [app itemAtIndex:0].action == @selector(orderFrontStandardAboutPanel:)
        && [app itemAtIndex:0].target == nil && [[app itemAtIndex:0].title isEqual:@"About Soksak"],
        @"a role sends its standard action to the responder chain");
    check([app itemAtIndex:1].submenu != nil && application.servicesMenu == [app itemAtIndex:1].submenu,
        @"the services item holds the services menu of the application");
    check([app itemAtIndex:2].separatorItem, @"a separator is a separator item");
    NSMenuItem *quit = [app itemAtIndex:3];
    check([quit.keyEquivalent isEqual:@"q"] && quit.keyEquivalentModifierMask == NSEventModifierFlagCommand,
        @"an item of the host carries its key and its command flag");
    NSMenu *file = [main itemAtIndex:1].submenu;
    NSMenuItem *newWindow = [file itemAtIndex:0];
    check([newWindow.keyEquivalent isEqual:@"n"]
        && newWindow.keyEquivalentModifierMask == (NSEventModifierFlagCommand | NSEventModifierFlagShift),
        @"each modifier bit of an item is its modifier flag of AppKit");
    check([[file itemAtIndex:1].keyEquivalent isEqual:@""] && [file itemAtIndex:1].keyEquivalentModifierMask == 0,
        @"an item without a key has no key equivalent and no modifier");

    [file performActionForItemAtIndex:0];
    [app performActionForItemAtIndex:3];
    [file performActionForItemAtIndex:1];
    check([chosen isEqual:@[@1, @0, @2]], [NSString stringWithFormat:@"each chosen item of the host calls the selection function "
        "with its number (chose %@)", [chosen componentsJoinedByString:@","]]);

    void *discarded = NULL;
    done = sp_framework_menu_bar_create(selected, chosen, &discarded, &failure);
    sp_framework_menu_bar_discard(discarded);
    check(done && application.mainMenu == main, @"a discarded bar leaves the installed menu");
    check(refusedWith(sp_framework_menu_bar_add_menu(NULL, "Menu", &failure), failure, "the menu bar is missing"),
        @"a missing bar is refused");
    return failures == 0 ? 0 : 1;
} }

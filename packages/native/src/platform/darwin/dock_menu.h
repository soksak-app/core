#include <stdbool.h>

// Installs the Dock menu of the application, whose one item has the title newWindowTitle, which the host takes from its menu table,
// and runs newWindow. Returns false, after an error record of the place dock menu, when the title is missing, empty or not UTF-8,
// the application has no delegate or its delegate already answers the Dock menu request. Call it on the main thread.
bool appInstallDockMenu(const char *newWindowTitle, void (^newWindow)(void));

// The colour space of a window is the ICC profile that a colour manager declares for the monitor that holds most of it, or for a
// window that no monitor holds the monitor nearest to its centre, in a property of the root window: _ICC_PROFILE for the first monitor that the X server lists and _ICC_PROFILE_<n> for the monitor n
// (ICC Profiles in X Specification 0.4, window_facts.h). The check sets the properties as a colour manager does, with profiles
// that lcms2 makes, divides the screen of Xvfb into two RandR monitors for the second one, and removes the properties and the
// monitors at its end, so the next check finds the screen of Xvfb as it was.
#include "host_api_window.h"
#include "support/event_wait.h"
#include "support/main_window.h"

#include <X11/Xatom.h>
#include <X11/Xlib.h>
#include <X11/extensions/Xrandr.h>
#include <gdk/gdkx.h>
#include <json-glib/json-glib.h>
#include <lcms2.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

enum { SCREEN_WIDTH = 1280, SCREEN_HEIGHT = 800 };

static int failures;
static void check(bool passed, const char *name, const char *detail) {
    if (passed) fprintf(stdout, "PASS: %s\n", name);
    else fprintf(stderr, "FAIL: %s: %s\n", name, detail ? detail : "(no detail)");
    if (!passed) failures++;
}

// The connection of the colour manager of the check, which sets the profiles and the monitors. The X server deletes the monitors
// of a connection when the connection closes, so it stays open until the end of the check.
static Display *manager;

// The bytes of profile, which the caller frees with g_free.
static unsigned char *profileBytes(cmsHPROFILE profile, cmsUInt32Number *length) {
    if (!cmsSaveProfileToMem(profile, NULL, length)) {
        fprintf(stderr, "FAIL: lcms2 gives no size of a profile\n");
        exit(1);
    }
    unsigned char *bytes = g_malloc(*length);
    if (!cmsSaveProfileToMem(profile, bytes, length)) {
        fprintf(stderr, "FAIL: lcms2 writes no profile\n");
        exit(1);
    }
    cmsCloseProfile(profile);
    return bytes;
}

static void setProperty(const char *name, Atom type, const unsigned char *bytes, int length) {
    XChangeProperty(manager, DefaultRootWindow(manager), XInternAtom(manager, name, False), type, 8, PropModeReplace, bytes, length);
    XSync(manager, False);
}

static void deleteProperty(const char *name) {
    XDeleteProperty(manager, DefaultRootWindow(manager), XInternAtom(manager, name, False));
    XSync(manager, False);
}

// The answer of the colour-space facts of window: the text, or "(null)" for none.
static char *facts(GtkWindow *window) {
    char *text = main_sp_window_color_space_facts((uintptr_t)window);
    printf("color space: %s\n", text ? text : "(null)");
    return text;
}

// Whether text is {name, iccSHA256} with name and the digest of bytes, or with both null when name is NULL.
static bool factsAre(const char *text, const char *name, const unsigned char *bytes, cmsUInt32Number length) {
    if (text == NULL) return false;
    JsonParser *parser = json_parser_new();
    bool parsed = json_parser_load_from_data(parser, text, -1, NULL) && JSON_NODE_HOLDS_OBJECT(json_parser_get_root(parser));
    bool matches = false;
    if (parsed) {
        JsonObject *object = json_node_get_object(json_parser_get_root(parser));
        JsonNode *nameNode = json_object_get_member(object, "name");
        JsonNode *digestNode = json_object_get_member(object, "iccSHA256");
        if (json_object_get_size(object) == 2 && nameNode != NULL && digestNode != NULL) {
            if (name == NULL) {
                matches = JSON_NODE_HOLDS_NULL(nameNode) && JSON_NODE_HOLDS_NULL(digestNode);
            } else {
                gchar *digest = g_compute_checksum_for_data(G_CHECKSUM_SHA256, bytes, length);
                matches = JSON_NODE_HOLDS_VALUE(nameNode) && strcmp(json_node_get_string(nameNode), name) == 0 &&
                    JSON_NODE_HOLDS_VALUE(digestNode) && strcmp(json_node_get_string(digestNode), digest) == 0;
                g_free(digest);
            }
        }
    }
    g_object_unref(parser);
    return matches;
}

static Atom monitorName(const char *name) { return XInternAtom(manager, name, False); }

static void setMonitor(const char *name, RROutput output, int x) {
    XRRMonitorInfo *monitor = XRRAllocateMonitor(manager, output != None ? 1 : 0);
    monitor->name = monitorName(name);
    monitor->primary = False;
    monitor->automatic = False;
    monitor->x = x;
    monitor->y = 0;
    monitor->width = SCREEN_WIDTH / 2;
    monitor->height = SCREEN_HEIGHT;
    monitor->mwidth = 169;
    monitor->mheight = 211;
    if (output != None) monitor->outputs[0] = output;
    XRRSetMonitor(manager, DefaultRootWindow(manager), monitor);
    XRRFreeMonitors(monitor);
}

// The index of the monitor name in the list of the X server, or -1.
static int monitorIndex(const char *name) {
    int count = 0;
    XRRMonitorInfo *monitors = XRRGetMonitors(manager, DefaultRootWindow(manager), True, &count);
    int found = -1;
    for (int index = 0; index < count; index++) {
        if (monitors[index].name == monitorName(name)) found = index;
    }
    XRRFreeMonitors(monitors);
    return found;
}

static bool mapped(void *window) { return gtk_widget_get_mapped(window); }

typedef struct {
    GtkWindow *window;
    int x, y;
} positionWait;
static bool positionIs(void *context) {
    positionWait *wait = context;
    int x = 0, y = 0;
    gdk_window_get_position(gtk_widget_get_window(GTK_WIDGET(wait->window)), &x, &y);
    return x == wait->x && y == wait->y;
}

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);
    manager = XOpenDisplay(NULL);
    if (manager == NULL) {
        fprintf(stderr, "FAIL: the check opens no connection to the X server\n");
        return 1;
    }
    mainWindow paged = mainWindowCreate(100, 100, 320, 240, "<body></body>");
    check(main_sp_window_color_space_facts((uintptr_t)paged.window) == NULL, "a window that is not realized has no colour space",
        NULL);
    gtk_widget_show(GTK_WIDGET(paged.window));
    eventWait("the window is mapped", mapped, paged.window);

    char *text = facts(paged.window);
    check(factsAre(text, NULL, NULL, 0), "a monitor without a declared profile gives a window no colour space", text);
    free(text);

    cmsUInt32Number srgbLength = 0, grayLength = 0;
    unsigned char *srgb = profileBytes(cmsCreate_sRGBProfile(), &srgbLength);
    cmsToneCurve *gamma = cmsBuildGamma(NULL, 2.2);
    unsigned char *gray = profileBytes(cmsCreateGrayProfile(cmsD50_xyY(), gamma), &grayLength);
    cmsFreeToneCurve(gamma);

    setProperty("_ICC_PROFILE", XA_CARDINAL, srgb, (int)srgbLength);
    text = facts(paged.window);
    check(factsAre(text, "sRGB built-in", srgb, srgbLength),
          "the colour space of a window is the profile of its monitor with its description and the digest of its bytes", text);
    free(text);

    setProperty("_ICC_PROFILE", XA_CARDINAL, (const unsigned char *)"no profile", 10);
    text = facts(paged.window);
    check(text == NULL, "a property that holds no ICC profile gives no colour space", text);
    free(text);
    setProperty("_ICC_PROFILE", XA_STRING, srgb, (int)srgbLength);
    text = facts(paged.window);
    check(text == NULL, "a property of another type than CARDINAL gives no colour space", text);
    free(text);
    setProperty("_ICC_PROFILE", XA_CARDINAL, srgb, (int)srgbLength);

    // A second monitor whose profile is declared under its index in the list of the X server.
    XRRScreenResources *resources = XRRGetScreenResources(manager, DefaultRootWindow(manager));
    setMonitor("SOKSAK-LEFT", resources->outputs[0], 0);
    setMonitor("SOKSAK-RIGHT", None, SCREEN_WIDTH / 2);
    XRRFreeScreenResources(resources);
    XSync(manager, False);
    int left = monitorIndex("SOKSAK-LEFT"), right = monitorIndex("SOKSAK-RIGHT");
    printf("monitors: left %d, right %d\n", left, right);
    char leftProperty[32], rightProperty[32];
    if (left == 0) snprintf(leftProperty, sizeof leftProperty, "_ICC_PROFILE");
    else snprintf(leftProperty, sizeof leftProperty, "_ICC_PROFILE_%d", left);
    if (right == 0) snprintf(rightProperty, sizeof rightProperty, "_ICC_PROFILE");
    else snprintf(rightProperty, sizeof rightProperty, "_ICC_PROFILE_%d", right);
    setProperty(leftProperty, XA_CARDINAL, srgb, (int)srgbLength);
    setProperty(rightProperty, XA_CARDINAL, gray, (int)grayLength);
    check(left >= 0 && right >= 0 && left != right, "the X server lists the two monitors of the check", NULL);
    text = facts(paged.window);
    check(factsAre(text, "sRGB built-in", srgb, srgbLength), "a window on the left monitor has the profile of the left monitor",
        text);
    free(text);
    // Most of the window lies on the right monitor.
    gtk_window_move(paged.window, SCREEN_WIDTH / 2 - 100, 100);
    positionWait moved = {paged.window, SCREEN_WIDTH / 2 - 100, 100};
    eventWait("the window lies mostly on the right monitor", positionIs, &moved);
    text = facts(paged.window);
    cmsHPROFILE grayProfile = cmsOpenProfileFromMem(gray, grayLength);
    char grayName[256] = "";
    cmsGetProfileInfoASCII(grayProfile, cmsInfoDescription, "en", "US", grayName, sizeof grayName);
    cmsCloseProfile(grayProfile);
    check(factsAre(text, grayName, gray, grayLength), "a window mostly on the right monitor has the profile of the right monitor",
        text);
    free(text);

    // A window that no monitor holds takes the monitor nearest to its centre, as gdk_display_get_monitor_at_window does.
    gtk_window_move(paged.window, SCREEN_WIDTH + 100, 100);
    moved = (positionWait){paged.window, SCREEN_WIDTH + 100, 100};
    eventWait("the window lies outside every monitor on the right", positionIs, &moved);
    text = facts(paged.window);
    check(factsAre(text, grayName, gray, grayLength),
        "a window that no monitor holds has the profile of the monitor nearest to it on the right", text);
    free(text);
    gtk_window_move(paged.window, -1000, 100);
    moved = (positionWait){paged.window, -1000, 100};
    eventWait("the window lies outside every monitor on the left", positionIs, &moved);
    text = facts(paged.window);
    check(factsAre(text, "sRGB built-in", srgb, srgbLength),
        "a window that no monitor holds has the profile of the monitor nearest to it on the left", text);
    free(text);

    deleteProperty(leftProperty);
    deleteProperty(rightProperty);
    deleteProperty("_ICC_PROFILE");
    XRRDeleteMonitor(manager, DefaultRootWindow(manager), monitorName("SOKSAK-LEFT"));
    XRRDeleteMonitor(manager, DefaultRootWindow(manager), monitorName("SOKSAK-RIGHT"));
    XSync(manager, False);
    XCloseDisplay(manager);
    g_free(srgb);
    g_free(gray);
    mainWindowEnd();
    return failures ? 1 : 0;
}

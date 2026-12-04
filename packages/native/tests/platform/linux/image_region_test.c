// An image region of a surface host (docs/spec/native-surfaces.md#image-regions, docs/spec/native-surfaces.md#image-frames-on-linux):
// it stands in the native plane of its host at the insets of its place, reports its raster in device pixels, presents a sealed
// memfd of its raster and keeps the earlier frame at a refusal, whose reason it reports as an error event and in its facts; the
// pointer passes through it to the page; it takes the keys that its surface kept while it waited for it when it shows, reports
// its focus and its keys as input transactions, reports one frame of its window at a request, blurs its frame while a dialog is
// open and reports nothing after its close. A region in the lease mode reports each held frame that it stops holding.
#define _GNU_SOURCE
#include "host_api_image.h"
#include "host_api_input.h"
#include "host_api_webview.h"
#include "support/event_wait.h"
#include "support/input_page.h"
#include "support/main_window.h"
#include "support/records.h"

#include <atk/atk.h>
#include <errno.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>

static int failures;
static void check(bool passed, const char *name, const char *detail) {
    if (passed) fprintf(stdout, "PASS: %s\n", name);
    else fprintf(stderr, "FAIL: %s: %s\n", name, detail ? detail : "(no detail)");
    if (!passed) failures++;
}

// The entries of the callback table that the check does not judge.
#define UNUSED_V(result, name, parameters) static result unused_##name parameters {}
#define UNUSED_R(result, name, parameters) static result unused_##name parameters { return 0; }
#define UNUSED(mode, result, name, parameters, arguments) UNUSED_##mode(result, name, parameters)
SP_HOST_CALLBACKS(UNUSED)

// The events of the regions in their order, each prefixed with the context of its region and a space.
static GPtrArray *events;
static void imageChanged(uintptr_t context, char *json) {
    g_ptr_array_add(events, g_strdup_printf("%lu %s", (unsigned long)context, json));
    eventWake();
}

// The released frames of the regions in the lease mode in their order, each as its context, generation, raster and sequence.
static GPtrArray *releases;
static void imageReleased(uintptr_t context, uint64_t generation, uint64_t raster, int sequence) {
    g_ptr_array_add(releases, g_strdup_printf("%lu %llu %llu %d", (unsigned long)context, (unsigned long long)generation,
                                  (unsigned long long)raster, sequence));
}

static const char *releaseAt(guint index) { return index < releases->len ? g_ptr_array_index(releases, index) : "(none)"; }

static int answers;
static uintptr_t answeredView;
static int answeredResult;
static void delivered(uintptr_t context, int result, sp_input_held *held, uintptr_t view) {
    (void)context, (void)held;
    answers++;
    answeredResult = result;
    answeredView = view;
    eventWake();
}
static bool answered(void *count) { return answers >= *(int *)count; }

// The index of the first event at or after from of the region of context that holds every text of parts, or -1.
static int eventIndex(guint from, uintptr_t context, const char *const *parts) {
    char prefix[32];
    snprintf(prefix, sizeof prefix, "%lu ", (unsigned long)context);
    for (guint index = from; index < events->len; index++) {
        const char *event = g_ptr_array_index(events, index);
        if (strncmp(event, prefix, strlen(prefix)) != 0) continue;
        bool all = true;
        for (const char *const *part = parts; *part && all; part++) all = strstr(event, *part) != NULL;
        if (all) return (int)index;
    }
    return -1;
}

typedef struct {
    guint from;
    uintptr_t context;
    const char *const *parts;
} eventSearch;

static bool eventCame(void *context) {
    eventSearch *search = context;
    return eventIndex(search->from, search->context, search->parts) >= 0;
}

// Waits for an event of the region of context at or after from that holds every text of parts, and returns its index.
static int waitEvent(const char *what, guint from, uintptr_t context, const char *const *parts) {
    eventSearch search = {from, context, parts};
    eventWait(what, eventCame, &search);
    return eventIndex(from, context, parts);
}

static const char *eventAt(int index) { return index >= 0 ? g_ptr_array_index(events, index) : "(none)"; }

// A transfer image as a supplier creates it: a sealed memfd of width × height pixels whose left half has the color left and whose
// right half has the color right, written opaque in the byte order B, G, R, A.
static int transferImage(int width, int height, int seals, unsigned long left, unsigned long right) {
    size_t size = (size_t)width * 4 * height;
    int descriptor = memfd_create("soksak-region-test", MFD_ALLOW_SEALING);
    if (descriptor < 0 || ftruncate(descriptor, (off_t)size) != 0) {
        perror("FAIL: the check creates no memfd");
        exit(1);
    }
    uint8_t *pixels = mmap(NULL, size, PROT_READ | PROT_WRITE, MAP_SHARED, descriptor, 0);
    if (pixels == MAP_FAILED) {
        perror("FAIL: the check maps no memfd");
        exit(1);
    }
    for (int y = 0; y < height; y++) {
        for (int x = 0; x < width; x++) {
            uint8_t *at = pixels + ((size_t)y * width + x) * 4;
            unsigned long rgb = x < width / 2 ? left : right;
            at[0] = rgb & 0xff, at[1] = (rgb >> 8) & 0xff, at[2] = (rgb >> 16) & 0xff, at[3] = 0xff;
        }
    }
    munmap(pixels, size);
    if (seals && fcntl(descriptor, F_ADD_SEALS, seals) != 0) {
        perror("FAIL: the check seals no memfd");
        exit(1);
    }
    return descriptor;
}

static const int SEALS = F_SEAL_SHRINK | F_SEAL_GROW;

// Whether the window shows neither color of the frame at the last column of its left half, which only a blur mixes there.
static bool edgeMixed(void *window) {
    unsigned long edge = mainWindowPixel(window, 239, 45);
    return edge != 0xc04020 && edge != 0x2080e0;
}

// Presses and releases a key through the library and reports whether both were accepted.
static bool type(inputPage *page, const char *key) {
    int down = main_sp_input_key((uintptr_t)page->window, key, NULL, 0, true, NULL);
    int up = main_sp_input_key((uintptr_t)page->window, key, NULL, 0, false, NULL);
    return down == SP_INPUT_DELIVERED && up == SP_INPUT_DELIVERED;
}

// A shown surface host of the main web view at (x, y) of size width × height.
static void *shownSurface(uintptr_t window, double x, double y, double width, double height) {
    void *surface = main_sp_surface_create(window);
    main_webviewSetFrame(surface, x, y, width, height);
    main_webviewSetSurfaceHidden(surface, false);
    return surface;
}

static bool hasText(const char *text, const char *part) { return text && strstr(text, part) != NULL; }

int main(int argc, char **argv) {
    inputPageStart(&argc, &argv);
    events = g_ptr_array_new_with_free_func(g_free);
    releases = g_ptr_array_new_with_free_func(g_free);
#define FIELD(mode, result, name, parameters, arguments) .name = unused_##name,
    sp_host_callbacks table = {SP_HOST_CALLBACKS(FIELD)};
#undef FIELD
    table.image_changed = imageChanged;
    table.image_released = imageReleased;
    table.input_delivered = delivered;
    const char *installFailure = sp_host_callbacks_install(&table);
    if (installFailure) {
        fprintf(stderr, "FAIL: the callback table does not install: %s\n", installFailure);
        return 1;
    }
    if (!sp_event_set_boot("region-test")) {
        fprintf(stderr, "FAIL: the boot identifier is refused\n");
        return 1;
    }
    testRecordsStoreEverything();
    inputPage *page = inputPageOpen(0, 0);
    uintptr_t window = (uintptr_t)page->window;
    char *failure = nativeWindowSetMainWebview(window);
    check(!failure, "the window registers its main web view", failure);
    free(failure);

    // A region stands in a surface host.
    void *surface = shownSurface(window, 150, 20, 200, 100);
    check(imageCreate(page->view, "screen", 1, 0) == NULL, "a region of a handle that is no surface host is refused", NULL);
    void *region = imageCreate(surface, "screen", 1, 0);
    check(region != NULL, "a region is created in a surface host", NULL);
    double raster[3] = {0};
    check(!main_sp_region_raster(region, raster), "a region that is not placed has no raster", NULL);
    check(main_sp_region_surface_placed(region), "the surface of the region has a size", NULL);

    // The place sets the region at the insets of the surface, and the raster follows at once.
    main_sp_region_place(region, 10, 20, 30, 40, true);
    check(main_sp_region_raster(region, raster) && raster[0] == 160 && raster[1] == 40 && raster[2] == 1,
        "the raster is the size of the surface less the insets, in device pixels, and the scale of the window", NULL);
    const char *facts = main_sp_region_facts(region);
    check(hasText(facts, "\"frame\":{\"x\":160.0,\"y\":40.0,\"width\":160.0,\"height\":40.0}") && hasText(facts, "\"visible\":true") &&
              hasText(facts, "\"placed\":true") && hasText(facts, "\"error\":null"),
        "the facts report the frame of the region in the coordinates of the page", facts);
    free((void *)facts);

    // A sealed memfd of the raster is presented, and the window shows it.
    int frame = transferImage(160, 40, SEALS, 0xc04020, 0x2080e0);
    bool presented = main_sp_region_present(region, (unsigned)frame, NULL, 160, 40, 1, 1, 2, 3);
    char *presentError = main_sp_region_last_error(region);
    check(presented, "a sealed memfd of the raster is presented", presentError);
    free(presentError);
    check(fcntl(frame, F_GETFD) != -1, "the caller keeps the descriptor of a presented frame", strerror(errno));
    close(frame);
    mainWindowWaitPixel(page->window, 165, 45, 0xc04020, "the window shows the left half of the frame");
    check(mainWindowPixel(page->window, 310, 75) == 0x2080e0, "the window shows the right half of the frame", NULL);
    facts = main_sp_region_facts(region);
    check(hasText(facts, "\"presented\":{\"width\":160,\"height\":40,\"scale\":1.0,\"generation\":1,\"raster\":2,\"sequence\":3}"),
        "the facts report the identity of the presented frame", facts);
    free((void *)facts);
    check(main_sp_region_last_error(region) == NULL, "a presented frame leaves no error", NULL);

    // A refused frame leaves the earlier frame and reports its reason.
    guint from = events->len;
    int narrow = transferImage(150, 40, SEALS, 0, 0);
    check(!main_sp_region_present(region, (unsigned)narrow, NULL, 150, 40, 1, 1, 2, 4), "a frame of another size is refused", NULL);
    close(narrow);
    char *error = main_sp_region_last_error(region);
    check(error && strcmp(error, "size") == 0, "the last error names the size", error);
    free(error);
    const char *const sizeError[] = {"\"type\":\"error\"", "\"reason\":\"size\"", "\"cids\":[\"region-test.", NULL};
    int index = waitEvent("the error event of the size", from, 1, sizeError);
    check(index >= 0, "the region reports the refusal as an error event with its correlation identifier", eventAt(index));
    int unsealed = transferImage(160, 40, 0, 0, 0);
    check(!main_sp_region_present(region, (unsigned)unsealed, NULL, 160, 40, 1, 1, 2, 5), "a memfd without seals is refused", NULL);
    error = main_sp_region_last_error(region);
    check(error && strcmp(error, "unsupported") == 0, "the last error names the missing seals", error);
    free(error);
    check(!main_sp_region_present(region, (unsigned)unsealed, NULL, 160, 40, 1, 1, 2, 6) &&
              (error = main_sp_region_last_error(region)) && strcmp(error, "unsupported") == 0,
        "a refusal is reported again at the next refused frame", NULL);
    free(error);
    close(unsealed);
    check(!main_sp_region_present(region, (unsigned)unsealed, NULL, 160, 40, 1, 1, 2, 7) &&
              (error = main_sp_region_last_error(region)) && strcmp(error, "notFound") == 0,
        "a descriptor that is not open is refused as notFound", NULL);
    free(error);
    unsigned char nonce[16] = {0};
    int nonced = transferImage(160, 40, SEALS, 0, 0);
    check(!main_sp_region_present(region, (unsigned)nonced, nonce, 160, 40, 1, 1, 2, 8) &&
              (error = main_sp_region_last_error(region)) && strcmp(error, "unsupported") == 0,
        "a frame with a nonce is refused as unsupported, because a memfd token has none", NULL);
    free(error);
    close(nonced);
    facts = main_sp_region_facts(region);
    check(hasText(facts, "\"error\":\"unsupported\"") && hasText(facts, "\"sequence\":3}"),
        "the facts keep the last refusal and the identity of the frame that the region shows", facts);
    free((void *)facts);
    check(mainWindowPixel(page->window, 165, 45) == 0xc04020, "a refused frame leaves the earlier frame on the screen", NULL);

    // The pointer passes through the region to the page.
    int expected = answers + 1;
    injectPointer(window, strdup("main"), 200, 60, 0, 0, 0, 0, 0, 1);
    eventWait("the move over the region", answered, &expected);
    expected = answers + 1;
    injectPointer(window, strdup("main"), 200, 60, 1, 0, 0, 0, 1, 1);
    eventWait("the press over the region", answered, &expected);
    char *pressDetail = g_strdup_printf("the press reached %p, the page is %p, the result was %d", (void *)answeredView, page->view,
        answeredResult);
    check(answeredView == (uintptr_t)page->view, "a press over the region reaches the page", pressDetail);
    g_free(pressDetail);
    expected = answers + 1;
    injectPointer(window, strdup("main"), 200, 60, 3, 0, 0, 0, 1, 1);
    eventWait("the release over the region", answered, &expected);
    // The release of a left press on the workbench of a window that holds a surface opens the wait for the decision of the
    // workbench, which holds the keys of the window until the workbench decides (native-surfaces.md#keyboard-of-a-surface).
    main_sp_window_keys_decided(window);

    // A surface that waits for its region keeps the keys, and the region takes the keyboard and the keys when it shows.
    void *waiting = shownSurface(window, 150, 150, 200, 100);
    main_sp_surface_focus_for_region(waiting);
    check(gtk_window_get_focus(page->window) == waiting, "the surface that waits for its region holds the keyboard", NULL);
    check(type(page, "a") && type(page, "b"), "the keys for the waiting surface are accepted", NULL);
    void *late = imageCreate(waiting, "late", 2, 0);
    from = events->len;
    testRecordsClear();
    main_sp_region_place(late, 0, 0, 0, 0, true);
    check(gtk_window_get_focus(page->window) == late, "the region takes the keyboard when it shows", NULL);
    const char *const firstKey[] = {"\"type\":\"insert\",\"text\":\"a\"", NULL};
    const char *const secondKey[] = {"\"type\":\"insert\",\"text\":\"b\"", NULL};
    int first = waitEvent("the first kept key", from, 2, firstKey);
    int second = waitEvent("the second kept key", from, 2, secondKey);
    check(first >= 0 && second > first, "the region receives the kept keys in their order", eventAt(second));
    main_sp_surface_close(waiting);
    check(testRecordFind("native.surface.keys_dropped", "reason", "closed") == NULL,
        "the close of the surface drops no key that its region received", NULL);

    // The focus of a region is reported in an input transaction, and a key is an action.
    from = events->len;
    main_sp_region_focus(region);
    check(gtk_window_get_focus(page->window) == region, "the region takes the keyboard at its focus", NULL);
    const char *const focused[] = {"\"type\":\"input\"", "{\"type\":\"focus\",\"focused\":true}", NULL};
    index = waitEvent("the focus report", from, 1, focused);
    check(index >= 0, "the region reports its focus", eventAt(index));
    from = events->len;
    check(type(page, "ArrowLeft"), "the arrow key is accepted", NULL);
    const char *const arrow[] = {"{\"type\":\"key\",\"key\":\"Left\",\"shift\":false,\"alt\":false,\"ctrl\":false}", NULL};
    index = waitEvent("the arrow key", from, 1, arrow);
    check(index >= 0, "a named key is a key action", eventAt(index));
    from = events->len;
    check(main_sp_input_key(window, "c", NULL, 2, true, NULL) == SP_INPUT_DELIVERED, "the control key is accepted", NULL);
    const char *const control[] = {"{\"type\":\"key\",\"key\":\"Char\",\"text\":\"c\",\"shift\":false,\"alt\":false,\"ctrl\":true}", NULL};
    index = waitEvent("the control key", from, 1, control);
    check(index >= 0, "a key with Control is a key action of its character", eventAt(index));
    main_sp_input_key(window, "c", NULL, 2, false, NULL);

    // The caret places the candidate window, the text is the accessible description, and the background blurs the frame.
    main_sp_region_caret(region, 4, 5, 1, 12);
    main_sp_region_text(region, "screen text");
    AtkObject *accessible = gtk_widget_get_accessible(region);
    const char *description = accessible ? atk_object_get_description(accessible) : NULL;
    check(description && strcmp(description, "screen text") == 0, "the text of the region is its accessible description",
        description);
    main_sp_region_background(region, true);
    facts = main_sp_region_facts(region);
    check(hasText(facts, "\"blurred\":true"), "the facts report the blur", facts);
    free((void *)facts);
    eventWait("the blur mixes the colors at the edge of the halves", edgeMixed, page->window);
    mainWindowWaitPixel(page->window, 165, 45, 0xc04020, "the blurred frame keeps the color away from its edge");
    main_sp_region_background(region, false);
    mainWindowWaitPixel(page->window, 239, 45, 0xc04020, "the frame shows without the blur again");

    // A request of a frame is answered at the next frame of the window.
    from = events->len;
    main_sp_region_want_frame(region);
    const char *const frameReport[] = {"{\"type\":\"frame\",\"refreshRate\":", NULL};
    index = waitEvent("the frame report", from, 1, frameReport);
    check(index >= 0, "the region reports the requested frame", eventAt(index));

    // A hidden place hides the region and gives its keyboard to the page, and the close removes the region, gives its keyboard to
    // the page and reports nothing more.
    main_sp_region_place(region, 10, 20, 30, 40, false);
    facts = main_sp_region_facts(region);
    check(hasText(facts, "\"visible\":false"), "a hidden place hides the region", facts);
    free((void *)facts);
    check(gtk_window_get_focus(page->window) == GTK_WIDGET(page->view), "a hidden region gives the keyboard to the page", NULL);
    main_sp_region_place(region, 10, 20, 30, 40, true);
    main_sp_region_focus(region);
    check(gtk_window_get_focus(page->window) == region, "the shown region takes the keyboard again", NULL);
    main_sp_region_close(region);
    check(gtk_window_get_focus(page->window) == GTK_WIDGET(page->view), "the close of the focused region gives the keyboard to the page",
        NULL);

    // The hide and the close of a region that holds the keyboard during an open left press move the keyboard to the surface at the
    // release, as each move of the keyboard waits for it. The press on the page gives the page the keyboard, so the region takes
    // it during the press as a click of a person gives it: GTK moves the focus of the window to the widget.
    void *pressed = imageCreate(surface, "pressed", 3, 0);
    main_sp_region_place(pressed, 10, 20, 30, 40, true);
    for (int step = 0; step < 2; step++) {
        expected = answers + 1;
        injectPointer(window, strdup("main"), 50, 150, 1, 0, 0, 0, 1, 1);
        eventWait("the press on the page", answered, &expected);
        gtk_widget_grab_focus(pressed);
        check(gtk_window_get_focus(page->window) == pressed, "the region takes the keyboard during the press", NULL);
        if (step == 0) main_sp_region_place(pressed, 10, 20, 30, 40, false);
        else main_sp_region_close(pressed);
        check(gtk_window_get_focus(page->window) == NULL, step == 0
            ? "the hide of a region that holds the keyboard during a press leaves the move to the release"
            : "the close of a region that holds the keyboard during a press leaves the move to the release", NULL);
        expected = answers + 1;
        injectPointer(window, strdup("main"), 50, 150, 3, 0, 0, 0, 1, 1);
        eventWait("the release on the page", answered, &expected);
        check(gtk_window_get_focus(page->window) == GTK_WIDGET(page->view), step == 0
            ? "the release gives the keyboard of the hidden region to its surface"
            : "the release gives the keyboard of the closed region to its surface", NULL);
        main_sp_window_keys_decided(window);
        if (step == 0) main_sp_region_place(pressed, 10, 20, 30, 40, true);
    }
    testRecordsClear();
    check(main_sp_region_facts(region) == NULL, "a closed region has no facts", NULL);
    check(testRecordFind("native.record.error", NULL, NULL) != NULL, "a call with a closed region is written to the log", NULL);

    // A region in the lease mode presents the file of a frame and holds it until a frame of another file replaces it or the region
    // closes, and reports each frame whose file it stops holding with the identity of that frame.
    void *leased = imageCreate(surface, "leased", 99, 7);
    check(leased != NULL, "a region in the lease mode is created", NULL);
    main_sp_region_place(leased, 10, 20, 30, 40, true);
    int heldFirst = transferImage(160, 40, SEALS, 0x30d0d0, 0xe0e020);
    check(main_sp_region_present(leased, (unsigned)heldFirst, NULL, 160, 40, 1, 4, 5, 1), "a region in the lease mode presents a frame",
        NULL);
    close(heldFirst);
    mainWindowWaitPixel(page->window, 165, 45, 0x30d0d0, "the window shows the held frame after the caller closed its descriptor");
    check(releases->len == 0, "the first held frame releases nothing", releaseAt(0));
    int narrowLease = transferImage(150, 40, SEALS, 0, 0);
    check(!main_sp_region_present(leased, (unsigned)narrowLease, NULL, 150, 40, 1, 4, 5, 2) && releases->len == 0,
        "a refused frame of a region in the lease mode releases nothing", releaseAt(0));
    close(narrowLease);
    int heldSecond = transferImage(160, 40, SEALS, 0x602080, 0x10a050);
    check(main_sp_region_present(leased, (unsigned)heldSecond, NULL, 160, 40, 1, 4, 5, 3), "a frame of another file is presented", NULL);
    check(releases->len == 1 && strcmp(releaseAt(0), "7 4 5 1") == 0,
        "a frame of another file releases the replaced frame with its identity to the receiver of the lease", releaseAt(0));
    check(main_sp_region_present(leased, (unsigned)heldSecond, NULL, 160, 40, 1, 4, 5, 4) && releases->len == 1,
        "the held file sent again releases nothing", releaseAt(1));
    close(heldSecond);
    mainWindowWaitPixel(page->window, 165, 45, 0x602080, "the window shows the frame of the other file");
    main_sp_region_close(leased);
    check(releases->len == 2 && strcmp(releaseAt(1), "7 4 5 4") == 0, "the close releases the held frame before it returns",
        releaseAt(1));
    void *closedWithSurface = imageCreate(surface, "leased-with-surface", 98, 8);
    main_sp_region_place(closedWithSurface, 10, 20, 30, 40, true);
    int heldThird = transferImage(160, 40, SEALS, 0x30d0d0, 0xe0e020);
    check(main_sp_region_present(closedWithSurface, (unsigned)heldThird, NULL, 160, 40, 1, 6, 7, 1), "a later leased frame is presented",
        NULL);
    close(heldThird);

    main_sp_surface_close(surface);
    check(releases->len == 3 && strcmp(releaseAt(2), "8 6 7 1") == 0,
        "the close of the surface releases the held frame of its region in the lease mode", releaseAt(2));
    mainWindowEnd();
    return failures ? 1 : 0;
}

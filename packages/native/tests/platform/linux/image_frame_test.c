// The view of the frames of an image region takes each frame from the descriptor of a sealed memfd, checks it, copies it into
// storage of its own and paints it at the next paint of its window (docs/spec/native-surfaces.md#linux). A refused frame names
// its reason and leaves the earlier frame on the screen, and a write of the supplier into its memfd after the frame was accepted
// changes nothing on the screen. In the lease mode the view holds the file of the frame instead, until a frame of another file
// replaces it or the view drops it.
#define _GNU_SOURCE
#include "image_frame_linux.h"
#include "support/event_wait.h"
#include "support/main_window.h"

#include <errno.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>

#define WIDTH 64
#define HEIGHT 48

static int failures;
static void check(bool passed, const char *name, const char *detail) {
    if (passed) fprintf(stdout, "PASS: %s\n", name);
    else fprintf(stderr, "FAIL: %s: %s\n", name, detail ? detail : "(no detail)");
    if (!passed) failures++;
}

// A transfer image as a supplier creates it: a memfd of size bytes that holds rows of width × 4 bytes, whose top rows up to half
// the height have the color top on their left half and right on their right half, and whose lower rows have the color bottom.
// Each color is 0xRRGGBB and is written opaque in the byte order B, G, R, A. seals are added after the pixels are written.
static int transferImage(int width, int height, off_t size, unsigned int flags, int seals, unsigned long top,
    unsigned long right, unsigned long bottom) {
    int descriptor = memfd_create("soksak-frame-test", flags);
    if (descriptor < 0 || ftruncate(descriptor, size) != 0) {
        perror("FAIL: the check creates no memfd");
        exit(1);
    }
    // A memfd without bytes has no pixels and cannot be mapped.
    uint8_t *pixels = size > 0 ? mmap(NULL, size, PROT_READ | PROT_WRITE, MAP_SHARED, descriptor, 0) : NULL;
    if (pixels == MAP_FAILED) {
        perror("FAIL: the check maps no memfd");
        exit(1);
    }
    for (int y = 0; y < height; y++) {
        for (int x = 0; x < width; x++) {
            size_t at = ((size_t)y * width + x) * 4;
            if (at + 4 > (size_t)size) continue;
            unsigned long rgb = y >= height / 2 ? bottom : x >= width / 2 ? right : top;
            pixels[at] = rgb & 0xff;
            pixels[at + 1] = (rgb >> 8) & 0xff;
            pixels[at + 2] = (rgb >> 16) & 0xff;
            pixels[at + 3] = 0xff;
        }
    }
    if (pixels) munmap(pixels, size);
    if (seals && fcntl(descriptor, F_ADD_SEALS, seals) != 0) {
        perror("FAIL: the check seals no memfd");
        exit(1);
    }
    return descriptor;
}

static int sealedImage(unsigned long top, unsigned long right, unsigned long bottom) {
    return transferImage(WIDTH, HEIGHT, (off_t)WIDTH * 4 * HEIGHT, MFD_ALLOW_SEALING, F_SEAL_SHRINK | F_SEAL_GROW, top, right,
        bottom);
}

// Fills the pixels of a sealed memfd with one color, as a supplier that reuses its transfer image after the answer does.
static void overwrite(int descriptor, unsigned long rgb) {
    size_t size = (size_t)WIDTH * 4 * HEIGHT;
    uint8_t *pixels = mmap(NULL, size, PROT_READ | PROT_WRITE, MAP_SHARED, descriptor, 0);
    if (pixels == MAP_FAILED) {
        perror("FAIL: the check maps no memfd");
        exit(1);
    }
    for (size_t at = 0; at < size; at += 4) {
        pixels[at] = rgb & 0xff, pixels[at + 1] = (rgb >> 8) & 0xff, pixels[at + 2] = (rgb >> 16) & 0xff, pixels[at + 3] = 0xff;
    }
    munmap(pixels, size);
}

static GtkWindow *window;
static GtkWidget *view;
static int paints;

static void afterPaint(GdkFrameClock *clock, gpointer unused) {
    (void)clock, (void)unused;
    paints++;
}

static bool painted(void *context) { return paints > *(int *)context; }

// Asks the window for a paint of the view and waits until its frame clock ended that paint.
static void waitPaint(void) {
    int before = paints;
    gtk_widget_queue_draw(view);
    eventWait("the window paints the view again", painted, &before);
}

static bool sameColors(unsigned long top, unsigned long right, unsigned long bottom) {
    return mainWindowPixel(window, 8, 8) == top && mainWindowPixel(window, WIDTH - 8, 8) == right &&
        mainWindowPixel(window, 8, HEIGHT - 8) == bottom;
}

// Presents descriptor and checks that the view refuses it with reason and that the window still shows the earlier colors.
static void refused(const char *name, int descriptor, int width, int height, double scale, const char *reason) {
    char *detail = NULL;
    const char *answer = sp_image_frame_present(view, descriptor, width, height, scale, &detail);
    char text[512];
    snprintf(text, sizeof text, "answer %s, detail %s", answer ? answer : "accepted", detail ? detail : "(none)");
    check(answer != NULL && strcmp(answer, reason) == 0 && detail != NULL && detail[0] != '\0', name, text);
    g_free(detail);
    waitPaint();
    check(sameColors(0xc04020, 0x2080e0, 0x10a050), "a refused frame leaves the earlier frame on the screen", name);
}

static bool mapped(void *context) {
    (void)context;
    GtkAllocation allocation;
    gtk_widget_get_allocation(view, &allocation);
    return gtk_widget_get_mapped(view) && allocation.width == WIDTH && allocation.height == HEIGHT;
}

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);
    window = GTK_WINDOW(gtk_window_new(GTK_WINDOW_TOPLEVEL));
    gtk_window_move(window, 0, 0);
    gtk_window_set_default_size(window, WIDTH, HEIGHT);
    gtk_window_set_resizable(window, FALSE);
    view = sp_image_frame_view_new();
    gtk_widget_set_size_request(view, WIDTH, HEIGHT);
    gtk_container_add(GTK_CONTAINER(window), view);
    gtk_widget_show_all(GTK_WIDGET(window));
    eventWait("the view is mapped at its size", mapped, NULL);
    g_signal_connect(gtk_widget_get_frame_clock(view), "after-paint", G_CALLBACK(afterPaint), NULL);

    double shown[3];
    check(!sp_image_frame_presented(view, shown), "a view without a frame reports none", NULL);

    // A frame before any accepted frame is refused like any other: the view keeps showing nothing.
    int unsealed = transferImage(WIDTH, HEIGHT, (off_t)WIDTH * 4 * HEIGHT, MFD_ALLOW_SEALING, 0, 0xffffff, 0xffffff, 0xffffff);
    char *detail = NULL;
    const char *answer = sp_image_frame_present(view, unsealed, WIDTH, HEIGHT, 1, &detail);
    check(answer != NULL && strcmp(answer, "unsupported") == 0 && !sp_image_frame_presented(view, shown),
        "a memfd without seals is refused as unsupported before the first frame", detail);
    g_free(detail);

    int first = sealedImage(0xc04020, 0x2080e0, 0x10a050);
    detail = NULL;
    answer = sp_image_frame_present(view, first, WIDTH, HEIGHT, 1, &detail);
    check(answer == NULL && detail == NULL, "a sealed memfd of the raster of the view is accepted", detail);
    g_free(detail);
    mainWindowWaitPixel(window, 8, 8, 0xc04020, "the window shows the top left color of the frame");
    check(sameColors(0xc04020, 0x2080e0, 0x10a050),
        "the window shows the rows top first and the bytes of each pixel in the order B, G, R, A", NULL);
    check(fcntl(first, F_GETFD) != -1, "the caller keeps the descriptor of an accepted frame", strerror(errno));
    check(sp_image_frame_presented(view, shown) && shown[0] == WIDTH && shown[1] == HEIGHT && shown[2] == 1,
        "the view reports the size and scale of the frame that it shows", NULL);

    // The supplier may reuse its transfer image once the frame is answered: the view shows its own copy.
    overwrite(first, 0x000000);
    waitPaint();
    check(sameColors(0xc04020, 0x2080e0, 0x10a050), "a write into the memfd after the answer changes nothing on the screen", NULL);
    close(first);

    refused("a descriptor that is not open is refused as notFound", unsealed + 1000, WIDTH, HEIGHT, 1, "notFound");
    refused("a memfd without seals is refused as unsupported", unsealed, WIDTH, HEIGHT, 1, "unsupported");
    close(unsealed);
    int shrinkOnly = transferImage(WIDTH, HEIGHT, (off_t)WIDTH * 4 * HEIGHT, MFD_ALLOW_SEALING, F_SEAL_SHRINK, 0, 0, 0);
    refused("a memfd that may still grow is refused as unsupported", shrinkOnly, WIDTH, HEIGHT, 1, "unsupported");
    close(shrinkOnly);
    int notSealable = transferImage(WIDTH, HEIGHT, (off_t)WIDTH * 4 * HEIGHT, 0, 0, 0, 0, 0);
    refused("a memfd created without sealing is refused as unsupported", notSealable, WIDTH, HEIGHT, 1, "unsupported");
    close(notSealable);
    int pipes[2];
    if (pipe(pipes) != 0) {
        perror("FAIL: the check creates no pipe");
        return 1;
    }
    refused("a descriptor that is not a memfd is refused as unsupported", pipes[0], WIDTH, HEIGHT, 1, "unsupported");
    close(pipes[0]);
    close(pipes[1]);
    int shortImage = transferImage(WIDTH, HEIGHT, (off_t)WIDTH * 4 * HEIGHT - 4, MFD_ALLOW_SEALING, F_SEAL_SHRINK | F_SEAL_GROW,
        0, 0, 0);
    refused("a memfd whose size is not width × 4 × height is refused as size", shortImage, WIDTH, HEIGHT, 1, "size");
    close(shortImage);
    int narrow = transferImage(WIDTH - 2, HEIGHT, (off_t)(WIDTH - 2) * 4 * HEIGHT, MFD_ALLOW_SEALING, F_SEAL_SHRINK | F_SEAL_GROW,
        0, 0, 0);
    refused("a frame of another size than the raster of the view is refused as size", narrow, WIDTH - 2, HEIGHT, 1, "size");
    close(narrow);
    int empty = transferImage(0, 0, 0, MFD_ALLOW_SEALING, F_SEAL_SHRINK | F_SEAL_GROW, 0, 0, 0);
    refused("a frame without pixels is refused as size", empty, 0, 0, 1, "size");
    close(empty);
    int scaled = sealedImage(0, 0, 0);
    refused("a frame of another scale than the window is refused as scale", scaled, WIDTH, HEIGHT, 2, "scale");
    close(scaled);

    int second = sealedImage(0x30d0d0, 0xe0e020, 0x602080);
    detail = NULL;
    answer = sp_image_frame_present(view, second, WIDTH, HEIGHT, 1, &detail);
    check(answer == NULL, "a later frame of the same size is accepted", detail);
    g_free(detail);
    close(second);
    mainWindowWaitPixel(window, 8, 8, 0x30d0d0, "the window shows the later frame");
    check(sameColors(0x30d0d0, 0xe0e020, 0x602080), "the later frame replaces every pixel of the earlier one", NULL);

    // In the lease mode the view presents the file itself and holds it after the caller closed its descriptor, so a write into
    // the held file shows at the next paint.
    check(!sp_image_frame_drop(view), "the drop of a copy reports no held file", NULL);
    int leased = sealedImage(0xc04020, 0x2080e0, 0x10a050);
    bool ended = true;
    detail = NULL;
    answer = sp_image_frame_hold(view, leased, WIDTH, HEIGHT, 1, &ended, &detail);
    check(answer == NULL && !ended, "a sealed memfd is held, and the first held frame ends no hold", detail);
    g_free(detail);
    mainWindowWaitPixel(window, 8, 8, 0xc04020, "the window shows the held frame");
    overwrite(leased, 0x204060);
    close(leased);
    waitPaint();
    mainWindowWaitPixel(window, 8, 8, 0x204060, "a write into the held file after the caller closed it shows at a paint");

    // A refusal keeps the held file, and the held file sent again ends no hold.
    int other = sealedImage(0x30d0d0, 0xe0e020, 0x602080);
    ended = true;
    detail = NULL;
    answer = sp_image_frame_hold(view, other, WIDTH, HEIGHT, 2, &ended, &detail);
    check(answer != NULL && strcmp(answer, "scale") == 0 && !ended, "a refused held frame ends no hold", detail);
    g_free(detail);
    waitPaint();
    check(sameColors(0x204060, 0x204060, 0x204060), "a refused held frame leaves the held frame on the screen", NULL);
    ended = true;
    detail = NULL;
    answer = sp_image_frame_hold(view, other, WIDTH, HEIGHT, 1, &ended, &detail);
    check(answer == NULL && ended, "a frame of another file ends the hold of the earlier file", detail);
    g_free(detail);
    ended = true;
    detail = NULL;
    answer = sp_image_frame_hold(view, other, WIDTH, HEIGHT, 1, &ended, &detail);
    check(answer == NULL && !ended, "the held file sent again ends no hold", detail);
    g_free(detail);
    mainWindowWaitPixel(window, 8, 8, 0x30d0d0, "the window shows the frame of the other file");
    close(other);
    check(sp_image_frame_drop(view) && !sp_image_frame_presented(view, shown), "the drop ends the hold and the view shows no frame",
        NULL);

    mainWindowEnd();
    return failures ? 1 : 0;
}

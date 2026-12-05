// A core root buffer is an anonymous mapping of its own of whole pages, one page for an empty file, that holds every byte of its
// length and is unmapped by its release (packages/native/src/platform/linux/document_view.h).
#include "host_api_document.h"

#include <errno.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>

static int failures;
static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

// Whether every page of the range is mapped: mincore fails with ENOMEM for a range with an unmapped page.
static bool mapped(void *start, size_t size) {
    unsigned char residency[64];
    if (mincore(start, size, residency) == 0) return true;
    if (errno != ENOMEM) {
        perror("FAIL: mincore");
        _exit(1);
    }
    return false;
}

int main(void) {
    size_t page = (size_t)sysconf(_SC_PAGESIZE);
    const size_t lengths[] = {0, 1, page, page + 1, 3 * page - 7};
    for (size_t index = 0; index < sizeof lengths / sizeof lengths[0]; index++) {
        size_t length = lengths[index];
        size_t pages = (length > 0 ? length + page - 1 : page) / page * page;
        char name[160];
        unsigned char *buffer = coreRootBufferCreate(length);
        snprintf(name, sizeof name, "a buffer of %zu bytes is created", length);
        check(buffer != NULL, name);
        if (!buffer) continue;
        snprintf(name, sizeof name, "a buffer of %zu bytes starts at a page and maps %zu bytes", length, pages);
        check((uintptr_t)buffer % page == 0 && mapped(buffer, pages), name);
        memset(buffer, 0xa5, length);
        bool kept = true;
        for (size_t byte = 0; byte < length; byte++) kept = kept && buffer[byte] == 0xa5;
        snprintf(name, sizeof name, "a buffer of %zu bytes keeps each written byte", length);
        check(kept, name);
        coreRootBufferRelease(buffer, length);
        snprintf(name, sizeof name, "the release of a buffer of %zu bytes unmaps its pages", length);
        check(!mapped(buffer, pages), name);
    }
    unsigned char *first = coreRootBufferCreate(0), *second = coreRootBufferCreate(0);
    check(first && second && first != second, "two empty buffers are two mappings");
    if (first) coreRootBufferRelease(first, 0);
    if (second) coreRootBufferRelease(second, 0);
    return failures ? 1 : 0;
}

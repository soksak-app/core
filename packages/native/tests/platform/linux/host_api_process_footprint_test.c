// The footprint of a process on Linux (host_api_process_footprint.h): the library reads the resident anonymous memory, the swapped
// memory and the resident size from /proc/<pid>/status and the resident graphics memory from the DRM entries of /proc/<pid>/fdinfo.
// Memory that the process writes raises its internal part and its total, and a process that no longer exists fails at the read of
// its status with the reason of the kernel.
#define _GNU_SOURCE
#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/wait.h>
#include <unistd.h>
#include "host_api_process_footprint.h"
#include "process_footprint_linux.h"

static int failures;

static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

typedef struct {
    int code;
    uint64_t values[9];
    int step;
    uint32_t count;
    uint32_t expected;
    int negativeLedger;
    int64_t negativeValue;
} footprint;

static footprint readFootprint(int pid) {
    footprint result;
    memset(&result, 0xa5, sizeof result);
    result.code = hostProcessFootprint(pid, result.values, &result.step, &result.count, &result.expected, &result.negativeLedger,
        &result.negativeValue);
    return result;
}

int main(void) {
    footprint before = readFootprint(getpid());
    printf("footprint of the check: code %d step %d count %u/%u total %llu internal %llu compressed %llu purgeable %llu graphics "
           "%llu media %llu network %llu neural %llu resident %llu KB\n",
        before.code, before.step, before.count, before.expected, (unsigned long long)before.values[0],
        (unsigned long long)before.values[1], (unsigned long long)before.values[2], (unsigned long long)before.values[3],
        (unsigned long long)before.values[4], (unsigned long long)before.values[5], (unsigned long long)before.values[6],
        (unsigned long long)before.values[7], (unsigned long long)before.values[8]);
    check(before.code == 0 && before.step == 0 && before.count == before.expected && before.expected == 3
            && before.negativeLedger == -1 && before.negativeValue == 0,
        "the footprint of a running process is read with each field of its status and no negative part");
    check(before.values[1] > 0 && before.values[8] >= before.values[1],
        "a running process has resident anonymous memory, which its resident size holds");
    check(before.values[0] == before.values[1] + before.values[2] + before.values[4],
        "the total is the sum of the internal, the compressed and the graphics parts");
    check(before.values[3] == 0 && before.values[5] == 0 && before.values[6] == 0 && before.values[7] == 0,
        "Linux keeps no purgeable, media, network or neural part");

    // 64 MiB that the process writes are resident anonymous memory until the kernel swaps them.
    size_t size = 64u << 20;
    char *memory = mmap(NULL, size, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (memory == MAP_FAILED) {
        perror("mmap");
        return 2;
    }
    memset(memory, 1, size);
    footprint after = readFootprint(getpid());
    check(after.code == 0 && after.values[1] + after.values[2] >= before.values[1] + before.values[2] + 60 * 1024
            && after.values[0] >= before.values[0] + 60 * 1024,
        "written anonymous memory raises the internal part and the total");
    munmap(memory, size);

    // The DRM clients of the descriptors of a process: two descriptors of one client count once, the units of the kernel are
    // read, and a descriptor of another kind adds nothing.
    GHashTable *clients = g_hash_table_new_full(g_int64_hash, g_int64_equal, g_free, NULL);
    uint64_t graphics = 0;
    const char *first = "pos:\t0\nflags:\t02100002\nmnt_id:\t26\nino:\t1029\ndrm-driver:\tamdgpu\ndrm-client-id:\t7\n"
                        "drm-total-vram:\t8192 KiB\ndrm-resident-vram:\t4096 KiB\ndrm-resident-gtt:\t2 MiB\n";
    sp_process_footprint_add_drm_client(first, clients, &graphics);
    sp_process_footprint_add_drm_client(first, clients, &graphics);
    sp_process_footprint_add_drm_client("drm-driver:\ti915\ndrm-client-id:\t8\ndrm-resident-system0:\t1048576\n", clients,
        &graphics);
    sp_process_footprint_add_drm_client("pos:\t0\nflags:\t02\nmnt_id:\t26\nino:\t7\n", clients, &graphics);
    check(graphics == 4096 + 2048 + 1024, "the resident memory of each DRM client counts once in the graphics part");
    g_hash_table_destroy(clients);

    pid_t child = fork();
    if (child < 0) {
        perror("fork");
        return 2;
    }
    if (child == 0) _exit(0);
    waitpid(child, NULL, 0);
    footprint gone = readFootprint(child);
    check(gone.code == ENOENT && gone.step == 1 && gone.count == 0,
        "a process that no longer exists fails at the read of its status with ENOENT");
    return failures ? 1 : 0;
}

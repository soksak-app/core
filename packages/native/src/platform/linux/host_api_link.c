#include "host_api_link.h"

#include "link.h"
#include "main_thread_linux.h"

// The native call runs on the main thread (main_thread_linux.h).
typedef struct {
    const char *url;
    char *failure;
} linkCall;

static void openLink(void *context) {
    linkCall *call = context;
    call->failure = sp_link_open(call->url);
}

char *main_sp_link_open(const char *url) {
    linkCall call = {url, NULL};
    hostRunOnMain(openLink, &call);
    return call.failure;
}

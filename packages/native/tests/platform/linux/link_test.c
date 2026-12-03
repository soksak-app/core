// The link opening of Linux through the host API: the library asks the OpenURI portal of the XDG desktop portal, which the check
// serves on a private session bus, to open the URL with the default application of the person. A URL that is missing or does not
// parse is refused, a session bus without the portal and a portal that refuses the call fail with their reason, an accepted call
// succeeds with the URL and the handle token of the request, and the answer of the portal is recorded: an info record when the
// portal opened the URL and an error record that names the response when it did not.
#define _GNU_SOURCE
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "host_api_link.h"
#include "host_api_ui_queue.h"
#include "main_thread_linux.h"
#include "support/event_wait.h"
#include "support/records.h"
#include "support/session_bus.h"

static int failures;

static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

static void directly(sp_main_thread_task task, void *context) { task(context); }

static const char portalPath[] = "/org/freedesktop/portal/desktop";
static const char openUriIntrospection[] =
    "<node><interface name='org.freedesktop.portal.OpenURI'>"
    "<method name='OpenURI'><arg type='s' direction='in'/><arg type='s' direction='in'/><arg type='a{sv}' direction='in'/>"
    "<arg type='o' direction='out'/></method>"
    "</interface></node>";

// What the portal of the check received, the response that it gives, and whether it refuses the next call.
static char lastParent[64];
static char lastUri[256];
static char lastToken[64];
static atomic_int calls;
static _Atomic guint32 response;
static atomic_bool refuseCall;

static void portalCall(GDBusConnection *connection, const char *sender, const char *path, const char *interface, const char *method,
    GVariant *parameters, GDBusMethodInvocation *invocation, gpointer data) {
    (void)connection;
    (void)path;
    (void)interface;
    (void)method;
    test_service *portal = data;
    const char *parent = NULL;
    const char *uri = NULL;
    GVariant *options = NULL;
    g_variant_get(parameters, "(&s&s@a{sv})", &parent, &uri, &options);
    g_strlcpy(lastParent, parent, sizeof lastParent);
    g_strlcpy(lastUri, uri, sizeof lastUri);
    const char *token = NULL;
    lastToken[0] = '\0';
    if (g_variant_lookup(options, "handle_token", "&s", &token)) g_strlcpy(lastToken, token, sizeof lastToken);
    g_variant_unref(options);
    calls++;
    if (refuseCall) {
        g_dbus_method_invocation_return_dbus_error(invocation, "org.freedesktop.portal.Error.NotAllowed", "the check refuses it");
        return;
    }
    char *requester = g_strdup(sender + 1);
    g_strdelimit(requester, ".", '_');
    char *handle = g_strdup_printf("%s/request/%s/%s", portalPath, requester, lastToken);
    g_dbus_method_invocation_return_value(invocation, g_variant_new("(o)", handle));
    GVariantBuilder results;
    g_variant_builder_init(&results, G_VARIANT_TYPE_VARDICT);
    testServiceEmit(portal, sender, handle, "org.freedesktop.portal.Request", "Response",
        g_variant_new("(ua{sv})", (guint32)response, &results));
    g_free(handle);
    g_free(requester);
}

static const GDBusInterfaceVTable portalTable = {portalCall, NULL, NULL, {0}};

static bool recordArrived(void *what) {
    const char **record = what;
    return testRecordFind(record[0], "text", record[1]) != NULL;
}

// Waits for a record of the library named name with the text.
static void waitRecord(const char *name, const char *text) {
    const char *record[] = {name, text};
    eventWait(text, recordArrived, record);
}

// Whether the failure text of an opening starts with prefix; the text is printed when it does not.
static bool failsWith(char *failure, const char *prefix) {
    bool same = failure && g_str_has_prefix(failure, prefix);
    if (!same) fprintf(stderr, "the failure is %s\n", failure ? failure : "(none)");
    free(failure);
    return same;
}

int main(void) {
    check(testRecordsStoreEverything(), "the policy that stores every level of every class is accepted");
    installMainThread((uintptr_t)directly, (uintptr_t)directly);
    testSessionBusUp();

    check(failsWith(main_sp_link_open(NULL), "link URL is missing"), "a missing URL is refused");
    check(failsWith(main_sp_link_open("no scheme"), "link URL does not parse: "), "a URL that does not parse is refused");
    testRecordsClear();
    check(failsWith(main_sp_link_open("https://example.com/"), "the OpenURI portal does not open the link URL: "),
        "a session bus without the OpenURI portal fails the opening");
    check(testRecordFind("native.record.error", "where", "link") != NULL, "the failure is an error record");

    test_service portal = {.name = "org.freedesktop.portal.Desktop", .objects = {{portalPath, openUriIntrospection, &portalTable}}};
    portal.data = &portal;
    testServiceStart(&portal);

    testRecordsClear();
    char *failure = main_sp_link_open("https://example.com/a?b=c#d");
    check(failure == NULL, "the portal accepts the opening");
    free(failure);
    check(calls == 1 && strcmp(lastUri, "https://example.com/a?b=c#d") == 0 && lastParent[0] == '\0' && lastToken[0] != '\0',
        "the portal receives the URL, no parent window and a handle token");
    waitRecord("native.record.info", "the OpenURI portal opened the link URL");
    check(testRecordFind("native.observe.registered", "source", "link.response") != NULL,
        "the response of the portal is observed through the entrance");

    char firstToken[sizeof lastToken];
    g_strlcpy(firstToken, lastToken, sizeof firstToken);
    response = 2;
    failure = main_sp_link_open("mailto:someone@example.com");
    check(failure == NULL && calls == 2 && strcmp(lastUri, "mailto:someone@example.com") == 0, "a second opening is accepted");
    free(failure);
    check(strcmp(firstToken, lastToken) != 0, "each opening has a handle token of its own");
    waitRecord("native.record.error", "the OpenURI portal did not open the link URL: response 2");

    refuseCall = true;
    check(failsWith(main_sp_link_open("https://example.com/"), "the OpenURI portal does not open the link URL: "),
        "a portal that refuses the call fails the opening");

    testServiceStop(&portal);
    testSessionBusDown();
    return failures ? 1 : 0;
}

// The preferred language of Linux through the host API: main_sp_preferred_language returns the primary tag of the first language of
// the messages that LANGUAGE, LC_ALL, LC_MESSAGES and LANG name, in that order, and "en" for the C locale, whose messages are English.
#define _GNU_SOURCE
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "host_api_dock.h"
#include "host_api_ui_queue.h"
#include "main_thread_linux.h"

static int failures;

static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

static void directly(sp_main_thread_task task, void *context) { task(context); }

// Sets the four variables of the language of the messages (NULL unsets one) and reads the preferred language.
static bool languageIs(const char *language, const char *all, const char *messages, const char *lang, const char *expected) {
    const char *names[] = {"LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"};
    const char *values[] = {language, all, messages, lang};
    for (int index = 0; index < 4; index++) {
        if (values[index]) setenv(names[index], values[index], 1);
        else unsetenv(names[index]);
    }
    char *tag = main_sp_preferred_language();
    bool same = tag && strcmp(tag, expected) == 0;
    if (!same) fprintf(stderr, "the preferred language is %s, not %s\n", tag ? tag : "(none)", expected);
    free(tag);
    return same;
}

int main(void) {
    installMainThread((uintptr_t)directly, (uintptr_t)directly);
    check(languageIs(NULL, NULL, NULL, "ko_KR.UTF-8", "ko"), "LANG names the language without its territory and codeset");
    check(languageIs(NULL, NULL, "ja_JP.UTF-8", "ko_KR.UTF-8", "ja"), "LC_MESSAGES comes before LANG");
    check(languageIs(NULL, "de_DE@euro", "ja_JP.UTF-8", "ko_KR.UTF-8", "de"), "LC_ALL comes before LC_MESSAGES, without its modifier");
    check(languageIs("fr:ko", "de_DE.UTF-8", NULL, NULL, "fr"), "the first language of LANGUAGE comes before LC_ALL");
    check(languageIs(NULL, NULL, NULL, "C.UTF-8", "en"), "the C locale prefers English");
    check(languageIs(NULL, NULL, NULL, NULL, "en"), "a process without a language setting prefers English");
    return failures ? 1 : 0;
}

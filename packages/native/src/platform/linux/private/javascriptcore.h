// Private JavaScriptCore declarations that the web process extension of this library uses.
// List and conditions of use: docs/operations/private-native-apis.md
#pragma once

#include <JavaScriptCore/JSBase.h>

// JSContextRefPrivate.h: runs a full collection of the heap of the virtual machine of ctx and returns after it. The public
// JSGarbageCollect only reports an abandoned object graph to the heap, which collects at a later time of its own.
JS_EXPORT void JSSynchronousGarbageCollectForDebugging(JSContextRef ctx);

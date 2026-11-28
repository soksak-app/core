#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

// Host-facing native operations; callback contexts are integer tokens, never Go pointers.
void main_sp_observe_activity(void);
// The count of the deliveries of the observation source (sp_observe_count): the number of occurrences that the observers of source counted.
uint64_t main_sp_observe_count(const char *source);

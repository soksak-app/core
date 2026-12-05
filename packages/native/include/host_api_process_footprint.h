#pragma once

#include <stdbool.h>
#include <stdint.h>

// Converts the thirteen signed TASK_VM_INFO revision-three byte ledgers in this fixed SDK order:
// phys_footprint, internal, compressed, ledger_purgeable_nonvolatile,
// ledger_purgeable_novolatile_compressed, ledger_tag_graphics_footprint,
// ledger_tag_graphics_footprint_compressed, ledger_tag_media_footprint,
// ledger_tag_media_footprint_compressed, ledger_tag_network_nonvolatile,
// ledger_tag_network_nonvolatile_compressed, ledger_tag_neural_footprint,
// ledger_tag_neural_footprint_compressed.
// Every pointer is required and borrowed. The first negative ledger returns false, names its exact
// zero-based index/value and leaves all eight values unchanged. Success clears negative metadata
// (-1, 0) and returns the eight KB values in ProcessFootprint order, rounding each pair after summing.
// Both operands are converted to unsigned before addition, so two valid INT64_MAX ledgers are supported.
bool hostProcessFootprintValues(const int64_t *ledgers, uint64_t *values,
    int *negativeLedger, int64_t *negativeValue);

// Returns the Mach kern status. step names a failed call: 1 task_name_for_pid,
// 2 task_info, 3 mach_port_deallocate. count/expected expose short replies.
// On a complete reply, negativeLedger is -1 or the index in the host's ledgerOrder;
// negativeValue preserves that ledger's signed value. A negative ledger leaves
// values unset. Otherwise values contains nine KB counts, rounded down, in
// ProcessFootprint order: total, internal, compressed, purgeable, graphics, media,
// network, neural, and the resident size of the same reply.
// Every output pointer is required and borrowed for this call.
// On Linux, which keeps no ledgers, the return value is the errno of a failed read: step 1 reads /proc/<pid>/status and step 2
// the DRM clients of /proc/<pid>/fdinfo; count/expected are the status fields found and read; negativeLedger is always -1. The
// parts are RssAnon (internal), VmSwap (compressed), the resident memory of the DRM clients (graphics) and their sum (total),
// with VmRSS as the resident size; purgeable, media, network and neural are 0 (host_api_process_footprint.c of Linux).
int hostProcessFootprint(int pid, uint64_t *values, int *step, uint32_t *count,
    uint32_t *expected, int *negativeLedger, int64_t *negativeValue);

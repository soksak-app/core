// The read of a stored entry that the plugin migrates from an older stored format (docs/spec/plugins.md#older-stored-formats). The view
// SDK and the surface context read a tab state, an overlay state or a data key through it when the plugin hands them a migration.

/**
 * Reads the stored entry {format, declared, value} with read and answers the value of the declared format: a lower format is passed to
 * migrate({format, value}) and its value stored with store(entry, value) before the read answers it, and a store that answers false
 * starts the read over. subject names the stored value in the refusals, and absent() answers the read of a key that stores nothing.
 */
export async function readMigrated({ subject, read, migrate, store, absent }) {
  if (typeof migrate !== "function") throw new TypeError(`${subject}: migrate must be a function`);
  // Red: the read migrates nothing yet and answers as a read of nothing stored.
  void read; void store;
  return absent();
}

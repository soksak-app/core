// The read of a stored entry that the plugin migrates from an older stored format (docs/spec/plugins.md#older-stored-formats). The view
// SDK and the surface context read a tab state, an overlay state or a data key through it when the plugin hands them a migration.

/**
 * Reads the stored entry {format, declared, value} with read and answers the value of the declared format: a lower format is passed to
 * migrate({format, value}) and its value stored with store(entry, value) before the read answers it, and a store that answers false
 * starts the read over. subject names the stored value in the refusals, and absent() answers the read of a key that stores nothing.
 */
export async function readMigrated({ subject, read, migrate, store, absent }) {
  if (typeof migrate !== "function") throw new TypeError(`${subject}: migrate must be a function`);
  let before;
  for (;;) {
    const entry = await read();
    if (entry === null) return absent();
    if (entry.format === entry.declared) return entry.value;
    // Every other writer writes the declared format, so a read again answers a new entry; the same entry is one that the store did not
    // migrate, and a read again would answer it again.
    const text = JSON.stringify(entry);
    if (text === before) throw new Error(`${subject}: the store refused the migration of the entry that it answered`);
    before = text;
    let value;
    try {
      // migrate owns its copy, so a change that it makes in place does not reach the base of the store.
      value = await migrate({ format: entry.format, value: structuredClone(entry.value) });
    } catch (error) {
      throw new Error(`${subject} format ${entry.format} was not migrated to ${entry.declared}: ${error?.message ?? String(error)}`);
    }
    if (await store(entry, value)) return value;
  }
}

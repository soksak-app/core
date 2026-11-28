// The core commands of secret settings and the state that the status core.settings.secret reports (docs/spec/settings.md#secret-settings).
// The keychain holds each value and the page never reads it for display. The status holds "set" or "unset" for each key that a command of
// the workbench set, cleared or read; a key that no command touched has no state.

/**
 * Creates the secret commands over the host calls secretSet, secretDelete and secretGet. definitions() returns the declared settings by
 * key, surfacePlugin(surface) the plugin of a surface, call(name, argument) runs a host call, and changed() announces a change of the state.
 */
export function createSecretSettings({ call, definitions, surfacePlugin, changed }) {
  const states = new Map();

  // A key is refused before the keychain is called unless the settings declare it as a secret setting.
  function declared(plugin, key) {
    const definition = definitions()[`${plugin}.${key}`];
    if (definition?.type !== "secret") throw new Error(`secret ${plugin}.${key} is not a declared secret setting`);
    return definition;
  }

  // A host call that fails names its setting, and the error reaches the caller unchanged except for that name.
  async function host(plugin, key, name, argument) {
    try {
      return await call(name, argument);
    } catch (error) {
      throw new Error(`secret ${plugin}.${key}: ${error.message}`);
    }
  }

  return {
    async set({ plugin, key, value }) {
      declared(plugin, key);
      if (typeof value !== "string") throw new Error(`secret ${plugin}.${key}: the value is not a text`);
      await host(plugin, key, "secretSet", { plugin, key, value });
      states.set(`${plugin}.${key}`, "set");
      changed();
    },
    async clear({ plugin, key }) {
      declared(plugin, key);
      await host(plugin, key, "secretDelete", { plugin, key });
      states.set(`${plugin}.${key}`, "unset");
      changed();
    },
    // The value goes only to the plugin named by the consumer of the setting, the caller surface of the command.
    async read({ plugin, key }, surface) {
      const definition = declared(plugin, key);
      if (surface === undefined || surfacePlugin(surface) !== definition.consumer) {
        throw new Error(`secret ${plugin}.${key} is read by ${definition.consumer} only`);
      }
      const stored = await host(plugin, key, "secretGet", { plugin, key });
      states.set(`${plugin}.${key}`, stored.found ? "set" : "unset");
      changed();
      return { value: stored.found ? stored.value : null };
    },
    status() {
      return Object.fromEntries(states);
    },
  };
}

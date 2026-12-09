// The view of the secret consumer probe (docs/spec/plugins.md#owned-sessions, docs/spec/settings.md#secret-settings): in the place of
// the consumer of a secret setting, it adds its setting secretconsumer.token to the environment of a deferred session that another
// plugin owns, with core.session.secrets. The command names the setting and the variable; the core reads the value itself, so the view
// never holds it.

/** Starts the probe. bridge is the view bridge. */
export async function startSecretConsumer({ bridge }) {
  await bridge.commands.register("secretconsumer.give", async ({ session, name }) => {
    if (typeof session !== "string" || session === "") throw new TypeError(`secretconsumer.give needs session, a non-empty text, not ${JSON.stringify(session)}`);
    if (typeof name !== "string" || name === "") throw new TypeError(`secretconsumer.give needs name, a non-empty text, not ${JSON.stringify(name)}`);
    await bridge.runtime.command("core.session.secrets", { session, secrets: [{ name, plugin: "secretconsumer", key: "token" }] });
    return null;
  });
}

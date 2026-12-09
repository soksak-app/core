// The view of the secret session probe (docs/spec/plugins.md#owned-sessions): in the place of a session plugin, it opens a deferred
// owned session of its fixture sidecar @sok-check/sidecar-secretprobe (e2e/fixtures/sidecars/secretprobe), whose child process
// writes the digest of the variable that the open names, and it starts, reads and ends that session. The view is the owner of the
// session, so only it may start and read it; another plugin adds the secret settings with core.session.secrets. The view holds no
// value of the environment: the screen holds the digest only.

/** The size of the session: the screen has no grid, so any positive size serves. */
const SIZE = { width: 640, height: 384, scale: 2 };

/** The session of a command, a non-empty text. */
function sessionOf(command, session) {
  if (typeof session !== "string" || session === "") throw new TypeError(`${command} needs session, a non-empty text, not ${JSON.stringify(session)}`);
  return session;
}

/** Starts the probe. bridge is the view bridge. */
export async function startSecretSession({ bridge }) {
  const run = (name, params) => bridge.runtime.command(name, params);
  await bridge.commands.register("secretsession.open", async ({ variable }) => {
    if (typeof variable !== "string" || variable === "") throw new TypeError(`secretsession.open needs variable, a non-empty text, not ${JSON.stringify(variable)}`);
    const { session } = await run("core.session.open", { plugin: "secretsession", params: { variable }, size: SIZE, deferred: true });
    return { session };
  });
  await bridge.commands.register("secretsession.start", async ({ session }) => {
    await run("core.session.start", { session: sessionOf("secretsession.start", session) });
    return null;
  });
  await bridge.commands.register("secretsession.read", async ({ session }) => {
    const { rows } = await run("core.session.read", { session: sessionOf("secretsession.read", session) });
    return { rows };
  });
  await bridge.commands.register("secretsession.end", async ({ session }) => {
    await run("core.session.end", { session: sessionOf("secretsession.end", session) });
    return null;
  });
}

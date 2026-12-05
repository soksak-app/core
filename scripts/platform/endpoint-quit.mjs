// Quits an application through its endpoint as a person does, for the platform implementations under scripts/platform/<platform>/.
// The quit item of the application menu has the key equivalent `cmd+q` on every host, written in the notation of host.menu
// (docs/spec/exposure.md), so the menu path is the same on every platform; the quit key differs by platform and its implementation
// passes it.

/** The key equivalent of the quit item of the application menu as host.menu writes it on every host. */
const QUIT_MENU_KEY = 'cmd+q';

/** The endpoint error of a window that does not exist (docs/spec/endpoint.md). */
const WINDOW_GONE = 1003;

/**
 * Quits the application of the endpoint `client`: `menu` performs the item of the application menu whose key equivalent is `cmd+q`
 * with host.menu.select, and `key` sends the quit key `key` (`{key, text, modifiers}` of input.key) down and up to a window. Returns
 * the name of the action for the messages of the step; `keyName` names the key.
 */
export async function quitThroughEndpoint(client, by, key, keyName) {
  if (by === 'menu') {
    const { menus } = await client.request('status.get', { window: 'main', name: 'host.menu' });
    const menu = menus.find((entry) => entry.items.some((item) => item.key === QUIT_MENU_KEY));
    if (menu === undefined) throw new Error(`the application menu has no item with the key equivalent ${QUIT_MENU_KEY}`);
    const { title } = menu.items.find((item) => item.key === QUIT_MENU_KEY);
    const reply = await client.request('command.run', { window: 'main', name: 'host.menu.select', params: { menu: menu.title, title } });
    if (reply !== null) throw new Error(`host.menu.select of ${title} returned ${JSON.stringify(reply)}, expected null`);
    return `the item ${title}`;
  }
  if (by === 'key') {
    const [first] = await client.request('windows.list', {});
    if (first === undefined) throw new Error(`the application has no window to take ${keyName}`);
    const press = async (phase) => {
      const reply = await client.request('input.key', { window: first.window, ...key, phase });
      if (reply !== null) throw new Error(`input.key ${phase} of ${keyName} returned ${JSON.stringify(reply)}, expected null`);
    };
    await press('down');
    // The key down starts the quit, which closes the window and may end the process before the key up arrives. The up of a person
    // then reaches no window of the application, so an up that finds the window gone (1003) or the connection closed completes the
    // press.
    try {
      await press('up');
    } catch (error) {
      if (error.code !== WINDOW_GONE && !client.closed) throw error;
    }
    return keyName;
  }
  throw new Error(`unknown quit path ${JSON.stringify(by)}`);
}

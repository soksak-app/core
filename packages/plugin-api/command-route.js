// The owner routing of a command call of a view (docs/spec/native-surfaces.md#view-surfaces). It has no import, so the page
// modules and the tests load it alone.

/**
 * Runs the command named by a call with the owner checks of the view call: a core command runs through runCore, a command
 * that the plugin registered runs through runOwned, a command that a plugin in the dependencies of the plugin or the plugin that a
 * category setting of the plugin names declares runs through runOwned under that plugin, and any other name is refused with the error
 * of the view call.
 *
 *     name      the non-empty command name of the call
 *     params    the params of the call, as the command takes them
 *     options   call: the name of the caller in the refusal text, `view call`
 *               plugin: the plugin id of the view
 *               runCore(name, params): runs a core command
 *               runOwned(name, params, owner): runs a command that the plugin registered under its owner
 *               dependsOn(owner): whether the plugin lists the owner, a plugin, in its dependencies
 *               chosen(owner): whether a category setting of the plugin names the owner, a plugin, as its value
 *               declared(name): whether the exposure declares the command name
 */
export function runCommandCall(name, params, { call, plugin, runCore, runOwned, dependsOn, chosen, declared }) {
  const dot = name.indexOf(".");
  const owner = dot < 0 ? "" : name.slice(0, dot);
  if (owner === "core") return runCore(name, params);
  if (owner === plugin) return runOwned(name, params, plugin);
  if (owner === "") throw new Error(`${call} ${name} names no owner`);
  // The tab and runtime names that the switch of the view calls does not serve are refused as not served, not as the names of another owner.
  if (owner === "tab" || owner === "runtime") throw new Error(`${call} ${name} is not served`);
  // A dependency, and the plugin that a category setting of the plugin names, give the views of the plugin only the commands that
  // they declare (docs/spec/plugins.md#pluginjson, docs/spec/plugins.md#plugin-categories).
  if (dependsOn(owner) || chosen(owner)) {
    if (!declared(name)) throw new Error(`${call} ${name} is not a declared command`);
    return runOwned(name, params, owner);
  }
  throw new Error(`command ${name} belongs to ${owner}, not ${plugin}`);
}

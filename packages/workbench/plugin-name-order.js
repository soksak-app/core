// The order of two plugin names in the pages Installed and Browse (docs/spec/settings.md#plugins, docs/spec/cases/plugin-name-order.json):
// the order of the locale ko, whatever the locale of the system is, so every workbench lists the plugins alike.
const names = new Intl.Collator("ko");

/** Compares two rows by their name in the order of the locale ko. */
export const byPluginName = (a, b) => names.compare(a.name, b.name);

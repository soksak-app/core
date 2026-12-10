// The place keys and texts of the settings errors that every host shows alike (docs/spec/settings.md, the status field `errors`).

/** The error of a failed core update: the place settings core app with `<version> <update-failed label>: <error>`. */
export const appUpdateError = (operation) => ({ key: "settings core app", text: `${operation.version} 업데이트하지 못했습니다: ${operation.error}` });

/** The error of the held operation of a plugin: the place settings plugin <id> with the error of the operation. */
export const heldError = (held) => ({ key: `settings plugin ${held.plugin}`, text: held.error });

/** The place of the held operation of the plugin id. */
export const heldPlace = (id) => `settings plugin ${id}`;

/** The place of a failed core update. */
export const APP_UPDATE_PLACE = "settings core app";

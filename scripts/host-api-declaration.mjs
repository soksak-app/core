// Reads the host API declarations of packages/native: host_api.json, which the darwin binding generator
// (scripts/check-host-api.mjs), the Linux audits of scripts/check-host-files.mjs and the native Makefile read, and the declaration
// of the test API of the darwin tests, which the binding generator reads with its own lists.

export const HOST_API = "packages/native/host_api.json";
// The lists of the host API declaration: the functions that every host binds (core) and those of diagnostic builds (diagnostics),
// which the darwin binding generators bind from include/host_api.h (scripts/check-host-api.mjs); the records and the constants of
// those functions; and the functions that only the Linux hosts bind (linux), which headers of include/ or of the Linux layer
// declare and no darwin generator binds.
export const HOST_API_LISTS = ["core", "diagnostics", "records", "constants", "linux"];

/**
 * Returns the host API declaration, the text of path. The declaration is an object with exactly the lists of lists, each a list
 * of names, and a name is in it once; any other form is an error that names the file and what it holds.
 */
export function hostApiDeclaration(text, path = HOST_API, lists = HOST_API_LISTS) {
  let declaration;
  try {
    declaration = JSON.parse(text);
  } catch (error) {
    throw new Error(`${path}: the host API declaration is no JSON: ${error.message}`);
  }
  if (declaration === null || typeof declaration !== "object" || Array.isArray(declaration)) throw new Error(`${path}: the host API declaration is no object`);
  const keys = Object.keys(declaration);
  const missing = lists.filter((key) => !keys.includes(key));
  const unknown = keys.filter((key) => !lists.includes(key));
  if (missing.length || unknown.length) {
    throw new Error(`${path}: the host API declaration holds the lists ${keys.join(", ") || "none"}, where it holds exactly ${lists.join(", ")}`);
  }
  const seen = new Map();
  for (const key of lists) {
    const list = declaration[key];
    if (!Array.isArray(list) || list.some((name) => typeof name !== "string" || name === "")) throw new Error(`${path}: the list ${key} is no list of names`);
    for (const name of list) {
      if (seen.get(name) === key) throw new Error(`${path}: ${name} is twice in the list ${key}`);
      if (seen.has(name)) throw new Error(`${path}: ${name} is in the list ${seen.get(name)} and in the list ${key}`);
      seen.set(name, key);
    }
  }
  return declaration;
}

/** Returns the functions of the host API declaration, the text of path: core, diagnostics and linux. */
export function hostApiFunctions(text, path = HOST_API) {
  const declaration = hostApiDeclaration(text, path);
  return [...declaration.core, ...declaration.diagnostics, ...declaration.linux];
}

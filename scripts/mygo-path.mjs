// MYGO_PATH: the workspace file through which make builds the Go modules of this repository against a local checkout of the mygo
// fork, without a change of a go.mod file (docs/operations/examples.md#a-local-mygo-fork). make runs
// `node scripts/mygo-path.mjs <checkout> <file>`, which writes the workspace to file and prints its path, and gives it to go as GOWORK.
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, isAbsolute, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const MODULE = "github.com/egoist/mygo";

/**
 * The text of the workspace of MYGO_PATH: go.work with each relative folder of a use or replace line made absolute under root, and a
 * replace of mygo with the checkout mygoPath at its end. With check, a checkout whose go.mod is not the module of mygo is refused.
 */
export function mygoWork(goWork, root, mygoPath, { check = false } = {}) {
  if (check) {
    const goMod = join(mygoPath, "go.mod");
    const module = existsSync(goMod) ? /^module\s+(\S+)/m.exec(readFileSync(goMod, "utf8"))?.[1] : undefined;
    if (module !== MODULE) throw new Error(`MYGO_PATH ${mygoPath} holds no go.mod of the module ${MODULE}`);
  }
  const absolute = (folder) => (folder.startsWith(".") ? join(root, folder) : folder);
  const lines = goWork.replace(/\n+$/, "").split("\n").map((line) => {
    const use = /^(\t|use\s+)(\.\S*)$/.exec(line);
    if (use) return `${use[1]}${absolute(use[2])}`;
    const replace = /^(replace\s+.+=>\s+)(\.\S*)$/.exec(line);
    if (replace) return `${replace[1]}${absolute(replace[2])}`;
    return line;
  });
  return [...lines, "", "// MYGO_PATH: the local checkout of the mygo fork in place of the version that the go.mod files name.", `replace ${MODULE} => ${mygoPath}`, ""].join("\n");
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [checkout, file] = process.argv.slice(2);
  const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
  try {
    const mygoPath = isAbsolute(checkout) ? checkout : resolve(checkout);
    const text = mygoWork(readFileSync(join(root, "go.work"), "utf8"), root, mygoPath, { check: true });
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, text);
    console.log(file);
  } catch (error) {
    console.error(error.message);
    process.exit(1);
  }
}

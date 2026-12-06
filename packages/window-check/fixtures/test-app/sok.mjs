#!/usr/bin/env node
// The `sok` of the registry tests: appends its arguments as one JSON line to the file beside it with the suffix .log, `registry build`
// writes an index and answers it, `registry use` answers the file URL of its index.
// `registry build` reads the installs of each plugin as the `sok` of a release does (docs/spec/registry.md#build): it asks the
// releases API at SOK_GITHUB_API for the repository https://github.com/<owner>/<repo> of the plugin and fails with
// `plugin <id>: installs: no release of <repository> holds <file>` when no listed release holds the file of a version. Without
// SOK_GITHUB_API it reads no network and answers as GitHub does for the repositories of the tests, which have no release.
import { appendFileSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const args = process.argv.slice(2);
appendFileSync(`${fileURLToPath(import.meta.url)}.log`, `${JSON.stringify(args)}\n`);

/** The names of the files that the releases of the repository hold, from page 1 of the releases API at `base`. */
async function releaseFiles(base, repository) {
  const match = /^https:\/\/github\.com\/([^/]+)\/([^/]+)$/.exec(repository);
  if (!match) throw new Error(`repository ${repository} is not https://github.com/<owner>/<repo>`);
  if (base === undefined) return new Set();
  const response = await fetch(`${base}/repos/${match[1]}/${match[2]}/releases?per_page=100&page=1`);
  if (response.status !== 200) throw new Error(`GitHub answered ${response.status}`);
  return new Set((await response.json()).flatMap((release) => release.assets.map((asset) => asset.name)));
}

if (args[0] === "registry" && args[1] === "build") {
  for (const name of readdirSync(join(args[2], "plugins")).sort()) {
    const plugin = JSON.parse(readFileSync(join(args[2], "plugins", name), "utf8"));
    try {
      const files = await releaseFiles(process.env.SOK_GITHUB_API, plugin.repository);
      for (const version of plugin.versions) {
        const file = basename(fileURLToPath(version.release.url));
        if (!files.has(file)) throw new Error(`no release of ${plugin.repository} holds ${file}`);
      }
    } catch (error) {
      process.stderr.write(`sok: plugin ${plugin.id}: installs: ${error.message}\n`);
      process.exit(1);
    }
  }
  writeFileSync(`${args[2]}/index.json`, "{}");
  process.stdout.write(JSON.stringify({ index: `${args[2]}/index.json`, args }));
} else if (args[0] === "registry" && args[1] === "use") {
  process.stdout.write(JSON.stringify({ index: pathToFileURL(args[2]).href }));
} else {
  process.stdout.write("{}");
}

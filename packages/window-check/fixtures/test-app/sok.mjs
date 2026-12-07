#!/usr/bin/env node
// The `sok` of the registry tests: appends its arguments as one JSON line to the file beside it with the suffix .log, `registry build`
// writes an index and answers it, `registry use` answers the file URL of its index.
// `registry build` reads the installs of each plugin as the `sok` of a release does (docs/spec/registry.md#build): it asks the
// releases API at SOK_GITHUB_API for the repository https://github.com/<owner>/<repo> of the plugin and fails with
// `plugin <id>: installs: no release of <repository> holds <file>` when no listed release holds the file of a version. Without
// SOK_GITHUB_API it reads no network and answers as GitHub does for the repositories of the tests, which have no release. The
// index lists each plugin with its id, its versions and its installs, the sum of the download counts of the files of its versions.
import { appendFileSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const args = process.argv.slice(2);
appendFileSync(`${fileURLToPath(import.meta.url)}.log`, `${JSON.stringify(args)}\n`);

/** The download count of each file that the releases of the repository hold, from page 1 of the releases API at `base`. */
async function releaseFiles(base, repository) {
  const match = /^https:\/\/github\.com\/([^/]+)\/([^/]+)$/.exec(repository);
  if (!match) throw new Error(`repository ${repository} is not https://github.com/<owner>/<repo>`);
  if (base === undefined) return new Map();
  const address = `${base}/repos/${match[1]}/${match[2]}/releases`;
  const response = await fetch(`${address}?per_page=100&page=1`);
  if (response.status !== 200) throw new Error(`${address} answered ${response.status}`);
  return new Map((await response.json()).flatMap((release) => release.assets.map((asset) => [asset.name, asset.download_count])));
}

if (args[0] === "registry" && args[1] === "build") {
  const plugins = [];
  for (const name of readdirSync(join(args[2], "plugins")).sort()) {
    const plugin = JSON.parse(readFileSync(join(args[2], "plugins", name), "utf8"));
    let installs = 0;
    try {
      const files = await releaseFiles(process.env.SOK_GITHUB_API, plugin.repository);
      for (const version of plugin.versions) {
        const file = basename(fileURLToPath(version.release.url));
        if (!files.has(file)) throw new Error(`no release of ${plugin.repository} holds ${file}`);
        installs += files.get(file);
      }
    } catch (error) {
      process.stderr.write(`sok: plugin ${plugin.id}: installs: ${error.message}\n`);
      process.exit(1);
    }
    plugins.push({ id: plugin.id, versions: plugin.versions, installs });
  }
  // The index is named in the path form of the system, as the sok of a release names it.
  const index = join(args[2], "index.json");
  writeFileSync(index, JSON.stringify({ plugins }));
  process.stdout.write(JSON.stringify({ index, args }));
} else if (args[0] === "registry" && args[1] === "use") {
  process.stdout.write(JSON.stringify({ index: pathToFileURL(args[2]).href }));
} else {
  process.stdout.write("{}");
}

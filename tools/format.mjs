// format.mjs FILE: reads a text, writes it formatted by Prettier. The
// project's own Prettier comes first, so the result is the one its team gets.
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, extname, join } from "node:path";
import { pathToFileURL } from "node:url";

const file = process.argv[2];
const root = process.argv[3];
const text = readFileSync(0, "utf8");

async function load(name) {
  for (const from of [file, import.meta.url]) {
    try {
      const at = createRequire(from).resolve(name);
      const m = await import(pathToFileURL(at));
      return m.default?.format || m.default?.parsers ? m.default : m;
    } catch {}
  }
  throw new Error(`${name} was not found`);
}

try {
  const prettier = await load("prettier");
  const options = (await prettier.resolveConfig(file, { editorconfig: true })) ?? {};
  const extra = { ".svelte": "prettier-plugin-svelte", ".astro": "prettier-plugin-astro" }[extname(file)];
  if (extra && !options.plugins?.some((p) => p === extra)) options.plugins = [...(options.plugins ?? []), await load(extra)];
  const { ignored } = await prettier.getFileInfo(file, { ignorePath: [join(root, ".gitignore"), join(root, ".prettierignore")] });
  process.chdir(dirname(file));
  process.stdout.write(ignored ? text : await prettier.format(text, { ...options, filepath: file }));
} catch (e) {
  // Only the first lines: the rest is the picture of the code.
  console.error(String(e?.message ?? e).split("\n").slice(0, 2).join("\n"));
  process.exit(1);
}

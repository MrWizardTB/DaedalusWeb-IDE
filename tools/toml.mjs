// The TOML language server (Taplo) over standard input and output.
// Taplo's own command line for Node has no server in it; its library has, and
// it only needs a way in and out, which is what this file gives it.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const { TaploLsp } = require("@taplo/lsp");

const out = (message) => {
  const body = Buffer.from(JSON.stringify(message), "utf8");
  process.stdout.write(`Content-Length: ${body.length}\r\n\r\n`);
  process.stdout.write(body);
};

const taplo = await TaploLsp.initialize(
  {
    cwd: () => process.cwd(),
    envVar: (name) => process.env[name],
    envVars: () => Object.entries(process.env),
    findConfigFile: (from) => {
      for (const name of [".taplo.toml", "taplo.toml"]) {
        const file = path.join(from, name);
        if (fs.existsSync(file)) return file;
      }
      return undefined;
    },
    glob: (pattern) => {
      try {
        return fs.globSync(pattern);
      } catch {
        return [];
      }
    },
    isAbsolute: (p) => path.isAbsolute(p),
    now: () => new Date(),
    readFile: (p) => fs.promises.readFile(p),
    writeFile: (p, bytes) => fs.promises.writeFile(p, bytes),
    stderr: process.stderr,
    stdErrAtty: () => false,
    stdin: process.stdin,
    stdout: process.stdout,
    urlToFilePath: (url) => fileURLToPath(url),
    // No schemas are fetched from the internet: the IDE works the same offline.
  },
  { onMessage: out },
);

// Messages in: "Content-Length: n" and a blank line, then n bytes of JSON.
let pending = Buffer.alloc(0);
process.stdin.on("data", (chunk) => {
  pending = Buffer.concat([pending, chunk]);
  for (;;) {
    const end = pending.indexOf("\r\n\r\n");
    if (end < 0) return;
    const head = pending.subarray(0, end).toString("ascii");
    const length = Number(/content-length:\s*(\d+)/i.exec(head)?.[1]);
    if (!Number.isFinite(length)) {
      pending = pending.subarray(end + 4);
      continue;
    }
    if (pending.length < end + 4 + length) return;
    const message = JSON.parse(pending.subarray(end + 4, end + 4 + length).toString("utf8"));
    pending = pending.subarray(end + 4 + length);
    if (message.method === "exit") process.exit(0);
    taplo.send(message);
  }
});
process.stdin.on("end", () => process.exit(0));

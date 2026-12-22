// The Markdown language server of VS Code, made to work with any editor.
// It asks its editor to parse Markdown and to read files ("markdown/parse",
// "markdown/fs/..."), which only VS Code answers. This file stands between the
// IDE and the server: it answers those itself, with markdown-it and Node's fs,
// and passes everything else on unchanged.
import fs from "node:fs";
import path from "node:path";
import { spawn } from "node:child_process";
import { fileURLToPath, pathToFileURL } from "node:url";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const MarkdownIt = require("markdown-it");
const server = require.resolve("vscode-langservers-extracted/lib/markdown-language-server/node/main.js");

const md = MarkdownIt({ html: true });
// The text of each open file, as the IDE last sent it.
const open = new Map();
let roots = [];

// What VS Code gives it by default, with the link checks turned on.
const settings = {
  markdown: {
    server: { log: "off" },
    preferredMdPathExtensionStyle: "auto",
    occurrencesHighlight: { enabled: true },
    suggest: { paths: { enabled: true, includeWorkspaceHeaderCompletions: "onDoubleHash" } },
    validate: {
      enabled: true,
      ignoredLinks: [],
      referenceLinks: { enabled: "warning" },
      fragmentLinks: { enabled: "warning" },
      fileLinks: { enabled: "warning", markdownFragmentLinks: "inherit" },
      unusedLinkDefinitions: { enabled: "hint" },
      duplicateLinkDefinitions: { enabled: "warning" },
    },
  },
};

// ---- messages: "Content-Length: n", a blank line, then n bytes of JSON ----

const writer = (stream) => (message) => {
  const body = Buffer.from(JSON.stringify(message), "utf8");
  stream.write(`Content-Length: ${body.length}\r\n\r\n`);
  stream.write(body);
};

const reader = (stream, each) => {
  let pending = Buffer.alloc(0);
  stream.on("data", (chunk) => {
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
      const body = pending.subarray(end + 4, end + 4 + length).toString("utf8");
      pending = pending.subarray(end + 4 + length);
      try {
        each(JSON.parse(body));
      } catch (e) {
        process.stderr.write(`markdown: ${e}\n`);
      }
    }
  });
};

const child = spawn(process.execPath, [server, "--stdio"], { stdio: ["pipe", "pipe", "inherit"] });
child.on("exit", (code) => process.exit(code ?? 0));
// When the IDE goes away, the server goes too.
const stop = () => child.kill();
process.stdin.on("end", stop);
for (const signal of ["SIGTERM", "SIGINT", "SIGHUP"]) process.on(signal, () => (stop(), process.exit(0)));
const toServer = writer(child.stdin);
const toIde = writer(process.stdout);

// ---- what the server asks of its editor ----

const file = (uri) => fileURLToPath(uri);

const skip = new Set(["node_modules", ".git", "dist", "build", "out", "target", ".next", ".nuxt", "coverage"]);
const markdownFiles = () => {
  const found = [];
  const walk = (dir, depth) => {
    if (depth > 12 || found.length > 5000) return;
    let entries = [];
    try {
      entries = fs.readdirSync(dir, { withFileTypes: true });
    } catch {
      return;
    }
    for (const e of entries) {
      const p = path.join(dir, e.name);
      if (e.isDirectory()) {
        if (!skip.has(e.name) && !e.name.startsWith(".")) walk(p, depth + 1);
      } else if (/\.(md|markdown)$/i.test(e.name)) {
        found.push(pathToFileURL(p).toString());
      }
    }
  };
  for (const r of roots) walk(r, 0);
  return found;
};

const answers = {
  "markdown/parse": ({ uri, text }) => {
    const source = text ?? open.get(uri) ?? fs.readFileSync(file(uri), "utf8");
    return md.parse(source, {});
  },
  "markdown/fs/readFile": ({ uri }) => Array.from(open.has(uri) ? Buffer.from(open.get(uri)) : fs.readFileSync(file(uri))),
  "markdown/fs/stat": ({ uri }) => {
    try {
      return { isDirectory: fs.statSync(file(uri)).isDirectory() };
    } catch {
      return undefined;
    }
  },
  "markdown/fs/readDirectory": ({ uri }) =>
    fs.readdirSync(file(uri), { withFileTypes: true }).map((e) => [e.name, { isDirectory: e.isDirectory() }]),
  "markdown/findMarkdownFilesInWorkspace": () => markdownFiles(),
  "markdown/fs/watcher/create": () => null,
  "markdown/fs/watcher/delete": () => null,
  "client/registerCapability": () => null,
  "client/unregisterCapability": () => null,
  "workspace/configuration": ({ items }) => (items ?? []).map((i) => (i.section === "markdown" ? settings.markdown : settings)),
};

let initializeId;
reader(child.stdout, (m) => {
  const answer = m.method && m.id !== undefined ? answers[m.method] : undefined;
  if (answer) {
    let result = null;
    let error;
    try {
      result = answer(m.params ?? {}) ?? null;
    } catch (e) {
      error = { code: -32603, message: String(e?.message ?? e) };
    }
    toServer(error ? { jsonrpc: "2.0", id: m.id, error } : { jsonrpc: "2.0", id: m.id, result });
    return;
  }
  // Completion and highlights are switched on later by the server; the IDE learns of them at the start.
  if (m.id !== undefined && m.id === initializeId && m.result?.capabilities) {
    m.result.capabilities.completionProvider ??= { triggerCharacters: [".", "/", "#"] };
    m.result.capabilities.documentHighlightProvider ??= true;
  }
  toIde(m);
});

reader(process.stdin, (m) => {
  switch (m.method) {
    case "initialize": {
      initializeId = m.id;
      const p = m.params ?? {};
      const folders = p.workspaceFolders?.map((f) => f.uri) ?? (p.rootUri ? [p.rootUri] : []);
      roots = folders.map(file);
      break;
    }
    case "textDocument/didOpen":
      open.set(m.params.textDocument.uri, m.params.textDocument.text);
      break;
    case "textDocument/didChange": {
      // The IDE sends the whole text each time.
      const last = m.params.contentChanges?.at(-1);
      if (last && !last.range) open.set(m.params.textDocument.uri, last.text);
      break;
    }
    case "textDocument/didClose":
      open.delete(m.params.textDocument.uri);
      break;
  }
  toServer(m);
  if (m.method === "initialized") {
    toServer({ jsonrpc: "2.0", method: "workspace/didChangeConfiguration", params: { settings } });
  }
});

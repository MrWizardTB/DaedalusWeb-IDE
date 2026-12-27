![Daedalus Web 1.0.6](brand/banner.png)

# Daedalus Web 1.0.6

An IDE for web pages and web apps, on the [Daedalus Platform](https://github.com/MrWizardTB/DaedalusPlatform).
Free and open source, under the [MIT licence](LICENSE). What is supported, and what
never will be, is in [docs/scope.md](docs/scope.md); what is new in
[docs/changes.md](docs/changes.md).

- **Code help** (completion, errors, quick fixes, rename, usages) for JavaScript,
  TypeScript, React, Vue, Svelte, Astro, Angular, HTML, CSS, SCSS, Less, Tailwind CSS,
  JSON, YAML, shell, Dockerfile and GraphQL, and ESLint when the project has it. Usages
  and rename see all files when there is a `tsconfig.json` or `jsconfig.json`.
- **Formatting** with Prettier, the project's own if it has one.
- **Databases**: tables, queries with completion, results as CSV or JSON, for PostgreSQL,
  MySQL, SQLite, MongoDB and Redis. Oracle and Azure SQL are there too, but not yet tried
  with a real server.
- **HTTP requests** from `.http` files, with Ctrl+Enter.
- **Running**: scripts of `package.json`, files, and a debugger for Node.js. Pages open
  in your browser and follow every save.
- **Tests** with Vitest, Jest and Playwright: run a file, a group or one test from the
  margin, see them pass or fail in the Tests window, go to the failure, run the failed
  ones again. Tests of Node.js run too.
- **Git**: changes, differences, commit, push, branches, log, stash, who wrote a line.
- Local history, TODO list, Markdown preview, terminal, search everywhere (Shift Shift),
  new projects from each framework's own generator (npm, pnpm, Yarn, Bun or Deno), clone from Git, dark and light. The shortcuts are the ones of IntelliJ IDEA.

Nothing of a project runs before you say that you trust it. The IDE has no telemetry. It
reaches the network only for what you ask: a database you connect to, a request you send,
npm, Git and your own programs. Two exceptions: when a JSON file names a schema on the web
(`$schema`), the JSON server fetches it; and once a day the IDE asks GitHub for its latest
release, to tell you when a new version is out (Settings › System › Updates turns it off). Passwords of databases are never saved.

## Install

Download the package of the [latest release](https://github.com/MrWizardTB/DaedalusWeb-IDE/releases/latest)
for 64-bit Linux, and check it against `SHA256SUMS` (`sha256sum -c SHA256SUMS --ignore-missing`).

    sudo apt install ./daedalus-web-1.0.6-linux-x64.deb        # Ubuntu, Debian

or, for your user only and without `sudo`, on any distribution:

    tar -xzf daedalus-web-1.0.6-linux-x64.tar.gz
    sh daedalus-web/install.sh             # into ~/.local; `install.sh --remove` takes it away

Then start Daedalus Web from your apps, or with `daedalus-web`. Help › Check for Updates
tells you when a newer version is out.

## Build


    scripts/bundle                              # Node.js servers, once; needs npm
    DAEDALUS_BUNDLED=$PWD/../.build/lib scripts/cargo-safe run -- FOLDER
    scripts/cargo-safe build --release && packaging/linux

This repository holds all the IDE's source code: `core/` contains the Daedalus core, so one clone
builds the whole IDE. Tests: `scripts/cargo-safe test --workspace`.

The package is for 64-bit Linux with glibc 2.39 or newer (Ubuntu 24.04, Debian 13, Fedora 40
and later), because it is built on such a system; the `.deb` says so, so older systems refuse it.
Packing needs `objdump` (binutils).

| Folder | |
|---|---|
| `app` | `main.rs`: the name, the logo and the list of plugins |
| `plugins/web` | Languages, servers, running, HTTP requests, generators |
| `plugins/database` | Connections, queries and results |
| `tools` | Small Node.js programs for databases, requests and Prettier |
| `packaging` | The Linux packages, and the exact versions of the servers |
| `core/crates` | The Daedalus core: text, platform, UI and AI. Copied from [Daedalus Platform](https://github.com/MrWizardTB/DaedalusPlatform), branch `fast-v1`, commit 3d327ca |
| `core/assets` | The core's icons, fonts, themes and brand |
| `brand` | Logo, pictures and the [brand guide](brand/index.html) |

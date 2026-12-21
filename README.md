![Daedalus](brand/banner.png)

# Daedalus Web 1.0.0

An IDE for web pages and web apps, on the [Daedalus Platform](../DaedalusPlatform).

- **Languages**: HTML, CSS, SCSS, Less, JavaScript, TypeScript, JSX, JSON, Markdown,
  YAML, TOML and shell, with completion, errors, quick fixes, rename, find usages
  and formatting for HTML, CSS, JavaScript, TypeScript and JSON. Find usages and
  rename see all files when the project has a `tsconfig.json` or `jsconfig.json`,
  otherwise only the open ones. Vue, Svelte, Astro
  and XML have colours and structure only.
- **Faster writing**: `ul>li*3` and Tab, tags that close themselves, several carets.
- **Pages**: opens in your browser from a server on your computer, and follows every save.
- **Node.js**: scripts of `package.json`, single files, and a debugger with
  breakpoints, steps, variables and expressions.
- **Packages**: see, install, add and remove them.
- **Git**: changes, side-by-side differences, commit, push, branches, log.
- Terminal, search everywhere (Shift Shift), dark and light. The shortcuts are
  the ones of IntelliJ IDEA.

Nothing of a project runs before you say that you trust it. The IDE itself sends
nothing over the network, with one exception: when a JSON file names a schema on
the web (`$schema`), the JSON server fetches it. npm, Git and your own programs
do what you ask of them.

## Build

    scripts/cargo-safe run -- FOLDER            # needs ../DaedalusPlatform beside it
    scripts/cargo-safe build --release && packaging/linux

The package has Node.js and the language servers in it. In a build from source,
they are taken from the PATH: `typescript`, `typescript-language-server` and
`vscode-langservers-extracted`.

All checks: `../DaedalusPlatform/scripts/check`.

| Folder | |
|---|---|
| `app` | `main.rs`: the name, the logo and the list of plugins |
| `plugins/web` | Everything about the web |
| `brand` | Logo, icons and banner |

## Not in 1.0.0

A page view inside the IDE, a database window, an assistant, and updates from
inside the IDE. Packages are made for Linux; Windows and macOS are not tested.

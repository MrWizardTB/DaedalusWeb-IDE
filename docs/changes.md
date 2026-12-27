# Changes

## 1.0.7 (2026-12-27)

- The whole source in one repository: `core/` holds the Daedalus core (Platform 1.0.6, branch
  `fast-v1`, 3d327ca), so one clone builds the IDE, with nothing beside it.

## 1.0.6

- New Project is wider. The list on the left can be searched and is split into New
  Project, Frameworks, Back end, Apps, and Libraries and tools; Enter in the search
  chooses the first match. The one chosen shows its logo, what it makes and a link to
  its site, then its own options, then the folder it will make. The window keeps one
  size whatever you choose.
- Each framework's choices are its generator's own flags, so the generator asks as
  little as it can: TypeScript or JavaScript, linter, Tailwind, router, tests,
  templates, SvelteKit's add-ons and so on. The command shown changes with them; once
  you edit it by hand, it is left as you wrote it. Next.js, Angular, Vite and React
  Router can be made with an older major version.
- Eleven more starters: Qwik, Preact, Lit, NestJS, Fastify, Hono, Electron, Tauri, a
  browser extension (WXT), a library (tsdown) and a monorepo (Turborepo). Remix is
  under React Router, which is what it became.
- Node.js: New Project lists the versions on this computer: the one on the PATH, then
  those of nvm, n, Volta, fnm and asdf (newest first), then the system's and the IDE's
  own. A project made with
  another one keeps it: it comes first for its setup commands and its run
  configurations.
- "Create Git repository" decides for every generator: none makes a repository of its
  own. A generator that does not install its packages is followed by an install.
- Settings has more pages: Code Editing, Code Style (indents, tab size, line length
  and quotes per language, kept in the project's `.editorconfig` and used by Reformat
  and Prettier), File Encodings, File Types (names that open as another language;
  names left out of the Project window and searches), Live Templates (your own
  snippets with `$NAME$` places, and ready ones for JavaScript and React), and Inlay
  Hints by kind. The tree folds its groups and remembers them; the window is larger.
- Fixed: a file's byte-order mark was dropped when it was saved; `.editorconfig`'s
  `end_of_line` was not written on save; the status bar's indentation changed back
  while typing.

## 1.0.5

- Run configurations as in WebStorm. Run › Edit Configurations lists them by kind,
  with Add, Remove, Copy, Save and Move Up/Down above the list. Each has its own
  fields: an npm script chooses its script from package.json, its package manager and
  Node options; a Node.js file its interpreter and options. All have arguments, a
  working folder with Browse, environment variables in a table, variables from a
  `.env` file, Allow multiple instances, and Before launch: other configurations run
  first, in order, each having to succeed. Run, OK, Cancel and Apply at the bottom;
  a name already used, or a configuration that runs itself first, is said before
  anything is saved.
- The toolbar's Run, Debug and Stop stay in place: Run becomes Rerun while it runs,
  and Rerun restarts the same run in its tab instead of starting a second one. The
  list offers Current File, the temporary configurations made to run a file, and Save
  Configuration to keep one; hovering a row shows Run, Debug and Stop for it.
- Debug for npm scripts run with npm or pnpm: the script's own Node.js programs stop
  at breakpoints.
- Fixed: renaming a configuration found in the project showed it twice; a
  `.daedalus/run.toml` that could not be read was taken as empty and written over at
  the next save (it is now said, and kept).
- The AI Assistant can answer with a model of OpenRouter, Anthropic or Google, with
  your own key (Settings › Tools › Daedalus AI, or the variables
  `OPENROUTER_API_KEY`, `ANTHROPIC_API_KEY`, `GEMINI_API_KEY`). Load Models lists the
  company's models, to search and choose; the Assistant shows which company and
  model answer, and its menu switches between them and the models on this computer.
  The question, the code sent with it and the conversation go to that company, under
  its terms. Write Comment and code offered as you type stay on this computer unless
  you allow them to go too. Keys are kept apart from the settings, readable by you
  only, and given to curl on its input, never on a command line. Claude models that
  can pass a declined request to another Claude model do so, on Anthropic's side.

## 1.0.4

- The source is open, under the MIT licence: Daedalus Web and the Daedalus Platform it is
  built on are on GitHub.
- The Tests window, for Vitest, Jest and Playwright. Run a test file, or the green mark
  beside any `it`, `test` or `describe` in the margin, and the window shows the files,
  groups and tests with how each ended and how long it took. The first failure is
  chosen, with its message beside the tree and a link to the line where it failed;
  double-click a test to go there. Run Again, Run the Failed Tests Again (the others
  keep their results), Stop, Hide Passed and Show the Output are at its top. After a
  run the marks show passed, failed or skipped, and still find their tests after you
  add lines above them. A test whose name is filled in at run time (`each`), or that
  sits in such a group, runs with the nearest group that has a plain name. Playwright
  tests run in several browsers show one row per browser. Tried with Vitest 3 and 5,
  Jest 30 and Playwright 1.66. Tests of Node.js itself still run in Run.
- Problems at line end: a line's error or warning is written after its code, in its
  colour, as far as there is room (Settings › Editor, or View › Show or Hide Problems
  at Line End). On by default.
- A tag renamed is renamed at both ends: typing in `<div>` changes `</div>` too, and
  one Undo takes back both. HTML, JSX, TSX, Vue and Svelte, through their language
  servers.
- Check for Updates (Help): asks GitHub whether a newer Daedalus Web is out, and says
  so with a link to its page. It also looks once a day by itself; Settings › System ›
  Updates turns that off. Nothing is sent but the request, nothing is downloaded or
  installed for you.

## 1.0.3

- The AI Assistant window (right side, or View › Tool Windows): ask about your code and
  read the answer as it is written. The selection, or the lines around the caret, go
  with the question; the window shows which lines, and a click leaves them out. Code in
  an answer is coloured as in the editor, with Copy and Insert at Caret (one Undo takes
  it back). Stop ends an answer; New Chat starts over. Explain Code, Find Problems and
  Write Tests are in Code › AI Actions. The conversation is kept while the IDE runs and
  is never written to disk.
- Daedalus AI runs its models with llama.cpp's server, which comes with the IDE. On a
  four-thread laptop (i3-1115G4) it writes Qwen2.5-Coder-1.5B's answers at about 20
  tokens a second, against 14 with the engine of 1.0.2, and Qwen2.5-0.5B's at about
  43. Two threads are used, so typing stays quick.
- Three models, by their own names, in Settings › Tools › Daedalus AI:
  Qwen2.5-Coder-1.5B-Instruct (the default and the best at code, 1.1 GB, about 1.7 GB of
  memory while in use), Qwen2.5-0.5B-Instruct (faster, 491 MB) and SmolLM2-360M-Instruct
  (the smallest, the model of 1.0.2, found again if you downloaded it). Choose the one
  the Assistant uses; Write Comment uses whichever is already loaded. A download goes on
  from where it stopped, and a model file you already have can be used instead, if it
  is the same file (its SHA-256 is checked).
- One model is in memory at a time, for every Daedalus window, and it is given back
  after five idle minutes, also when the IDE has been closed; if the program holding
  it is stopped by force, the model goes with it. When the
  computer has too little free memory for the model, the answer says so first instead
  of crawling silently.
- A list's item chosen with Enter closes the list, as a click does: the next click
  goes where it is aimed (the model picker, and every such list).
- The Assistant has a new icon and Daedalus AI a new logo: the Daedalus maze in a
  speech bubble, its centre gold.
- New pictures for 1.0.3, from a real answer of the Assistant, and a social kit for
  Daedalus Web (YouTube, X, Instagram, GitHub, LinkedIn) in `brand/social`, drawn with
  the Daedalus Studio's social maker.

## 1.0.2

- A steady window between monitors of different scales. On X11 the window no longer
  changes size and shakes as it crosses from one monitor to another: it keeps the scale
  of the monitor it started on. Dragging the window follows the pointer exactly, from
  where the button went down to where it was let go.
- Two or three projects at once, each in its own window. Opening a project asks This
  Window or New Window, as WebStorm does (with "Remember, don't ask again", and a
  setting under System). A project already open in another window comes to the front
  there. The windows share settings and recent projects without losing each other's
  changes.
- New Project runs the framework's generator in the Terminal by default, and shows its
  commands in a box you can edit: add your own lines before or after, one a line. They
  are remembered for each generator. Vite and Express can still be set up by Daedalus.
- Daedalus AI, on this computer only: a small model (SmolLM2-360M, 389 MB, downloaded
  once from Settings › Tools › Daedalus AI) writes a one-line comment for the code at
  the caret (Ctrl+Alt+/) and offers code for a comment you write (Alt+\, or by itself
  when you pause under a comment; Tab inserts, Esc dismisses). Nothing you write leaves
  the computer. It is good at comments; its code is often wrong, so read it.
- Colours in style sheets and markup have a swatch in the gutter; a click opens a
  picker, and the colour is written back as it was written (#hex, rgb(), hsl()).
  Resting the mouse on `src="…"`, `url(…)` or an imported picture shows it, with its
  size.
- HTTP requests: choose the environment of `{{names}}` in the Response window; sent
  requests are kept in a History tab, to show again or send again; Copy Request as cURL
  and as fetch. The history is kept in your own data folder, readable only by you, and
  never in the project, since a request may carry a token.
- The npm window lists the scripts of package.json; one click runs one. A dependency
  whose range leaves out the newest version is marked in package.json with a fix that
  updates it, and Packages shows the newer version.
- Surround with Emmet (Ctrl+Alt+J): `ul>li*` makes an item of each selected line. The
  lines are put in as they are, `|` and `$` too.
- Plugins are listed by kind with their logos. Welcome, About and Setup show the
  Daedalus name as the splash does; About credits the fonts and what each plugin brings.

- Steadier scrolling and moving. The editor, the diff, the terminal, the project tree and
  the database results draw their rows whole pixels apart and scroll by whole pixels, so
  at any zoom (0.9 too) rows no longer shift by a pixel as they move. A splitter follows
  the pointer from where it was grabbed. Inlay hints are no longer cleared and drawn
  again while you scroll. A dialog keeps its top edge where it opened, so choosing in a
  list does not move it up and down.
- Plugins can be installed from disk: a folder, a .zip or a .tar.gz with a plugin.toml.
  An installed plugin brings commands that run in the Terminal (in Tools and Find
  Action), themes and icon packs; the Plugins window shows its commands before it is
  installed. Uninstall removes it; plugins that come with the IDE can be turned off. The
  Plugins window lists Built-in and Installed, and runs a plugin's actions and opens its
  tool windows. `daedalus-web --plugins web,database`, `--disable-plugin database` and
  `--list-plugins` choose the plugins for one start.
- New Project can also set up Vite (with TypeScript) and Express itself: choose Daedalus
  under "Set up by", and it writes the project, makes the Git repository, opens it and
  installs the packages in the Terminal. The framework's own generator stays the default,
  and its command can be copied to run by hand. The other frameworks use their generator.

- The window's own title bar, as in WebStorm on Linux: the toolbar moves the window, a
  double click fills the screen, and minimize, maximize and close end it. The edges
  resize it. "Use the system title bar" in Settings gives it back to the window manager.
- Setup at the first start, in the look of the brand: colours and size, what is on
  the computer (Git, package managers, plugins), the name and e-mail of your commits,
  and where to begin (New Project, Open, Clone Repository). Every step has a default,
  and Skip setup keeps the settings as they are. Help > Run Setup Again shows it once
  more. The window's buttons stay at the top, and it moves from there as always. A
  project opened at the first start asks whether to trust it after Setup. A window
  larger than its screen is made to fit; one that fits keeps its size.
- The package manager for new projects can only be one that is installed.
- A splash screen while the IDE starts, with the bar showing the real steps; it can be
  turned off in Settings. The window's size, and whether it filled the screen, are
  remembered.
- Clone Repository, from the Welcome page and the File menu, with Git's progress. It
  never waits for a password; it says what to do instead. Cancel takes away what it wrote.
- New Project makes a project with each framework's own generator: Vite, Next.js, Nuxt,
  SvelteKit, Astro, Angular, Vue, React Router, Expo, Solid and Express, with npm, pnpm,
  Yarn, Bun or Deno. It runs in the Terminal, in the new folder, and asks its own
  questions; Git comes after it. Vite and Express can also be set up by Daedalus (above).
- Plugins (Tools menu, the Welcome page and Settings): each plugin with what it adds
  (languages, tool windows, run configurations, new projects) and whether each language
  server comes with the IDE, was found on the computer, or is missing and how to get it.
  Turning one off or on offers Restart. There is no marketplace; plugins can be
  installed from disk (above).
- npm and npx come with the IDE, beside its Node.js, so projects can be made, installed
  and run on a computer without Node.js. A Node.js you install yourself comes first.
- The browsers' buttons in the editor's corner show each browser's own icon and sit on
  the row of the problem counts. Packages without a package.json: the button no longer
  covers its words.

- The look of WebStorm's new interface: its greys in Dark, white and light grey in Light,
  the Inter font, small rounded corners, the main button of a dialog in the product's
  colour, and the keyboard focus in the same colour. "More" is three dots on end.
- Pinned tabs: they stay at the front and are kept when other tabs are closed.
- Sticky lines: the first line of the function you are in stays at the top while you scroll.
- Zen mode (View): only the code, on the whole screen.
- Last Edit Location (Ctrl+Shift+Backspace).
- Quick Documentation (Ctrl+Q) and Parameter Info (Ctrl+P) at the caret. Exit has no
  shortcut any more, as in WebStorm on Linux and Windows.
- Go to Implementation (Ctrl+Alt+B) and Go to Type Declaration (Ctrl+Shift+B).
- Search Everywhere has a Symbols tab: functions, classes and types of the whole project,
  as you type. Go to Symbol in Project (Ctrl+Alt+Shift+N) opens it.
- Search matches the way WebStorm does: each letter goes on from the one before or starts
  a word, so "gtsy" finds "Go to Symbol" and "tot" no longer finds "Duplicate Line or Selection".
- Code help for TOML (Taplo: errors, formatting, structure), indented Sass (Some Sass)
  and Markdown (VS Code's server: links and paths completed, broken links marked,
  outline), all brought along with the IDE. PostCSS files get the CSS server.
- The branch popup has a search field (Enter switches to the first branch that fits),
  and groups its branches as Local and Remote.
- Settings lists its pages in groups as WebStorm does (Appearance & Behavior, Keymap,
  Editor, Plugins, Version Control, Languages & Frameworks, Tools), shows where the page
  is over it ("Editor › Font"), and marks the words of the search in the settings that
  have them; Keymap lists the actions that have them. New pages: Font, with the code as
  it will look; Git, with the name and e-mail of your commits (written to Git's own
  settings on OK or Apply, never on Cancel); Node.js, with where Node.js and each
  package manager come from and the one New Project offers first. Cancel, Apply and
  OK; Cancel and Escape put back what was there.
- Search Everywhere looks like WebStorm's: tabs as words with a line under the chosen one,
  the folder after the file name, and the full path of the chosen file under the list.
  Project symbols get the icon of their kind, and the selection stays put while answers arrive.
- The status bar shows where the caret is in the code after the file's path
  (Cart › add()); a click goes there.
- Completion in CSS, SCSS, Less, HTML and JSON. Their servers offer it only to editors
  that take snippets, and the IDE did not say it did, so there was none; snippets go in
  with the caret at their first stop (`display: |;`) or their first placeholder chosen,
  so typing replaces it. A snippet over several lines follows the line's indent.
- Documentation shows `<` and `>` instead of `&lt;` and `&gt;`, and leaning words lean.
- The tool window you work in has its stripe button in the product's colour; Commit and
  Git had each other's icons, and Git is now the lowest button.
- The problem counts are in the editor's top right corner; matching letters in Search
  Everywhere and completion are on the colour of found text.
- Commit window: a row of tools (Refresh, Undo the Changes, Show Changes), Amend, and the
  message on the editor's ground in the code's letters.
- Welcome screen: one ground, Settings as a gear, tiles for New Project and Open on the
  first start, and a field that narrows the list of projects.
- Search Everywhere: Match Case and Words are toggles at the end of the search field, as
  in WebStorm. Settings has lines between its pages, its page and its buttons.
- Dialogs fit small windows and large sizes (150 %): Settings, Search, New Project and Run
  Configurations keep their buttons on the screen.
- When Git does not know your name, the Commit window says how to tell it.
- Reopen Closed Tab (Ctrl+Shift+T).
- Recent Locations (Ctrl+Shift+E): the places you jumped from, with their code.
- New icons for pin, Zen mode and sticky lines; View has Show or Hide Sticky Lines.
- Fixed: closing the last tab with its own button no longer stops the IDE; Escape
  closes Search Everywhere; shortcuts read "Ctrl+/" instead of "Ctrl+Slash";
  the branch in use no longer looks disabled; a button that cannot be used yet is still
  readable; the hint over code no longer covers an open menu; the Database window's Connect
  button sits under its words; the size sliders in Settings show their rail; the editor no
  longer changes height when the caret leaves a function; Shift Shift is seen even when
  both presses come within one slow frame.
- The status bar no longer repeats the notifications bell.
- Themes: Dark, Light, Light with Dark Toolbar and High Contrast, or Dark and Light by the system;
  your own theme as one `.toml` file in the themes folder (the colours in use can be
  saved as a start, and a theme file from elsewhere imported), an accent colour of your choice, and the colour scheme of the code
  chosen apart from the theme. See the platform's docs/themes.md.
- Fonts: any font on the computer for the code and for the interface, each with its
  size, and ligatures on or off; a fallback font for the letters the code font lacks;
  fonts in the IDE's fonts folder are used without installing them. A font that cannot
  be read is named and left out.
- Icon packs: a folder of SVG files, from the icons folder, a theme or a plugin, takes the
  place of some or all of the icons; a broken one is named and the IDE's own is kept.
  File icons for tests, lock files, licences, logs, pictures, fonts, tables and archives,
  and for configuration files found by their names (vite, vitest, jest, playwright,
  cypress, `.env.*`).
- Split editor: Split Right and Split Down (View menu, Find Action and the tab's menu)
  put the file in a second pane, Move to Opposite Group moves a tab there, and Unsplit
  brings all back. Each pane has its tabs; a file in both panes is one text with a caret,
  scroll and Find bar in each.
- Soft wrap: long lines break at the window's edge, the rows after the first under the
  line's indent; for all files in Settings › Editor › General, or one file with View ›
  Soft-Wrap This File. Up and Down go by rows on the screen.
- Show Whitespaces (View menu and Settings): spaces as dots and tabs as arrows.
- The branch popup: a menu for each branch (Checkout, New Branch from it, Compare with
  the current one, Merge, Rebase, Push, Rename, Delete), and the Remote group always.
  Deleting asks first, and asks again when the branch has commits no other branch has.
- package.json, tsconfig.json and jsconfig.json are checked against their schemas, which
  come with the IDE (from SchemaStore): a wrong value is marked, with what was expected.
  `.env` files are coloured, with their names in the outline.
- XML: errors and completion from LemMinX, which comes with the IDE.
- New pictures for 1.0.2 (`scripts/pictures` makes them from a screenshot).
- Project logos: a project of the Welcome list has a menu (the dots, or a right click)
  with Change Project Logo…, which takes an SVG file and keeps it in the project as
  `.daedalus/icon.svg`; the logo shows in the list, the toolbar and Recent Projects.
  The menu also has Show in Files, Copy Path and Remove from Recent Projects.
- SVG files open as code and picture side by side, with a switch for code only, both,
  or the picture only. The picture follows the text as it is typed.
- New Project: HTML Page, a page in HTML, CSS and JavaScript written by Daedalus from
  the project's name, description and author, dark and light, nothing to install; and
  Express, set up by Daedalus or made by its own generator.
- The Welcome window's search field no longer runs under the buttons in a narrow
  window or with large text.

## 1.0.1

- Code help for Vue, Svelte, Astro, Angular, Tailwind CSS, YAML, shell, Dockerfile,
  GraphQL and ESLint; several servers can help in one file.
- The Database window, query files and the Result window. Statements that delete a table,
  or change every row, are asked about first. A connection can be read-only.
- HTTP requests in `.http` files.
- Prettier, short words for code (`log` and Tab), Optimize Imports, Go to Symbol in Project.
- Tests of a file, Deno, and nine more starters.
- Local History, TODO, Preview, pictures, colour squares, and who wrote the line.
- Fixed: a letter typed right before a shortcut such as Ctrl+S could get lost.
- The licence is now private: free to use, source not public.

## 1.0.0

The first version on the new platform.

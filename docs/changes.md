# Changes

## 1.0.2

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
- Code help for TOML (Taplo: errors, formatting, structure) and indented Sass (Some Sass),
  both brought along with the IDE.
- The branch popup has a search field, and groups its branches as Local and Remote.
- Reopen Closed Tab (Ctrl+Shift+T).
- New icons for pin, Zen mode and sticky lines; View has Show or Hide Sticky Lines.
- Fixed: closing the last tab with its own button no longer stops the IDE; Escape
  closes Search Everywhere; shortcuts read "Ctrl+/" instead of "Ctrl+Slash";
  the branch in use no longer looks disabled; a button that cannot be used yet is still
  readable; the hint over code no longer covers an open menu; the Database window's Connect
  button sits under its words; the size sliders in Settings show their rail; the strip of
  breadcrumbs under the code is gone when the caret is outside any function or class.
- The status bar no longer repeats the notifications bell.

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

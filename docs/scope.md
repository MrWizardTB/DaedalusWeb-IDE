# What Daedalus Web supports

"Tested" means tried with the real thing for 1.0.1, on Linux; "yes, 1.0.2" was tried for 1.0.2,
"yes, 1.0.3" for 1.0.3, "yes, 1.0.4" for 1.0.4.

| | How | Tested |
|---|---|---|
| JavaScript (ES5.1 and later), JSX, TypeScript | code help, debugger | yes |
| React, Next.js | new project with its own generator (Vite, Next.js, React Router), code help through TypeScript | yes; generators 1.0.2 |
| Vue, Svelte, Astro, Angular | new project with its own generator, code help in templates too | yes; generators 1.0.2 |
| Nuxt | new project with its generator, code help through Vue | generator only, 1.0.2 |
| React Native | new project with Expo's generator, code help through TypeScript | generator only, 1.0.2 |
| HTML, CSS, SCSS, Less, JSON | code help; completion from 1.0.2 (before, these servers offered none to the IDE). JSON keys come from a schema the file names (`$schema`); the IDE brings none of its own, so `package.json` and `tsconfig.json` get none | yes |
| Sass (indented) | code help (Some Sass) | yes, 1.0.2 |
| TOML | errors, formatting, structure (Taplo); no completion without a schema | yes, 1.0.2 |
| Tailwind CSS | completion, colours, warnings | yes |
| Markdown | colours, structure, preview; links checked and completed, outline (VS Code's Markdown server) | yes; code help 1.0.2 |
| YAML, shell | code help | yes |
| XML | colours, structure, closing tags; no language server | colours |
| SQL and PostgreSQL, MySQL, MongoDB, Redis | connections, queries, results | yes |
| SQLite | the same | yes |
| Oracle, Azure SQL | the same | **no**: only that the driver starts and reports a missing server |
| Tests with Node.js | run a file | yes |
| Tests with Vitest, Jest, Playwright | run a file, a group or one test from the margin; results in the Tests window, failed ones again | yes, 1.0.4 (Vitest 3.2 and 5.1, Jest 30.5, Playwright 1.66 with several browsers) |
| GraphQL, Dockerfile | code help | yes |
| PostCSS | as CSS: errors, warnings, colours, completion | yes, 1.0.2 |
| Terraform | colours; code help if you install `terraform-ls` | colours only |
| Deno | runs generators, tasks, code help if you install Deno | generators, 1.0.2 |
| Daedalus AI | the AI Assistant window, Write Comment, code for a comment; Qwen2.5-Coder-1.5B, Qwen2.5-0.5B or SmolLM2-360M run on this computer with llama.cpp; or, with the user's own key, a model of OpenRouter, Anthropic or Google over the internet (1.0.5: requests, answers and errors tried against a test server and the real services with a made-up key; answers from the real services not tried, as no key was at hand) | yes, 1.0.3, on Linux x64 with a CPU; no graphics card is used. Tried in 1.0.3: asking, Stop (also while a model loads), New Chat, choosing the model by mouse and keyboard, Insert at Caret and Undo, Write Comment, Write Code, each of the three models, a model file taken from the computer, a download stopped and resumed, two windows at once |

**Never here:** Python, Java, Kotlin, C#, Go, Rust, PHP and C++. They get editions of
their own on the same platform.

Not yet: changing rows in the result table, debugging in the browser, installing an update from inside (Check for Updates only says one is out)
the IDE. Packages are made for Linux; Windows and macOS are not tested.

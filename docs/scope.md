# What Daedalus Web supports

"Tested" means tried with the real thing for 1.0.1, on Linux; "yes, 1.0.2" was tried for 1.0.2.

| | How | Tested |
|---|---|---|
| JavaScript (ES5.1 and later), JSX, TypeScript | code help, debugger | yes |
| React, Next.js | starter, code help through TypeScript | yes |
| Vue, Svelte, Astro, Angular | starter, code help in templates too | yes |
| Nuxt | starter, code help through Vue | starter only |
| React Native | starter with Expo, code help through TypeScript | starter only, as a web build |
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
| Tests with Vitest, Jest, Playwright | run a file | **no** |
| GraphQL, Dockerfile | code help | yes |
| PostCSS | as CSS: errors, warnings, colours, completion | yes, 1.0.2 |
| Terraform | colours; code help if you install `terraform-ls` | colours only |
| Deno | starter, tasks, code help if you install Deno | **no** |

**Never here:** Python, Java, Kotlin, C#, Go, Rust, PHP and C++. They get editions of
their own on the same platform.

Not yet: changing rows in the result table, debugging in the browser, updates from inside
the IDE. Packages are made for Linux; Windows and macOS are not tested.

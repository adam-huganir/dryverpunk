# Dryverpunk

A RED4ext plugin (Rust, red4ext-rs) that drives Cyberpunk 2077 with a Logitech G923 wheel and force feedback.

## The docs wiki is the source of truth

`docs/` is an [Open Knowledge Format](https://github.com/open-knowledge-format/open-knowledge-format) v0.3 wiki. It holds the plan, the architecture, hardware facts, the FFB model, safety rules, task results and repo conventions.

- **Read it before working.** Start at `docs/index.md`. Then read the pages that relate to the task, such as `docs/design/overview.md` (scope and roadmap), `docs/contributing/development.md` (layout, build and conventions) and the matching page in `docs/tasks/`.
- **Keep it current.** When work changes or confirms something the wiki describes, update the page in the same change. Examples: a task result, a measured hardware value, a design decision.
- **Keep it short.** Pages say what is true now: rewrite the line that changed instead of adding a paragraph. No dates, recording names, test runs or who decided; those go in the commit and PR description. `docs/log.md` gets one sentence, and only for a result, a decision or a breaking change. See [What to write](docs/contributing/wiki-conventions.md#what-to-write).
- **Follow its format.** `docs/contributing/wiki-conventions.md` has the rules for frontmatter, page types, `status`, `verified`, links, indexes and the log. `task docs` builds the site and catches frontmatter Kiso can't read.

## Restyle and split for 1.0

Adam designs the types in the subjective areas (gameplay rules, feel tuning, UX and defaults) and may write any part himself. Agents port the rest to [`docs/contributing/code-style.md`](docs/contributing/code-style.md), but first sketch each area's shape and wait for Adam's approval. They adapt callers, and never rewrite code Adam wrote without asking. See [task 16](docs/tasks/16-core-rewrite.md) and [Split into mods](docs/design/mod-split.md).

## Quick reference

- Repo conventions: `docs/contributing/development.md#conventions`. For example, YAML files use `.yaml`.
- Commits and PR titles use Conventional Commits (`fix(hud): ...`). PRs are squash-merged: never add commits to a branch whose PR has merged; branch again from `main`.
- A renamed setting gets a migration in `crates/plugin/src/settings/migrations.rs`; removed and moved ones are handled without one. A changed default or lost value is noted in the docs and marked breaking.
- Release notes, the Nexus page and the README go with the change: a change players would notice updates, in the same PR, the version's `CHANGELOG.md` section (with **Breaking:** where needed), `nexus/file-descriptions.yaml`, `nexus/description.bbcode` and the `README.md` feature list. A changed requirement or tested game version also updates `nexus/metadata.yaml`, and a new credit updates `nexus/credits.bbcode` as well as the credits page. See `docs/contributing/development.md#conventions`.
- Changes merged without an in-game check go on `docs/contributing/in-game-checks.md`; remove an item once it passes in game.
- Attribution: whenever outside code, data, offsets or ideas are used, record them in `docs/references/credits.md` in the same change (what, where, license). The project is MIT; don't copy code from GPL sources without asking (the owner may relicense under the GPL if real GPL code is needed).
- Code comments describe the code as it is now; history (earlier versions, dates, test runs, recordings, who decided) goes in the commit and PR description.
- Commands: `task plugin`, `task check` (what CI runs, including `task lint`), `task deploy` (game closed), `task start`, `task plugin:log`, `task probe`, `task docs`.

# Dryverpunk

A RED4ext plugin (Rust, red4ext-rs) that drives Cyberpunk 2077 with a Logitech G923 wheel and force feedback.

## The docs wiki is the source of truth

`docs/` is an [Open Knowledge Format](https://github.com/open-knowledge-format/open-knowledge-format) v0.3 wiki. It holds the plan, the architecture, hardware facts, the FFB model, safety rules, task results and repo conventions.

- **Read it before working.** Start at `docs/index.md`. Then read the pages that relate to the task, such as `docs/design/overview.md` (scope and roadmap), `docs/contributing/development.md` (layout, build and conventions) and the matching page in `docs/tasks/`.
- **Keep it current.** When work changes or confirms something the wiki describes, update the page in the same change. Examples: a task result, a measured hardware value, a design decision. Record the change in `docs/log.md`.
- **Follow its format.** `docs/contributing/wiki-conventions.md` has the rules for frontmatter, page types, `status`, `verified`, links, indexes and the log. `task docs` builds the site and catches frontmatter Kiso can't read.

## `core/` is hand-written

`core/` is Adam's hand rewrite of the core crate (`src/`), and he writes every line of it himself ([task 16](docs/tasks/16-core-rewrite.md)). Agents never create, edit or delete files under `core/` by hand, even when asked to "just fix" something there: explain the change in a review comment instead. Tool rewrites are fine: `cargo fmt` and clippy's automatic fixes (`cargo clippy --fix`) may change files there. Agents may read `core/` and review it, and write the equivalence harness in `equiv/` and briefs under `docs/tasks/16-core-rewrite/`. `src/` is frozen as the oracle the harness compares against: change it only in both crates at once, or with Adam's go-ahead.

## Quick reference

- Repo conventions: `docs/contributing/development.md#conventions`. For example, YAML files use `.yaml`.
- Commits and PR titles use Conventional Commits (`fix(hud): ...`). PRs are squash-merged: never add commits to a branch whose PR has merged; branch again from `main`.
- No settings migrations until the first non-prerelease version: note the change in the docs and mark it breaking instead.
- Release notes, the Nexus page and the README go with the change: a change players would notice updates, in the same PR, the version's `CHANGELOG.md` section (with **Breaking:** where needed), `nexus/file-descriptions.yaml`, `nexus/description.bbcode` and the `README.md` feature list. A changed requirement or tested game version also updates `nexus/metadata.yaml`, and a new credit updates `nexus/credits.bbcode` as well as the credits page. See `docs/contributing/development.md#conventions`.
- Changes merged without an in-game check go on `docs/contributing/in-game-checks.md`; remove an item once it passes in game.
- Attribution: whenever outside code, data, offsets or ideas are used, record them in `docs/references/credits.md` in the same change (what, where, license). The project is MIT; don't copy code from GPL sources without asking (the owner may relicense under the GPL if real GPL code is needed).
- Code comments describe the code as it is now; history (earlier versions, dates, test runs, recordings, who decided) goes in the docs: task pages and `docs/log.md`.
- Commands: `task plugin`, `task check` (what CI runs, including `task lint`), `task deploy` (game closed), `task start`, `task plugin:log`, `task probe`, `task docs`.

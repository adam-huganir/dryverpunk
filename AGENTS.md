# Dryverpunk

A RED4ext plugin (Rust, red4ext-rs) that drives Cyberpunk 2077 with a Logitech G923 wheel and force feedback.

## The docs wiki is the source of truth

`docs/` is an [Open Knowledge Format](https://github.com/open-knowledge-format/open-knowledge-format) v0.3 wiki. It holds the plan, the architecture, hardware facts, the FFB model, safety rules, task results and repo conventions.

- **Read it before working.** Start at `docs/index.md`. Then read the pages that relate to the task, such as `docs/design/overview.md` (scope and roadmap), `docs/contributing/development.md` (layout, build and conventions) and the matching page in `docs/tasks/`.
- **Keep it current.** When work changes or confirms something the wiki describes, update the page in the same change. Examples: a task result, a measured hardware value, a design decision. Record the change in `docs/log.md`.
- **Follow its format.** `docs/contributing/wiki-conventions.md` has the rules for frontmatter, page types, `status`, `verified`, links, indexes and the log. `task docs` builds the site and catches frontmatter Kiso can't read.

## Quick reference

- Repo conventions: `docs/contributing/development.md#conventions`. For example, YAML files use `.yaml`.
- Commits and PR titles use Conventional Commits (`fix(hud): ...`). PRs are squash-merged: never add commits to a branch whose PR has merged; branch again from `main`.
- No settings migrations until the first non-prerelease version: note the change in the docs and mark it breaking instead.
- Changes merged without an in-game check go on `docs/contributing/in-game-checks.md`; remove an item once it passes in game.
- Attribution: whenever outside code, data, offsets or ideas are used, record them in `docs/references/credits.md` in the same change (what, where, license). The project is MIT; don't copy code from GPL sources without asking (the owner may relicense under the GPL if real GPL code is needed).
- Code comments describe the code as it is now; history (earlier versions, dates, test runs, recordings, who decided) goes in the docs: task pages and `docs/log.md`.
- Commands: `task plugin`, `task check` (what CI runs, including `task lint`), `task deploy` (game closed), `task start`, `task plugin:log`, `task probe`, `task docs`.

---
type: Convention
diataxis: reference
title: Wiki conventions
description: How pages in this wiki are written and maintained, following Open Knowledge Format v0.3.
tags: [meta, okf]
resource: https://github.com/open-knowledge-format/open-knowledge-format/blob/main/SPEC.md
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-24
---

# Format

`docs/` is an [Open Knowledge Format](https://github.com/open-knowledge-format/open-knowledge-format) v0.3 bundle. The bundle root is `docs/`; the root `index.md` declares `okf_version`.

- **One concept per file.** Every `.md` file except `index.md` and `log.md` is a concept and starts with YAML frontmatter.
- **`type` is required.** Types used here: `Project Plan`, `Architecture`, `Risk Register`, `Hardware Reference`, `Model Spec`, `Requirements`, `Task`, `Reference`, `Convention`, `Guide`, `Audit Report`, `Checklist`, `Tutorial`. Add a new type when none of these fits.
- **Recommended keys:** `title`, `description` (one sentence, reused in `index.md`), `tags` (a YAML list), and `resource` when the page describes an external thing with a URL.
- **Lifecycle:** `status: draft | stable | deprecated`. If it's missing, the page counts as `stable`. Open tasks and unmeasured tuning values stay `draft`. For a deprecated page, set `superseded_by` to the page that replaces it.
- **Trust:** agent-written pages carry `generated: {by: <tool>/<model>, at: <date>}`. When a person checks a page, add `verified: [{by: "human:<id>", at: <date>}]`. Hardware facts aren't verified until they've been tested on the real device.
- **Dates:** `YYYY-MM-DD` or an ISO 8601 date-time with an offset.
- **Spelling:** American English (tire, curb, center, asphalt, color, -ize), in pages and code comments.
- **Extension keys:** project-specific keys, such as `task_result` on task pages, are allowed. Consumers ignore keys they don't know. The `diataxis` key (`tutorial | how-to | reference | explanation | record`) records which [Diátaxis](https://diataxis.fr/) quadrant a page serves; every typed page carries it.

# Layout

Pages are grouped by who reads them, not by page type. Put a new page in the folder whose reader needs it:

| Folder | For | Examples |
| --- | --- | --- |
| `using/` | People playing with the mod | Settings, button mappings, VR, hardware |
| `design/` | Understanding what it does and why | Overview and [roadmap](../design/overview.md#roadmap), architecture, [FFB model](../design/ffb/model.md), safety, risks |
| `internals/` | Game reverse-engineering knowledge | [Memory layout](../internals/memory-layout.md), [memory scan](../internals/memory-scan.md) |
| `tasks/` | The research record: one question, test and result each | Task pages, numbered |
| `references/` | Outside projects and generated game data | Credits, mods, tools, `game-api/` ([NativeDB](../references/game-api/nativedb.md)) |
| `contributing/` | Working on the code and this wiki | Development, these conventions, `audits/` |

`index.md` and `log.md` stay at the root. Keep current-state pages current: state what is true now, and leave the dated history to `log.md` or a short note.

# Links

- Use normal markdown links: relative (`../design/ffb/model.md`) or bundle-absolute (`/design/ffb/model.md`, resolved from `docs/`).
- `[[wikilinks]]` are not links in OKF; don't use them.
- Links to pages that don't exist yet are allowed and mark knowledge still to write.

# Indexes and log

- Each directory has an `index.md`: no frontmatter (except the root), `#` headings, and bullets in the form `[Title](path) - description`, where the description is the page's frontmatter `description`. A task index may follow it with the result in a few words ("Pass: ..."). Subdirectories are listed with a trailing slash.
- When you add, rename or remove a page, update its directory's `index.md`.
- `log.md` at the root records changes under `## YYYY-MM-DD` headings, newest first. Bold leading words name the kind of change: **Creation**, **Update**, **Deprecation**, **Result**.

# Math

Write formulas in LaTeX with GitHub's math syntax, which also renders on GitHub:

- **Display:** a fenced block with the `math` language.
- **Inline:** a dollar sign and backticks around the formula, for example $`\alpha_f = \delta - \arctan\frac{v_y + a\,r}{v_x}`$ written as ``$`\alpha_f = ...`$``.

Don't use bare `$...$`: Kiso would treat the LaTeX as Markdown. The site renders math with KaTeX ([Building the site](#building-the-site)); a formula KaTeX can't parse shows in red.

# Building the site

`task docs` (or `uv run scripts/okf_site.py`) renders this wiki with [Kiso](https://github.com/oak-invest/kiso) into `target/docs-site/` (open `index.html`). It needs Java 25 or later, found through `JAVA_HOME` or on PATH. The script builds from a temporary copy and adjusts it for Kiso 0.2.7: bare dates become datetimes, and heading anchors are fixed after the build. It bundles Mermaid and KaTeX (both pinned by npm integrity) into pages that have diagrams or math. You don't need to write pages differently for it. Kiso warns that it doesn't know `okf_version` 0.3; the warning is harmless.

# Tasks

Record a task result on its page under `# Result`. Set the extension key `task_result` to `pending`, `pass`, `fail`, `partial`, or `decided` (settled by a project decision instead of a test). A finished task sets `status: stable`; an open one stays `draft`. Put offsets, type names and call sites under `# Findings`. Add a **Result** entry to `log.md`.

---
type: Convention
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
- **`type` is required.** Types used here: `Project Plan`, `Architecture`, `Risk Register`, `Hardware Reference`, `Model Spec`, `Requirements`, `Task`, `Reference`, `Convention`. Add a new type when none of these fits.
- **Recommended keys:** `title`, `description` (one sentence, reused in `index.md`), `tags` (a YAML list), and `resource` when the page describes an external thing with a URL.
- **Lifecycle:** `status: draft | stable | deprecated`. If it's missing, the page counts as `stable`. Open tasks and unmeasured tuning values stay `draft`. For a deprecated page, set `superseded_by` to the page that replaces it.
- **Trust:** agent-written pages carry `generated: {by: <tool>/<model>, at: <date>}`. When a person checks a page, add `verified: [{by: "human:<id>", at: <date>}]`. Hardware facts aren't verified until they've been tested on the real device.
- **Dates:** `YYYY-MM-DD` or an ISO 8601 date-time with an offset.
- **Extension keys:** project-specific keys, such as `task_result` on task pages, are allowed. Consumers ignore keys they don't know.

# Links

- Use normal markdown links: relative (`../ffb/model-v1.md`) or bundle-absolute (`/ffb/model-v1.md`, resolved from `docs/`).
- `[[wikilinks]]` are not links in OKF; don't use them.
- Links to pages that don't exist yet are allowed and mark knowledge still to write.

# Indexes and log

- Each directory has an `index.md`: no frontmatter (except the root), `#` headings, and bullets in the form `[Title](path) - description`. Subdirectories are listed with a trailing slash.
- When you add, rename or remove a page, update its directory's `index.md`.
- `log.md` at the root records changes under `## YYYY-MM-DD` headings, newest first. Bold leading words name the kind of change: **Creation**, **Update**, **Deprecation**, **Result**.

# Building the site

`task docs` (or `uv run scripts/okf_site.py`) renders this wiki with [Kiso](https://github.com/oak-invest/kiso) into `target/docs-site/` (open `index.html`). It needs Java 25 or later, found through `JAVA_HOME` or on PATH. The script builds from a temporary copy and adjusts it for Kiso 0.2.7: bare dates become datetimes, and heading anchors are fixed after the build. You don't need to write pages differently for it. Kiso warns that it doesn't know `okf_version` 0.3; the warning is harmless.

# Tasks

Record a task result on its page under `# Result`. Set the extension key `task_result` to `pass`, `fail`, `partial`, or `decided` (settled by a project decision instead of a test), and set `status: stable`. Put offsets, type names and call sites under `# Findings`. Add a **Result** entry to `log.md`.

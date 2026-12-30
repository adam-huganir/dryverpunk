---
type: Convention
title: Wiki conventions
description: Open Knowledge Format v0.3 rules and building the docs site.
tags: [meta, okf]
resource: https://github.com/open-knowledge-format/open-knowledge-format/blob/main/SPEC.md
status: stable
---

`docs/` is an [Open Knowledge Format](https://github.com/open-knowledge-format/open-knowledge-format) v0.3 bundle rooted at `docs/index.md`.

- **Frontmatter:** Every `.md` file except `index.md` and `log.md` starts with YAML frontmatter containing `type` (`Project Plan`, `Architecture`, `Risk Register`, `Hardware Reference`, `Model Spec`, `Requirements`, `Task`, `Reference`, `Convention`, `Guide`, `Checklist`), `title`, `description`, `tags`, and `status` (`draft | stable | deprecated`). Use American English and `YYYY-MM-DD` dates.
- **Indexes & log:** Each folder has an `index.md` (no frontmatter except root) listing pages as `[Title](path) - description`. Keep `docs/log.md` newest-first under `## YYYY-MM-DD` headings (**Creation**, **Update**, **Deprecation**, **Result**).
- **Links & math:** Use normal relative/bundle-absolute markdown links (never `[[wikilinks]]`). Math uses fenced ```` ```math ```` blocks or inline ``$`...`$`` (never bare `$...$`).
- **Build:** `task docs` (`uv run scripts/okf_site.py`) renders to `target/docs-site/` via Kiso (needs Java 25+), bundling Mermaid and KaTeX automatically.

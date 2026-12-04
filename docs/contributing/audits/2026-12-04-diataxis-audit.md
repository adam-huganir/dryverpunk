---
type: Audit Report
diataxis: record
title: Diátaxis audit 2026-12-04
description: All 60 wiki pages classified into the four Diátaxis document types, with the quadrants that have no page and one layout recommendation.
tags: [audit, docs, meta, diataxis]
status: draft
resource: https://diataxis.fr/
generated:
  by: omp/qwen4-35b-a3b
  at: 2026-12-04
---

# Method

This audit applies the [Diátaxis](https://diataxis.fr/) framework — Tutorial, How-to, Reference and Explanation — to every page of this wiki, using the [documentation-writer skill](https://github.com/MarieLynneBlock/arcanum-artifex/blob/main/skills/documentation/documentation-writer/SKILL.md) (Marie-Lynne Block, commit `0115f49`, vendored verbatim at `.claude/skills/documentation-writer/SKILL.md`). The skill prescribes a clarify step, an outline-then-approval gate, and writing; its four document types are the rubric here.

The pages were enumerated with `git ls-files docs` at commit `119af2c`: 60 Markdown files — 47 carry an OKF `type:`, `docs/index.md` has frontmatter without one, and 11 directory `index.md` files plus `log.md` have no frontmatter. Each page was classified from its frontmatter and heading structure, with the body opened only where the headings did not settle the question.

The rubric adds a fifth bucket, **Record**, for pages that document a process rather than serve a reader's goal: OKF `Task` pages (22), `Audit Report` pages (2), directory indexes and `log.md`. Diátaxis describes documents a reader uses; these record what the project found, decided and changed. No page was moved or rewritten by this audit; it proposes changes only.

# Rubric

| Diátaxis type | Question it answers | Default for these OKF `type:` values |
| --- | --- | --- |
| Tutorial | "Teach me to do this from nothing" | none in use — the gap |
| How-to | "I have problem X, what are the steps" | `Guide`, `Checklist` |
| Reference | "What is X, exactly" | `Reference`, `Hardware Reference`, `Convention` |
| Explanation | "Why is it this way" | `Architecture`, `Model Spec`, `Requirements`, `Risk Register` |
| Record (outside Diátaxis) | "What did we find / decide / change" | `Task` (22), `Audit Report` (2), `Project Plan`, directory `index.md` (11), `log.md` |

One primary type per page, decided by what the page is *for*, not what it contains. A page that serves two quadrants whole gets `mixed` with both named. The verdict column says whether the page fits its folder: `fits` (one quadrant, folder matches its reader), `mixed`, or `misfiled` (the reader of this page is not the folder's reader, or the `type:` value disagrees with the Diátaxis type).

# Classification

| docs/<path> | folder | OKF type | Diátaxis type | verdict |
| --- | --- | --- | --- | --- |
| docs/contributing/audits/2026-11-30-docs-audit.md | contributing/audits | Audit Report | Record | fits |
| docs/contributing/audits/2026-12-02-docs-audit.md | contributing/audits | Audit Report | Record | fits |
| docs/contributing/audits/index.md | contributing/audits | (none) | Record | fits |
| docs/contributing/development.md | contributing | Guide | Reference + How-to | mixed |
| docs/contributing/in-game-checks.md | contributing | Checklist | Record | misfiled |
| docs/contributing/index.md | contributing | (none) | Record | fits |
| docs/contributing/wiki-conventions.md | contributing | Convention | Reference | fits |
| docs/design/architecture.md | design | Architecture | Explanation | fits |
| docs/design/ffb/index.md | design/ffb | (none) | Record | fits |
| docs/design/ffb/model.md | design/ffb | Model Spec | Explanation + Reference | mixed |
| docs/design/ffb/safety.md | design/ffb | Requirements | Explanation | fits |
| docs/design/index.md | design | (none) | Record | fits |
| docs/design/overview.md | design | Project Plan | Record | fits |
| docs/design/risks.md | design | Risk Register | Record | fits |
| docs/index.md | docs root | (none) | Record | fits |
| docs/internals/index.md | internals | (none) | Record | fits |
| docs/internals/memory-layout.md | internals | Reference | Reference | fits |
| docs/internals/memory-scan.md | internals | Guide | How-to + Explanation | mixed |
| docs/log.md | docs root | (none) | Record | fits |
| docs/references/credits.md | references | Reference | Reference | fits |
| docs/references/direct-wheel-comparison.md | references | Reference | Reference | misfiled |
| docs/references/game-api/index.md | references/game-api | (none) | Record | fits |
| docs/references/game-api/nativedb.md | references/game-api | Reference | Reference | fits |
| docs/references/game-api/vehicle-api.md | references/game-api | Reference | Reference | fits |
| docs/references/game-api/vehicle-tweakdb.md | references/game-api | Reference | Reference | fits |
| docs/references/index.md | references | (none) | Record | fits |
| docs/references/mods.md | references | Reference | Reference | fits |
| docs/references/tools.md | references | Reference | Reference | fits |
| docs/tasks/01-vr-port-baseline.md | tasks | Task | Record | fits |
| docs/tasks/02-plugin-language.md | tasks | Task | Record | fits |
| docs/tasks/03-device-ffb-in-game.md | tasks | Task | Record | fits |
| docs/tasks/04-xinput-steering-linearity.md | tasks | Task | Record | fits |
| docs/tasks/05-vehicle-telemetry.md | tasks | Task | Record | fits |
| docs/tasks/06-rumble-source.md | tasks | Task | Record | fits |
| docs/tasks/07-ingame-wheel-lock-to-lock.md | tasks | Task | Record | fits |
| docs/tasks/08-ffb.md | tasks | Task | Record | fits |
| docs/tasks/08-ffb/08.1-aligning-torque.md | tasks/08-ffb | Task | Record | fits |
| docs/tasks/08-ffb/08.10-safety-gate.md | tasks/08-ffb | Task | Record | fits |
| docs/tasks/08-ffb/08.11-damage.md | tasks/08-ffb | Task | Record | fits |
| docs/tasks/08-ffb/08.2-centering.md | tasks/08-ffb | Task | Record | fits |
| docs/tasks/08-ffb/08.3-damping-friction.md | tasks/08-ffb | Task | Record | fits |
| docs/tasks/08-ffb/08.4-soft-lock.md | tasks/08-ffb | Task | Record | fits |
| docs/tasks/08-ffb/08.5-road-suspension.md | tasks/08-ffb | Task | Record | fits |
| docs/tasks/08-ffb/08.6-impacts.md | tasks/08-ffb | Task | Record | fits |
| docs/tasks/08-ffb/08.7-slip-effects.md | tasks/08-ffb | Task | Record | fits |
| docs/tasks/08-ffb/08.8-engine-drivetrain.md | tasks/08-ffb | Task | Record | fits |
| docs/tasks/08-ffb/08.9-output-shaping.md | tasks/08-ffb | Task | Record | fits |
| docs/tasks/08-ffb/index.md | tasks/08-ffb | (none) | Record | fits |
| docs/tasks/09-manual-gearbox.md | tasks | Task | Record | fits |
| docs/tasks/10-wheel-physics.md | tasks | Task | Record | fits |
| docs/tasks/11-hud-widgets.md | tasks | Task | Record | fits |
| docs/tasks/index.md | tasks | (none) | Record | fits |
| docs/using/hardware/g923.md | using/hardware | Hardware Reference | Reference | fits |
| docs/using/hardware/handbrake.md | using/hardware | Hardware Reference | How-to + Reference | mixed |
| docs/using/hardware/index.md | using/hardware | (none) | Record | fits |
| docs/using/hardware/wheels.md | using/hardware | Hardware Reference | How-to + Reference | mixed |
| docs/using/index.md | using | (none) | Record | fits |
| docs/using/input-mappings.md | using | Architecture | Explanation + Reference | misfiled |
| docs/using/settings.md | using | Reference | Reference + How-to | misfiled |
| docs/using/vr-compatibility.md | using | Architecture | Explanation | misfiled |

# Findings

**Quadrant counts.** Tutorial 0, How-to 0 whole (5 pages carry a How-to half), Reference 10 whole (6 more as a half), Explanation 3 whole (3 more as a half), Record 40, mixed 7. Verdict split: 50 fits, 5 mixed, 5 misfiled. The two empty quadrants are Tutorial and How-to: no page's whole purpose is teaching from nothing or solving a problem step by step.

**Type drift.** Five pages carry an OKF `type:` that disagrees with what they are for. [Input mappings](../../using/input-mappings.md) and [VR compatibility](../../using/vr-compatibility.md) are typed `Architecture` but read as player-facing material: the first is a table of what each G923 button does, the second explains how Dryverpunk coexists with CyberpunkVR Port. [In-game checks](../../contributing/in-game-checks.md) is a `Checklist` of pending verifications — a record of work outstanding, not a recipe to follow. [Direct wheel comparison](../../references/direct-wheel-comparison.md) is a comparison record sitting in `references/`, whose reader is looking up outside projects and game data.

**Folders that split quadrants.** `design/` holds both Explanation pages ([Architecture](../../design/architecture.md), [Safety rules](../../design/ffb/safety.md)) and Record pages ([Overview](../../design/overview.md), [Risks](../../design/risks.md)); `internals/` holds Reference ([Memory layout](../../internals/memory-layout.md)) and How-to+Explanation ([Memory scan](../../internals/memory-scan.md)). The quadrants cut across folders, so a folder-first tree cannot be quadrant-first.

**One goal spans several quadrants.** A player who wants to drive with force feedback must read [Settings](../../using/settings.md) (Reference), the kill-switch and gain rules in [Safety rules](../../design/ffb/safety.md) (Explanation), and hardware quirks in [G923](../../using/hardware/g923.md) (Reference) — nothing walks them through a first drive. A contributor who wants to change code must read [Development](../../contributing/development.md) (Reference+How-to mixed) and the conventions, with no tutorial between them.

# Gaps

The empty quadrants need pages. Six candidates were evaluated against the pages that already hold the facts; each outline below cites its sources. Titles are fixed here; outlines are proposals.

- **`using/first-drive.md` — Tutorial.** Install the zip and copy `red4ext/`, ` CET/` and `r6/` into the game folder (from [README](https://github.com/adam-szalai/dryverpunk#installation) and [Development](../../contributing/development.md)); enable the Cyberpunk Engine Tweaks overlay; open Mod Settings → Dryverpunk and check the wheel is detected ([G923](../../using/hardware/g923.md)); drive a car and feel the force feedback; what to check when it feels wrong (gain, input mode, safety rules in [Safety rules](../../design/ffb/safety.md)).
- **`contributing/first-change.md` — Tutorial.** Clone the repo, install prerequisites (Rust, `uv`, `task`, Java 25) from [Development](../../contributing/development.md#prerequisites); run `task check`; make a small change and open a PR following the conventions in [Wiki conventions](../../contributing/wiki-conventions.md).
- **`using/no-force-feedback.md` — How-to.** The wheel turns but there is no force: check the game is focused and not paused ([Safety rules](../../design/ffb/safety.md#rules)); check `ffb.master_gain` and per-effect gains in [Settings](../../using/settings.md); check the kill-switch hotkey state; check the watchdog (no vehicle update for more than 100 ms zeroes force).
- **`using/wheel-button-wrong-action.md` — How-to.** Change what a wheel button does: read [Input mappings](../../using/input-mappings.md) for the pad-button path, then the Keys group in [Settings](../../using/settings.md); remap in Mod Settings; note which actions have no pad button.
- **`using/record-a-drive.md` — How-to.** Capture and decode a drive: turn on `debug.enabled`, press F6 to record, then `task telemetry:decode` on the `.drvp` file ([Settings](../../using/settings.md), [Memory scan](../../internals/memory-scan.md)).
- **`internals/find-a-new-offset.md` — How-to.** Find an offset for a game value: record memory around the car with F6, rank candidates with `task memscan -- --ref <value>`, hold a write on the best candidate ([Memory scan](../../internals/memory-scan.md), [Memory layout](../../internals/memory-layout.md)).

Build order: `using/first-drive.md` first, then `using/no-force-feedback.md`; the other four wait for a page of their own. Creating them is out of scope for this change.

# Proposal

## Layout

Keep the reader-first folders. The quadrant counts show the quadrants cut across `design/`, `internals/` and `references/`: Explanation pages sit next to Record pages in `design/`, Reference next to How-to in `internals/`. A quadrant-first tree would split related machinery (the FFB model's Explanation and its Reference tables), break every relative link, the site nav built from these folders ([Wiki conventions](../../contributing/wiki-conventions.md#layout)), the GitHub Pages tree, and the OKF bundle layout. The reader-first grouping answers "who is this for", which is a better top-level question than "what kind of document is this".

## Recording the quadrant

Add an OKF extension key to each page's frontmatter: `diataxis: tutorial | how-to | reference | explanation | record`. Extension keys are allowed ([Wiki conventions](../../contributing/wiki-conventions.md#format)). The retrofit set is the 47 typed pages; directory indexes and `log.md` get no key. Not applied in this change — the proposal names the key spelling so a later change can add it mechanically.

## Conventions

Once accepted, [Wiki conventions](../../contributing/wiki-conventions.md) gains:

- a `Tutorial` and a `How-to` row in its type list (currently 12 types, neither present);
- the `diataxis` key documented among the extension keys;
- one sentence on where a how-to page lives when it belongs to no single folder — the answer this audit proposes: in the folder of its reader (`using/`, `internals/`, `contributing/`), with the `diataxis: how-to` key marking it.

# Skill trial

- **Steps applied as written:** step 2's outline-then-approval gate (this page was paused for approval before writing); step 1's four clarify questions were answered by the caller instead — the repo already fixes audience, scope and layout, so the skill's "ask the user" step had nothing left to ask.
- **Conflicts with the repo:** no OKF frontmatter in the skill's output shape; no index/log upkeep (the wiki requires `index.md` bullets and a `log.md` entry per change); no `type:` vocabulary; its "DO NOT copy content from other markdown files" rule fights a wiki that cross-references itself; British-English prose against the repo's American-English rule; and silence on record-type pages, which are 40 of 60 here.
- **What it contributed:** the forced one-quadrant-per-page question (the wiki never asked whether a page serves one reader goal), the `mixed` category (7 pages serve two quadrants whole), and the fifth-bucket finding (Record pages are outside Diátaxis, which reframes the audit's scope).
- **Keep or drop:** keep in `.claude/skills/` only if the owner answers the license question — the upstream repo has no LICENSE file at `0115f49`, so all rights reserved by default; the file is credited in [Credits](../../references/credits.md) and marked as needing the owner's OK before it reaches `main`. The missing conventions (frontmatter, indexes, log) should be filed as our own `docs` skill later rather than editing upstream text.
- **Cost:** this audit took one classification pass over 60 pages with a fixed rubric; the earlier audits ([2026-11-30](2026-11-30-docs-audit.md), [2026-12-02](2026-12-02-docs-audit.md)) checked claims against code, a different job — the skill's framework did not replace that method, only added the quadrant lens.

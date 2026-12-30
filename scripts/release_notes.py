# /// script
# requires-python = ">=3.11"
# dependencies = ["pyyaml>=6"]
# ///
"""Build a release's title, GitHub release page and Nexus Mods changelog.

    uv run scripts/release_notes.py --tag v0.5.1-alpha.0 [--asset dryverpunk-v0.5.1-alpha.0.zip]
        [--title-out F --body-out F --nexus-out F]

Without the output options it prints the title and the page, as a preview; a tag that doesn't
exist yet previews HEAD against the latest v* tag.

The page has: a banner for prereleases; a facts table (version, channel, date, game, wheels,
requirements, download size and SHA-256 with `--asset`, commit); the version's CHANGELOG.md
section as highlights, with a caution box listing anything marked **Breaking:** (or a `!`
commit); the commits since the previous v* tag grouped by Conventional Commit type, with PR
links; the issues those PRs closed (`gh`, skipped without it); install steps; and links.

Sources: the title's subtitle and the highlights from the `## v<version> — <subtitle> (date)`
section of CHANGELOG.md (else an annotated tag's message, else the first commit); the game
version and requirements from nexus/metadata.yaml; the tested and unverified wheels from the
`name` and `verified` fields in crates/core/src/profile/*.rs.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import shutil
import subprocess
import sys
from datetime import UTC, datetime
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parent.parent
DOCS_URL = "https://adam-huganir.github.io/dryverpunk/"
NEXUS_URL = "https://www.nexusmods.com/cyberpunk2077/mods/40225"

# Conventional Commit types, grouped for the page, in order.
GROUPS = [
    ("Features", ("feat",)),
    ("Fixes", ("fix",)),
    ("Performance", ("perf",)),
    ("Refactoring", ("refactor",)),
    ("Docs", ("docs",)),
    ("Tooling", ("ci", "build", "chore", "test", "style")),
]
COMMIT = re.compile(r"^(?P<type>\w+)(?:\((?P<scope>[^)]+)\))?(?P<bang>!)?:\s*(?P<text>.+?)(?:\s*\(#(?P<pr>\d+)\))?$")


def git(*args: str) -> str:
    result = subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True, encoding="utf-8", check=False)
    return result.stdout.strip() if result.returncode == 0 else ""


def gh_json(*args: str) -> object | None:
    if not shutil.which("gh"):
        return None
    result = subprocess.run(["gh", *args], cwd=ROOT, capture_output=True, text=True, encoding="utf-8", check=False)
    if result.returncode != 0 or not result.stdout.strip():
        return None
    return json.loads(result.stdout)


def tag_range(tag: str) -> tuple[str, str | None]:
    """The range end (the tag, or HEAD for a preview) and the previous v* tag."""
    if git("rev-parse", "--verify", "--quiet", f"refs/tags/{tag}"):
        return tag, git("describe", "--tags", "--abbrev=0", "--match", "v*", f"{tag}^") or None
    previous = git("describe", "--tags", "--abbrev=0", "--match", "v*", "HEAD")
    return "HEAD", previous if previous and previous != tag else None


def changelog_section(version: str) -> tuple[str | None, str | None]:
    """The subtitle and body of CHANGELOG.md's `## v<version>` section."""
    path = ROOT / "CHANGELOG.md"
    if not path.exists():
        return None, None
    text = path.read_text(encoding="utf-8")
    heading = re.search(rf"^##\s+\[?v?{re.escape(version)}\]?(?:\s*[—–:-]\s*(.+?))?\s*$", text, re.MULTILINE)
    if not heading:
        return None, None
    subtitle = re.sub(r"\s*\(\d{4}-\d{2}-\d{2}\)\s*$", "", heading.group(1) or "").strip() or None
    rest = text[heading.end() :]
    end = re.search(r"^##\s", rest, re.MULTILINE)
    body = rest[: end.start() if end else len(rest)].strip()
    return subtitle, body or None


def tag_message(tag: str) -> tuple[str | None, str | None]:
    if git("cat-file", "-t", f"refs/tags/{tag}") != "tag":
        return None, None
    subject = git("tag", "-l", "--format=%(contents:subject)", tag)
    body = git("tag", "-l", "--format=%(contents:body)", tag)
    version = tag.removeprefix("v")
    return (subject if subject not in ("", tag, version) else None), (body or None)


def commits(end: str, previous: str | None) -> list[dict]:
    """The commits since the previous tag, without the version bumps (`chore(release): ...`),
    which are the release itself."""
    log = git("log", "--first-parent", "--format=%H%x09%s", f"{previous}..{end}" if previous else end)
    out = []
    for line in log.splitlines():
        sha, _, subject = line.partition("\t")
        match = COMMIT.match(subject)
        if match and match["type"].lower() == "chore" and match["scope"] == "release":
            continue
        trailing_pr = re.search(r"\(#(\d+)\)\s*$", subject)
        out.append(
            {
                "sha": sha,
                "subject": subject,
                "type": match["type"].lower() if match else None,
                "scope": match["scope"] if match else None,
                "breaking": bool(match and match["bang"]),
                "text": match["text"] if match else re.sub(r"\s*\(#\d+\)\s*$", "", subject),
                "pr": trailing_pr.group(1) if trailing_pr else None,
            }
        )
    return out


def wheels() -> tuple[list[str], list[str]]:
    """Profile names by `verified`, leaving out the fallbacks for unknown devices."""
    tested, unverified = [], []
    for path in sorted((ROOT / "crates/core/src/profile").glob("*.rs")):
        text = path.read_text(encoding="utf-8")
        for name, verified in re.findall(r'name: "([^"]+)",(?:(?!\bname:).)*?verified: (true|false)', text, re.DOTALL):
            if "generic" in name.lower() or "values)" in name:
                continue
            (tested if verified == "true" else unverified).append(name)
    return tested, unverified


def metadata() -> dict:
    return yaml.safe_load((ROOT / "nexus/metadata.yaml").read_text(encoding="utf-8")) or {}


def channel(version: str) -> str:
    pre = version.partition("-")[2]
    return re.match(r"[A-Za-z]+", pre).group(0) if pre and re.match(r"[A-Za-z]+", pre) else "stable"


def breaking_notes(body: str | None, log: list[dict]) -> list[str]:
    notes = []
    for line in (body or "").splitlines():
        found = re.search(r"\*\*Breaking:?\*\*:?\s*(.+)", line)
        if found:
            notes.append(found.group(1).strip())
    notes += [c["subject"] for c in log if c["breaking"] and not body]
    return notes


def commit_line(c: dict, repo: str) -> str:
    scope = f"**{c['scope']}:** " if c["scope"] else ""
    pr = f" ([#{c['pr']}](https://github.com/{repo}/pull/{c['pr']}))" if c["pr"] else ""
    return f"- {scope}{c['text']}{pr} [`{c['sha'][:7]}`](https://github.com/{repo}/commit/{c['sha']})"


def grouped_commits(log: list[dict], repo: str) -> list[str]:
    lines = []
    known = {t for _, types in GROUPS for t in types}
    for title, types in [*GROUPS, ("Other", ())]:
        group = [c for c in log if (c["type"] in types if types else c["type"] not in known)]
        if group:
            lines += [f"### {title}", "", *(commit_line(c, repo) for c in group), ""]
    return lines


def closed_issues(log: list[dict], repo: str) -> list[str]:
    seen: dict[int, str] = {}
    for c in log:
        if not c["pr"]:
            continue
        pr = gh_json("pr", "view", c["pr"], "--repo", repo, "--json", "closingIssuesReferences")
        for ref in (pr or {}).get("closingIssuesReferences", []):
            number = ref.get("number")
            if number and number not in seen:
                issue = gh_json("issue", "view", str(number), "--repo", repo, "--json", "title") or {}
                seen[number] = issue.get("title", "")
    return [f"- [#{n}](https://github.com/{repo}/issues/{n}) {title}".rstrip() for n, title in sorted(seen.items())]


def human_size(size: int) -> str:
    return f"{size / 1024:.0f} KB" if size < 1024 * 1024 else f"{size / 1024 / 1024:.1f} MB"


def build(tag: str, repo: str, asset: Path | None) -> tuple[str, str, str]:
    version = tag.removeprefix("v")
    end, previous = tag_range(tag)
    log = commits(end, previous)
    subtitle, highlights = changelog_section(version)
    tag_subject, tag_body = tag_message(tag)
    if not highlights:
        highlights = tag_body
    if not subtitle:
        subtitle = tag_subject
    if not subtitle and log:
        pick = next((c for c in log if not re.match(r"^(Version|Bump|Release)\b", c["subject"])), log[0])
        subtitle = pick["text"] if len(pick["text"]) <= 72 else pick["text"][:69].rstrip() + "..."
    title = f"Dryverpunk {tag} — {subtitle}" if subtitle else f"Dryverpunk {tag}"

    meta = metadata()
    off_site = meta.get("requirements", {}).get("off_site", [])
    game = next((r["name"] for r in off_site if r.get("name", "").startswith("Cyberpunk 2077")), "Cyberpunk 2077")
    required = meta.get("requirements", {}).get("nexus_mods", [])
    tested, unverified = wheels()
    stage = channel(version)
    sha = git("rev-parse", end)
    date = git("log", "-1", "--format=%cs", end) or datetime.now(UTC).date().isoformat()

    page: list[str] = []
    if stage != "stable":
        page += [
            "> [!WARNING]",
            (
                f"> **Early {stage} release.** Driving only (combat isn't addressed). Built and tested on "
                f"{', '.join(tested) or 'one wheel'}; released for bug reports, feature requests and wheel "
                "compatibility feedback."
            ),
            "",
        ]

    def req(r: dict) -> str:
        link = r.get("github_url") or (
            f"https://www.nexusmods.com/cyberpunk2077/mods/{r['nexus_mod_id']}" if r.get("nexus_mod_id") else None
        )
        name = f"[{r['name']}]({link})" if link else r["name"]
        return name if r.get("required", True) else f"{name} (recommended)"

    rows = [
        ("Version", f"`{version}` ({stage})"),
        ("Released", date),
        ("Game", game),
        ("Tested wheels", ", ".join(tested) or "none"),
        ("Unverified profiles", ", ".join(unverified) or "none"),
        ("Requires", ", ".join(req(r) for r in required)),
    ]
    if asset and asset.exists():
        data = asset.read_bytes()
        rows += [
            ("Download", f"`{asset.name}` ({human_size(len(data))})"),
            ("SHA-256", f"`{hashlib.sha256(data).hexdigest()}`"),
        ]
    if sha:
        rows.append(("Commit", f"[`{sha[:7]}`](https://github.com/{repo}/commit/{sha})"))
    page += ["| | |", "| --- | --- |", *(f"| **{k}** | {v} |" for k, v in rows), ""]

    breaking = breaking_notes(highlights, log)
    if breaking:
        page += ["> [!CAUTION]", "> **Breaking changes**", ">", *(f"> - {b}" for b in breaking), ""]
    if highlights:
        page += ["## Highlights", "", re.sub(r"(?m)^### ", "#### ", highlights), ""]
    if log:
        since = f" since {previous}" if previous else ""
        page += [f"## What changed{since}", "", *grouped_commits(log, repo)]
    issues = closed_issues(log, repo)
    if issues:
        page += ["## Issues closed", "", *issues, ""]
    page += [
        "## Install",
        "",
        (
            f"Extract `dryverpunk-{tag}.zip` into your Cyberpunk 2077 folder (the one with `bin` and `r6`). "
            f"`dryverpunk_plugin-{tag}.pdb` holds optional debug symbols for crash reports. "
            f"Needs {', '.join(req(r) for r in required)}."
        ),
        "",
    ]
    links = []
    if previous:
        links.append(f"[Full changelog](https://github.com/{repo}/compare/{previous}...{tag})")
    links += [
        f"[Docs]({DOCS_URL})",
        f"[Nexus Mods]({NEXUS_URL})",
        f"[Report a bug](https://github.com/{repo}/issues/new?template=bug.yaml)",
    ]
    page.append(" · ".join(links))
    body = "\n".join(page).rstrip() + "\n"

    nexus = []
    if highlights:
        nexus.append(highlights)
    elif log:
        nexus.append("\n".join(f"- {c['subject']}" for c in log))
    if previous:
        nexus.append(f"Full changelog: https://github.com/{repo}/compare/{previous}...{tag}")
    return title, body, "\n\n".join(nexus) + "\n"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--tag", required=True)
    parser.add_argument("--repo", default="adam-huganir/dryverpunk")
    parser.add_argument("--asset", type=Path, help="the release zip, for its size and SHA-256")
    parser.add_argument("--title-out", type=Path)
    parser.add_argument("--body-out", type=Path)
    parser.add_argument("--nexus-out", type=Path)
    args = parser.parse_args()

    title, body, nexus = build(args.tag, args.repo, args.asset)
    for path, text in ((args.title_out, title), (args.body_out, body), (args.nexus_out, nexus)):
        if path:
            path.write_text(text, encoding="utf-8")
    if not (args.title_out or args.body_out or args.nexus_out):
        sys.stdout.reconfigure(encoding="utf-8")
        print(f"TITLE: {title}\n\n{body}")
    return 0


if __name__ == "__main__":
    sys.exit(main())

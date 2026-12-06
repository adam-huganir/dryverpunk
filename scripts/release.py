# /// script
# requires-python = ">=3.11"
# dependencies = ["pyyaml>=6"]
# ///
"""Check that main is ready to release the version in Cargo.toml, and optionally tag it.

The version bump, the CHANGELOG.md section and the Nexus file description are written by hand in
a normal PR. Merging it releases: .github/workflows/release.yaml runs these checks on main
(`--skip-ci`), then tags, builds and publishes to GitHub and Nexus Mods. Run by hand, this
reports whether main is ready, and with --push creates and pushes the tag v<version> itself,
which runs the same workflow: a fallback, for example to retry a release that failed.

    uv run scripts/release.py [--push] [--watch] [--skip-ci]

Checks (any failure stops it; nothing is tagged):
- on main, no local changes, and HEAD is origin/main;
- the tag v<version> doesn't exist locally or on origin, and the version is newer than the
  latest v* tag;
- the version is the same everywhere it's written by hand (Cargo.lock, README, nexus/metadata.yaml,
  the bug form, docs/using/reporting-a-bug.md);
- CHANGELOG.md has a dated `## v<version> — <subtitle> (YYYY-MM-DD)` section, and no Unreleased
  section with entries (they wouldn't reach the release notes);
- nexus/file-descriptions.yaml has a usable entry for the version (the workflow needs it);
- CI passed on HEAD (`gh`; --skip-ci skips this).

`--pr-check BASE` is CI's check on pull requests instead: if the branch changes anything that
ships (`RELEASE_PATHS`) since BASE, the version in Cargo.toml must not be tagged yet, and the
release checks that don't need main (versions, CHANGELOG.md, Nexus description) must pass,
since merging releases it.
"""

from __future__ import annotations

import argparse
import json
import re
import shutil
import subprocess
import sys
import time
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))

import yaml
from nexus_file_description import description

SEMVER = re.compile(r"^(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z.-]+))?$")

# Paths whose changes reach the release zip: the plugin DLL's sources and build inputs, the CET
# mod and the redscript. A change under any of them needs a version that isn't released yet.
RELEASE_PATHS = ("src/", "plugin/", "cet/", "redscript/", "Cargo.toml", "Cargo.lock", "rust-toolchain.toml")


def run(*args: str, check: bool = True) -> str:
    result = subprocess.run(args, cwd=ROOT, capture_output=True, text=True, encoding="utf-8", check=False)
    if check and result.returncode != 0:
        raise RuntimeError(f"{' '.join(args)} failed: {result.stderr.strip() or result.stdout.strip()}")
    return result.stdout.strip()


def semver_key(version: str) -> tuple:
    """Sort key following SemVer precedence: a release sorts after its prereleases, and
    prerelease identifiers compare numerically when numeric."""
    match = SEMVER.match(version)
    if not match:
        raise ValueError(f"{version!r} isn't a SemVer version")
    major, minor, patch, pre = match.groups()
    core = (int(major), int(minor), int(patch))
    if pre is None:
        return (*core, 1, ())
    ids = tuple((0, int(p), "") if p.isdigit() else (1, 0, p) for p in pre.split("."))
    return (*core, 0, ids)


def crate_version() -> str:
    cargo = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))
    return cargo["workspace"]["package"]["version"]


class Checks:
    def __init__(self) -> None:
        self.failures: list[str] = []

    def ok(self, text: str) -> None:
        print(f"  ok    {text}")

    def fail(self, text: str) -> None:
        print(f"  FAIL  {text}")
        self.failures.append(text)

    def expect(self, condition: bool, good: str, bad: str) -> None:
        if condition:
            self.ok(good)
        else:
            self.fail(bad)


def check_git(c: Checks) -> str:
    run("git", "fetch", "--quiet", "--tags", "origin")
    branch = run("git", "branch", "--show-current")
    c.expect(branch == "main", "on main", f"on {branch or 'a detached HEAD'}, not main")
    dirty = run("git", "status", "--porcelain")
    c.expect(not dirty, "no local changes", "local changes (commit or stash them):\n" + dirty)
    head = run("git", "rev-parse", "HEAD")
    remote = run("git", "rev-parse", "origin/main")
    c.expect(head == remote, f"HEAD is origin/main ({head[:7]})", f"HEAD {head[:7]} isn't origin/main {remote[:7]}")
    return head


def check_tag(c: Checks, version: str) -> None:
    tag = f"v{version}"
    local = run("git", "tag", "--list", tag)
    remote = run("git", "ls-remote", "--tags", "origin", f"refs/tags/{tag}")
    if local or remote:
        c.fail(f"{tag} already exists (bump the version)")
        return
    c.ok(f"{tag} isn't tagged yet")
    tags = [t[1:] for t in run("git", "tag", "--list", "v*").split() if SEMVER.match(t[1:])]
    if tags:
        latest = max(tags, key=semver_key)
        c.expect(
            semver_key(version) > semver_key(latest),
            f"{version} is newer than the latest tag v{latest}",
            f"{version} isn't newer than the latest tag v{latest}",
        )


def check_hand_bumps(c: Checks, version: str) -> None:
    lock = (ROOT / "Cargo.lock").read_text(encoding="utf-8")
    ours = re.findall(r'name = "(dryverpunk[^"]*)"\nversion = "([^"]+)"', lock)
    stale = [f"{name} {v}" for name, v in ours if v != version]
    c.expect(bool(ours) and not stale, "Cargo.lock", f"Cargo.lock has {', '.join(stale) or 'no dryverpunk crates'}")

    metadata = yaml.safe_load((ROOT / "nexus/metadata.yaml").read_text(encoding="utf-8")) or {}
    found = str(metadata.get("mod", {}).get("version", ""))
    c.expect(found == version, "nexus/metadata.yaml", f"nexus/metadata.yaml says {found or 'nothing'}")

    for path, pattern in [
        ("README.md", rf"\(`{re.escape(version)}`\)"),
        (".github/ISSUE_TEMPLATE/bug.yaml", rf"placeholder: {re.escape(version)}\b"),
        ("docs/using/reporting-a-bug.md", rf"for example `{re.escape(version)}"),
    ]:
        text = (ROOT / path).read_text(encoding="utf-8")
        c.expect(bool(re.search(pattern, text)), path, f"{path} doesn't show {version}")


def check_changelog(c: Checks, version: str) -> None:
    text = (ROOT / "CHANGELOG.md").read_text(encoding="utf-8")
    heading = re.search(rf"^## v{re.escape(version)}\b(.*)$", text, re.MULTILINE)
    if not heading:
        c.fail(f"CHANGELOG.md has no `## v{version} — <subtitle> (YYYY-MM-DD)` section")
    else:
        c.expect(
            bool(re.search(r"\(\d{4}-\d{2}-\d{2}\)\s*$", heading.group(1))),
            f"CHANGELOG.md section v{version}",
            f"CHANGELOG.md's v{version} heading has no (YYYY-MM-DD) date",
        )
    unreleased = re.search(r"^## Unreleased\s*\n(.*?)(?=^## |\Z)", text, re.MULTILINE | re.DOTALL)
    c.expect(
        not (unreleased and unreleased.group(1).strip()),
        "no pending Unreleased entries",
        "CHANGELOG.md's Unreleased section has entries: move them into the version's section",
    )


def check_nexus_description(c: Checks, version: str) -> None:
    entries = yaml.safe_load((ROOT / "nexus/file-descriptions.yaml").read_text(encoding="utf-8"))
    try:
        text = description(entries, version)
        c.ok(f"Nexus file description ({len(text)} characters)")
    except (TypeError, ValueError) as error:
        c.fail(f"nexus/file-descriptions.yaml: {error}")


def check_ci(c: Checks, head: str) -> None:
    if not shutil.which("gh"):
        c.fail("gh isn't installed, so CI can't be checked (or pass --skip-ci)")
        return
    runs = json.loads(
        run("gh", "run", "list", "--commit", head, "--workflow", "ci.yaml", "--json", "status,conclusion,url") or "[]"
    )
    if not runs:
        c.fail(f"no CI run for {head[:7]} yet")
        return
    latest = runs[0]
    c.expect(
        latest["status"] == "completed" and latest["conclusion"] == "success",
        "CI passed on HEAD",
        f"CI on HEAD is {latest['status']}/{latest['conclusion'] or '-'}: {latest['url']}",
    )


def pr_check(base: str) -> int:
    """CI on a pull request: if it changes anything that ships (`RELEASE_PATHS`), the version in
    Cargo.toml must not be released yet, so merging can't leave shipped changes under an old
    version, and the release must be ready, since merging releases it."""
    version = crate_version()
    tag = f"v{version}"
    changed = run("git", "diff", "--name-only", f"{base}...HEAD").splitlines()
    shipped = [path for path in changed if path.startswith(RELEASE_PATHS)]
    if not shipped:
        print(f"No release files changed against {base}; the version ({version}) isn't checked.")
        return 0
    print(f"Release files changed against {base}:")
    for path in shipped[:20]:
        print(f"  {path}")
    if len(shipped) > 20:
        print(f"  ... and {len(shipped) - 20} more")
    if run("git", "ls-remote", "--tags", "origin", f"refs/tags/{tag}"):
        print(
            f"\n{tag} is already released, so these changes need a new version. Bump "
            "[workspace.package] version in Cargo.toml and the other places it's written "
            "(docs/contributing/development.md#ci-and-releases)."
        )
        return 1
    print(f"\n{tag} isn't released yet. Merging releases it, so checking it's ready:")
    c = Checks()
    check_hand_bumps(c, version)
    check_changelog(c, version)
    check_nexus_description(c, version)
    if c.failures:
        print(f"\nNot ready to release: {len(c.failures)} check(s) failed.")
        return 1
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--push", action="store_true", help="create and push the tag (else only check)")
    parser.add_argument("--watch", action="store_true", help="with --push, follow the release run")
    parser.add_argument("--skip-ci", action="store_true", help="don't require a passing CI run on HEAD")
    parser.add_argument(
        "--pr-check",
        metavar="BASE",
        help="only check that, if release files changed since BASE, the version isn't released yet (CI)",
    )
    args = parser.parse_args()
    if args.pr_check:
        return pr_check(args.pr_check)

    version = crate_version()
    tag = f"v{version}"
    print(f"Release {tag}")
    c = Checks()
    try:
        semver_key(version)
        head = check_git(c)
        check_tag(c, version)
        check_hand_bumps(c, version)
        check_changelog(c, version)
        check_nexus_description(c, version)
        if not args.skip_ci:
            check_ci(c, head)
    except (RuntimeError, ValueError, OSError) as error:
        c.fail(str(error))

    if c.failures:
        print(f"\nNot ready: {len(c.failures)} check(s) failed. Nothing was tagged.")
        return 1
    if not args.push:
        print(f"\nReady. Run `task release -- --push` to tag {tag} at {head[:7]} and start the release.")
        return 0

    run("git", "tag", tag, head)
    try:
        run("git", "push", "origin", f"refs/tags/{tag}")
    except RuntimeError:
        run("git", "tag", "--delete", tag, check=False)
        raise
    print(f"\nPushed {tag}; the Release workflow is starting (`gh run list --workflow release.yaml`).")
    if args.watch:
        for _ in range(30):
            ids = run(
                "gh",
                "run",
                "list",
                "--workflow",
                "release.yaml",
                "--branch",
                tag,
                "--json",
                "databaseId",
                "-q",
                ".[0].databaseId",
            )
            if ids:
                return subprocess.run(["gh", "run", "watch", ids, "--exit-status"], cwd=ROOT, check=False).returncode
            time.sleep(5)
        print("the release run didn't show up within 150 s; check the Actions tab")
    return 0


if __name__ == "__main__":
    sys.exit(main())

# /// script
# requires-python = ">=3.11"
# dependencies = ["pyyaml>=6"]
# ///
"""Update the Nexus Mods page's summary and description from nexus/ through the v3 API.

The summary is `mod.summary` in nexus/metadata.yaml and the description is
nexus/description.bbcode. They go to `PATCH /mods/{id}` (`editMod`, experimental), which
changes only these two fields; the rest of nexus/metadata.yaml (requirements, permissions,
category) still has to be set on the site. `{id}` is `nexus.mod_uid` from metadata.yaml.

It reads the live page (no key needed) and prints how the description differs, and the
summary it would send (the API doesn't return the summary). Without --apply, nothing is sent.
With --apply it then sends both, with the key in NEXUSMODS_API_KEY (from
https://www.nexusmods.com/settings/api-keys; the key's user must be on the mod's team).

The API can't set the Permissions and credits text, so nexus/credits.bbcode stays a paste on
the site. The script reminds you when it changed since the last `v*` release tag (a warning
annotation on GitHub Actions); it never fails over it.

    uv run scripts/nexus_mod_page.py            # preview
    uv run scripts/nexus_mod_page.py --apply    # update the page
"""

import argparse
import difflib
import html
import json
import os
import re
import subprocess
import sys
import urllib.error
import urllib.request
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parent.parent
NEXUS = ROOT / "nexus"
API = "https://api.nexusmods.com/v3"
USER_AGENT = "dryverpunk-nexus-scripts"
# The API allows 350; nexus/metadata.yaml notes the site's 250, so a summary that passes here
# fits both.
SUMMARY_MAX = 250


def summary(metadata: dict) -> str:
    """`mod.summary` with whitespace runs collapsed, as the API stores it."""
    text = " ".join(str(metadata.get("mod", {}).get("summary") or "").split())
    if not text:
        raise ValueError("mod.summary is empty")
    if len(text) > SUMMARY_MAX:
        raise ValueError(f"mod.summary is {len(text)} characters; Nexus allows {SUMMARY_MAX}")
    return text


def description(path: Path) -> str:
    text = path.read_text(encoding="utf-8").strip()
    if not text:
        raise ValueError(f"{path} is empty")
    return text


def comparable(text: str) -> list[str]:
    """BBCode lines in a form where the local file and the stored page compare equal: the site
    stores the text with `<br />` after each line break, HTML entities, list items closed with
    `[/*]`, blank lines dropped and the line after `[/list]` joined to it."""
    text = html.unescape(text.replace("\r\n", "\n").replace("<br />", "")).replace("[/*]", "")
    text = re.sub(r"\[/list\]\s*", "[/list]\n", text)
    return [line.rstrip() for line in text.split("\n") if line.strip()]


def git(*args: str) -> str | None:
    """`git` output, or None if git fails (not a checkout, no git)."""
    try:
        run = subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True, check=False)
    except OSError:
        return None
    return run.stdout.strip() if run.returncode == 0 else None


def last_release_tag() -> str | None:
    """The newest `v*` tag before HEAD (not HEAD's own tag, so a release compares with the one
    before it)."""
    tags = git("tag", "--list", "v*", "--merged", "HEAD", "--no-contains", "HEAD", "--sort=-v:refname")
    return tags.splitlines()[0] if tags else None


def remind_about_credits(path: Path) -> None:
    """Warn when the credits file changed since the last release: the API can't set the
    Permissions and credits text, so it has to be pasted on the site."""
    tag = last_release_tag()
    if tag is None:
        print(f"\ncredits: no earlier release tag to compare {path.name} with")
        return
    relative = path.resolve().relative_to(ROOT).as_posix()
    # Exit 1 = differs; the working tree, so an uncommitted edit counts too.
    changed = subprocess.run(["git", "diff", "--quiet", tag, "--", relative], cwd=ROOT, check=False).returncode
    if changed == 0:
        print(f"\ncredits: {path.name} unchanged since {tag}")
        return
    message = (
        f"{relative} changed since {tag}. The API can't set it: paste it on the mod page under "
        "Edit -> Permissions and credits -> Credits (BBCode)."
    )
    if os.environ.get("GITHUB_ACTIONS") == "true":
        print(f"::warning file={relative}::{message}")
    else:
        print(f"\ncredits: {message}")


def request(method: str, url: str, key: str | None = None, body: dict | None = None) -> dict | None:
    headers = {"User-Agent": USER_AGENT, "Accept": "application/json"}
    if key:
        headers["apikey"] = key
    data = None
    if body is not None:
        headers["Content-Type"] = "application/json"
        data = json.dumps(body).encode()
    req = urllib.request.Request(url, data=data, headers=headers, method=method)
    try:
        with urllib.request.urlopen(req, timeout=30) as response:
            raw = response.read()
    except urllib.error.HTTPError as e:
        detail = e.read().decode(errors="replace")
        try:
            problem = json.loads(detail)
            detail = problem.get("detail") or problem.get("title") or detail
            errors = problem.get("errors")
            if errors:
                detail = f"{detail} {json.dumps(errors)}"
        except ValueError:
            pass
        raise SystemExit(f"{method} {url} failed: {e.code} {e.reason}: {detail}") from None
    return json.loads(raw) if raw else None


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--apply", action="store_true", help="send the update (needs NEXUSMODS_API_KEY)")
    parser.add_argument("--metadata", type=Path, default=NEXUS / "metadata.yaml")
    parser.add_argument("--description", type=Path, default=NEXUS / "description.bbcode")
    parser.add_argument("--credits", type=Path, default=NEXUS / "credits.bbcode")
    args = parser.parse_args()
    # The diff has text outside a Windows console's code page (−, ·).
    sys.stdout.reconfigure(encoding="utf-8")

    metadata = yaml.safe_load(args.metadata.read_text(encoding="utf-8"))
    mod_uid = str(metadata.get("nexus", {}).get("mod_uid") or "")
    if not mod_uid:
        print(f"{args.metadata}: nexus.mod_uid is missing", file=sys.stderr)
        return 1
    try:
        new = {"summary": summary(metadata), "description": description(args.description)}
    except ValueError as e:
        print(e, file=sys.stderr)
        return 1
    url = f"{API}/mods/{mod_uid}"
    key = os.environ.get("NEXUSMODS_API_KEY")
    if args.apply and not key:
        print("set NEXUSMODS_API_KEY to update the page", file=sys.stderr)
        return 1

    live = request("GET", url)["data"]
    print(f"{live['name']} ({url})\n")
    diff = list(
        difflib.unified_diff(
            comparable(live["description"]),
            comparable(new["description"]),
            "live description",
            str(args.description),
            lineterm="",
        )
    )
    print("\n".join(diff) if diff else "description: no change")
    print(f"\nsummary to send ({len(new['summary'])} characters):\n{new['summary']}")
    remind_about_credits(args.credits)

    if not args.apply:
        print("\nNothing sent; run with --apply to update the page.")
        return 0
    request("PATCH", url, key, new)
    print(f"\nupdated the summary and description of {metadata['nexus'].get('url', url)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())

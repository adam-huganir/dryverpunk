# /// script
# requires-python = ">=3.11"
# dependencies = ["pyyaml>=6"]
# ///
"""Print the Nexus Mods file description for a release from nexus/file-descriptions.yaml.

Fails if the version has no entry, the entry isn't text, it's empty, or it's over Nexus's 255
characters. Whitespace runs (line breaks included) become single spaces.

    uv run scripts/nexus_file_description.py 0.5.0-alpha.0
"""

import argparse
import sys
from pathlib import Path

import yaml

MAX_LENGTH = 255
DEFAULT_PATH = Path(__file__).resolve().parent.parent / "nexus" / "file-descriptions.yaml"


def description(entries: object, version: str) -> str:
    if not isinstance(entries, dict):
        raise TypeError("the file must map versions to descriptions")
    if version not in entries:
        raise ValueError(f"no entry for {version}")
    text = entries[version]
    if not isinstance(text, str):
        raise TypeError(f"the entry for {version} isn't text (quote the version key)")
    text = " ".join(text.split())
    if not text:
        raise ValueError(f"the entry for {version} is empty")
    if len(text) > MAX_LENGTH:
        raise ValueError(f"the entry for {version} is {len(text)} characters; Nexus allows {MAX_LENGTH}")
    return text


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("version", help="the release version, without the v (0.5.0-alpha.0)")
    parser.add_argument("--path", type=Path, default=DEFAULT_PATH)
    args = parser.parse_args()
    entries = yaml.safe_load(args.path.read_text(encoding="utf-8"))
    try:
        print(description(entries, args.version))
    except (TypeError, ValueError) as e:
        print(f"{args.path}: {e}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())

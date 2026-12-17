# /// script
# requires-python = ">=3.11"
# ///
"""Generate the vehicle API reference pages in docs/references/game-api/ from NativeDB's RTTI dump.

NativeDB (https://nativedb.red4ext.com/, labeled game v2.5) publishes the game's classes and
enums as compact JSON (`assets/reddump/classes.json`, `enums.json`). The short keys and flag
bits are decoded as NativeDB's own frontend does (rayshader/cp2077-nativedb, MIT:
src/shared/red-ast/*.ts); see docs/references/credits.md.

    uv run scripts/nativedb_ref.py                 # download the dump, write the pages
    uv run scripts/nativedb_ref.py --source DIR    # use classes.json and enums.json in DIR

Writes docs/references/game-api/vehicle-api.md (objects, components, persistent state, systems,
blackboards, structs, anim features, events, enums) and docs/references/game-api/vehicle-tweakdb.md
(TweakDB vehicle records). Both are generated: edit this script, not the pages.
"""

from __future__ import annotations

import argparse
import datetime as dt
import json
import re
import urllib.request
from pathlib import Path

DUMP_URL = "https://nativedb.red4ext.com/assets/reddump/{}.json"
ROOT = Path(__file__).resolve().parent.parent
OUT_DIR = ROOT / "docs" / "references" / "game-api"

# RedPrimitiveDef, then RedTemplateDef (red-definitions.ast.ts).
PRIMITIVES = [
    "Void",
    "Bool",
    "Int8",
    "Uint8",
    "Int16",
    "Uint16",
    "Int32",
    "Uint32",
    "Int64",
    "Uint64",
    "Float",
    "Double",
    "String",
    "LocalizationString",
    "CName",
    "TweakDBID",
    "NodeRef",
    "DataBuffer",
    "serializationDeferredDataBuffer",
    "SharedDataBuffer",
    "CDateTime",
    "CGUID",
    "CRUID",
    "EditorObjectID",
    "MessageResourcePath",
    "Variant",
]
TEMPLATES = ["ref", "wref", "script_ref", "ResRef", "ResAsyncRef", "array", "curveData", "multiChannelCurve"]

# Flag bit positions (RedFunctionFlags, RedPropertyFlags, RedArgumentFlags).
FN_PRIVATE, FN_PROTECTED, FN_NATIVE, FN_STATIC, FN_FINAL, FN_THREADSAFE, FN_EVENT, FN_CONST, FN_QUEST, FN_TIMER = range(
    10
)
PROP_PRIVATE, PROP_PROTECTED, PROP_PERSISTENT = range(3)
ARG_CONST, ARG_OUT, ARG_OPTIONAL = range(3)

# Names that match the vehicle words but belong to AI, quests, UI, menus or tools.
WORDS = re.compile(r"vehicle|wheel|engine|transmission|gear|chassis|suspension|drive", re.IGNORECASE)
NOISE = re.compile(
    r"^AI|^gamedataAI|AIbehavior|Quest|Scanner|GameController|LogicController|Widget|Hud|^ink|Tutorial|"
    r"Prereq|Decorator|Condition|Tooltip|Popup|Menu|Codex|Journal|Achievement|WeaponWheel|"
    r"RadialWheel|Wheel(Item|Slot|Menu|Hotkey)|Gameplay|Interaction|^Scriptable|Workspot|"
    r"Animation|Editor|Debug|Test|Prevention|Shop|Discount|Purchase",
    re.IGNORECASE,
)
STRUCT_NAMES = re.compile(r"^(vehicle|Vehicle|audioVehicle)")


def bit(flags: int | None, n: int) -> bool:
    return bool(((flags or 0) >> n) & 1)


def type_str(t: dict | None) -> str:
    if not t:
        return "Void"
    code = t.get("a")
    if code is None:
        return t.get("b", "?")
    if code < len(PRIMITIVES):
        return PRIMITIVES[code]
    name = TEMPLATES[code - len(PRIMITIVES)]
    inner = type_str(t.get("c"))
    if name == "array" and t.get("d"):
        return f"[{inner}; {t['d']}]"
    return f"{name}<{inner}>"


def func_str(f: dict) -> str:
    flags = f.get("d", 0)
    name = f.get("b") or f["a"]
    parts = []
    if bit(flags, FN_PRIVATE):
        parts.append("private")
    elif bit(flags, FN_PROTECTED):
        parts.append("protected")
    for b, word in (
        (FN_STATIC, "static"),
        (FN_FINAL, "final"),
        (FN_CONST, "const"),
        (FN_QUEST, "quest"),
        (FN_NATIVE, "native"),
    ):
        if bit(flags, b):
            parts.append(word)
    parts.append("cb func" if bit(flags, FN_EVENT) else "func")
    args = []
    for a in f.get("e") or []:
        mods = [w for b, w in ((ARG_CONST, "const"), (ARG_OUT, "out"), (ARG_OPTIONAL, "opt")) if bit(a.get("c"), b)]
        args.append(" ".join(mods + [f"{a.get('b', '')}: {type_str(a.get('a'))}"]))
    return f"{' '.join(parts)} {name}({', '.join(args)}) -> {type_str(f.get('c'))}"


def prop_str(p: dict) -> str:
    flags = p.get("c", 0)
    vis = "private " if bit(flags, PROP_PRIVATE) else "protected " if bit(flags, PROP_PROTECTED) else ""
    persistent = "persistent " if bit(flags, PROP_PERSISTENT) else ""
    offset = f"  // +0x{p['d']:X}" if "d" in p else ""
    return f"{vis}{persistent}let {p.get('b', '')}: {type_str(p.get('a'))};{offset}"


def cell(s: str) -> str:
    return s.replace("|", "\\|")


class Dump:
    def __init__(self, classes: list[dict], enums: list[dict]):
        self.classes = classes
        self.by = {c["b"]: c for c in classes}
        self.enums = enums

    def ancestors(self, name: str) -> list[str]:
        out = []
        while name in self.by and self.by[name].get("a"):
            name = self.by[name]["a"]
            out.append(name)
        return out

    def groups(self) -> dict[str, list[str]]:
        g: dict[str, list[str]] = {
            k: []
            for k in (
                "objects",
                "components",
                "persistent",
                "systems",
                "blackboards",
                "structs",
                "anim",
                "events",
                "records",
            )
        }
        for c in self.classes:
            n, anc = c["b"], self.ancestors(c["b"])
            if n == "vehicleBaseObject" or "vehicleBaseObject" in anc:
                g["objects"].append(n)
            elif not WORDS.search(n) or NOISE.search(n):
                continue
            elif "entIComponent" in anc:
                g["components"].append(n)
            elif "gameComponentPS" in anc or "gamePersistentState" in anc:
                g["persistent"].append(n)
            elif {"gameIGameSystem", "gameScriptableSystem"} & set(anc):
                g["systems"].append(n)
            elif "gamebbScriptDefinition" in anc:
                g["blackboards"].append(n)
            elif n.startswith("gamedata") and n.endswith("_Record"):
                g["records"].append(n)
            elif n.startswith("AnimFeature") and "Vehicle" in n:
                g["anim"].append(n)
            elif "redEvent" in anc:
                g["events"].append(n)
            elif c.get("g") is True and STRUCT_NAMES.search(n):
                g["structs"].append(n)
        # Objects from the base class down; the rest by name.
        g["objects"].sort(key=lambda n: (len(self.ancestors(n)), n))
        for k, names in g.items():
            if k != "objects":
                names.sort(key=str.lower)
        return g

    def vehicle_enums(self) -> list[dict]:
        return sorted(
            (e for e in self.enums if WORDS.search(e["a"]) and not NOISE.search(e["a"])), key=lambda e: e["a"].lower()
        )

    def class_section(self, name: str, level: str = "##") -> list[str]:
        c = self.by[name]
        head = f"{level} {name}"
        meta = []
        if c.get("a"):
            meta.append(f"extends `{c['a']}`")
        if c.get("c"):
            meta.append(f"script name `{c['c']}`")
        if c.get("g") is True:
            meta.append("struct")
        lines = [head, ""]
        if meta:
            text = ", ".join(meta)
            lines += [text[0].upper() + text[1:] + ".", ""]
        props, funcs = c.get("e") or [], c.get("f") or []
        if not props and not funcs:
            return lines + ["No members of its own.", ""]
        lines.append("```")
        lines += [prop_str(p) for p in sorted(props, key=lambda p: p.get("d", 0))]
        if props and funcs:
            lines.append("")
        lines += [func_str(f) for f in sorted(funcs, key=lambda f: (f.get("b") or f["a"]).lower())]
        lines += ["```", ""]
        return lines


def frontmatter(title: str, description: str, tags: list[str], today: str) -> list[str]:
    return [
        "---",
        "type: Reference",
        f"title: {json.dumps(title)}",
        f"description: {json.dumps(description)}",
        "resource: https://nativedb.red4ext.com/",
        f"tags: [{', '.join(tags)}]",
        "generated:",
        "  by: scripts/nativedb_ref.py",
        f"  at: {today}",
        "---",
        "",
    ]


HOW_TO_READ = [
    "# How to read this page",
    "",
    (
        "Generated by `scripts/nativedb_ref.py` (`task nativedb`) from the [NativeDB](https://nativedb.red4ext.com/) dump of the game's RTTI (labeled game 2.5); don't edit it by hand. "
        "Signatures are in redscript form: `native` functions are implemented in the engine, the others in the game's scripts; `cb func` is an event callback the engine calls; `opt` marks an optional argument, `out` one the function writes. "
        "Properties show their byte offset in the object. `ref<T>` is a strong handle, `wref<T>` a weak one. Members inherited from a parent are listed under the parent. "
        "From CET Lua the same names work (`vehicle:GetVehicleComponent()`); the script name (`VehicleObject`) is what redscript uses. "
        "What's been tried and what it's good for is in [NativeDB vehicle findings](nativedb.md)."
    ),
    "",
]


def api_page(d: Dump, today: str) -> str:
    g = d.groups()
    out = frontmatter(
        "Vehicle API",
        "Every engine and script member of the game's vehicle types (game 2.50): vehicle objects, components, persistent state, systems, blackboards, structs, anim features, events and enums, generated from NativeDB.",
        ["references", "rtti", "nativedb", "vehicle", "generated"],
        today,
    )
    out += HOW_TO_READ
    out += [
        "Related: the TweakDB vehicle records (engine, gears, drive model, wheels) are on [Vehicle TweakDB records](vehicle-tweakdb.md); the memory offsets the plugin uses are on [Memory layout](../../internals/memory-layout.md).",
        "",
    ]
    sections = [
        (
            "objects",
            "Vehicle objects",
            "The vehicle entity classes, from the base class down. `vehicleBaseObject` extends `gameObject`, whose members aren't listed here.",
        ),
        (
            "components",
            "Components",
            "Components on a vehicle entity: `VehicleComponent` (`vehicle:GetVehicleComponent()`), the controller (lights), chassis, cameras, audio and customization.",
        ),
        (
            "persistent",
            "Persistent state",
            "Saved state of the components (`...PS`): the controller's head light mode, door and window states, the persistent per-wheel data.",
        ),
        (
            "systems",
            "Systems",
            "Game systems for vehicles: spawning and the player's garage, autodrive, moving and racing.",
        ),
        (
            "blackboards",
            "Blackboards",
            "Blackboard definitions: `VehicleDef` is the one the plugin and CET read (speed, RPM, gear).",
        ),
        ("structs", "Structs", "Data structures used by the classes above."),
        ("anim", "Anim features", "Data the game sends to the animation graph."),
    ]
    for key, title, intro in sections:
        out += [f"# {title}", "", intro, ""]
        for n in g[key]:
            out += d.class_section(n)
    out += [
        "# Events",
        "",
        "Events a vehicle or its components handle or send (queue one with `QueueEvent`). Fields are the event's own properties.",
        "",
        "| Event | Extends | Fields |",
        "| --- | --- | --- |",
    ]
    for n in g["events"]:
        c = d.by[n]
        fields = ", ".join(f"`{p.get('b', '')}: {type_str(p.get('a'))}`" for p in c.get("e") or []) or "none"
        out.append(f"| `{n}` | `{c.get('a', '')}` | {cell(fields)} |")
    out += ["", "# Enums", "", "| Enum | Values |", "| --- | --- |"]
    for e in d.vehicle_enums():
        vals = ", ".join(f"{k} {v}" for item in e.get("c") or [] for k, v in item.items()) or "none"
        out.append(f"| `{e['a']}` | {cell(vals)} |")
    out.append("")
    return "\n".join(out)


def tweakdb_page(d: Dump, today: str) -> str:
    g = d.groups()
    out = frontmatter(
        "Vehicle TweakDB records",
        "The TweakDB record types for vehicles (game 2.50), each getter a flat such as engine, gear, drive model and wheel values, generated from NativeDB.",
        ["references", "tweakdb", "nativedb", "vehicle", "generated"],
        today,
    )
    out += HOW_TO_READ
    out += [
        'Each record getter reads one flat of a TweakDB record. CET reads the flat with `TweakDB:GetFlat("<record>.<flat>")` and changes it with `TweakDB:SetFlat`, as `startup_tweaks.lua` does for the drive model ([task 4](../../tasks/04-xinput-steering-linearity.md)); the getter names are the flat names with the first letter in lowercase.',
        "",
        "# Records",
        "",
    ]
    for n in g["records"]:
        out += d.class_section(n, "##")
    return "\n".join(out)


def load(source: Path | None, name: str) -> list[dict]:
    if source:
        return json.loads((source / f"{name}.json").read_text(encoding="utf-8"))
    with urllib.request.urlopen(DUMP_URL.format(name), timeout=60) as r:
        return json.loads(r.read().decode("utf-8"))


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--source", type=Path, help="directory with classes.json and enums.json (default: download)")
    ap.add_argument("--out", type=Path, default=OUT_DIR, help="output directory (default: docs/references)")
    args = ap.parse_args()
    d = Dump(load(args.source, "classes"), load(args.source, "enums"))
    today = dt.date.today().isoformat()
    args.out.mkdir(parents=True, exist_ok=True)
    for fname, text in (("vehicle-api.md", api_page(d, today)), ("vehicle-tweakdb.md", tweakdb_page(d, today))):
        (args.out / fname).write_text(text, encoding="utf-8", newline="\n")
        print(f"wrote {args.out / fname} ({text.count(chr(10))} lines)")


if __name__ == "__main__":
    main()

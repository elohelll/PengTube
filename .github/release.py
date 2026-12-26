#!/usr/bin/env python3
"""Checks this mod, packs it for a release, and lists that release in the catalog.

  python3 .github/release.py check            do all the files agree?
  python3 .github/release.py version 1.1.0    set the version everywhere
  python3 .github/release.py pack             check, test, build, and pack into target/dist/
  python3 .github/release.py catalog FOLDER   write the published release into FOLDER/catalog.json,
                                              FOLDER being your copy of the catalog's repository.
                                              --texts at the end replaces the listed texts by yours

Needs Python 3.11 and, to pack, the tools of binutils (nm, objdump).
"""

import base64
import hashlib
import io
import json
import os
import re
import struct
import subprocess
import sys
import tarfile
import tempfile
import tomllib
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
# The catalog's limit: with it the mod runs on Ubuntu 24.04, Fedora 39, Debian 13 and newer.
NEWEST_GLIBC = (2, 38)
# PengVIn refuses a mod.toml with any other key.
MOD_KEYS = {"name", "version", "author", "description", "library", "requires", "network", "enabled", "abi"}
NEEDED = ("Cargo.lock", "CHANGELOG.md", "LICENSE", "README.md", "rust-toolchain.toml")
# The Launcher leaves these out when it builds the mod from source, so the archive does too.
LEFT_OUT = {
    "Cargo.lock", "Cargo.toml", "build.rs", "compat", "crates", "mod.toml", "port", "src", "target",
    "tests", "third_party", "upstream",
    # Of no use in an installed mod.
    "dist", "rust-toolchain.toml", "rustfmt.toml", "CHANGELOG.md", "CONTRIBUTING.md", "AGENTS.md", "CLAUDE.md",
}
# These go along even from the folders above.
LEGAL = re.compile(r"(licen[cs]e|copying|copyright|notice|third-party|authors)", re.IGNORECASE)
# The catalog says "the title": no names of the game, its publisher or its executable.
NOT_ALLOWED = re.compile(r"\bgta|grand theft auto|rockstar|take-two|[\w-]+\.exe\b", re.IGNORECASE)
# The longest icon the Launcher shows from the catalog.
LONGEST_ICON = 64 << 10
# What a release changes in a listed entry. The other texts stay as they are there.
CHANGES = ("version", "updated", "source", "abi", "requires", "prebuilt", "assets", "optional_assets")


def stop(why):
    sys.exit(f"error: {why}")


def run(*command):
    """Runs a command and shows what it says."""
    print("$", *command, flush=True)
    if subprocess.run(command, cwd=ROOT).returncode:
        stop(f"`{' '.join(command)}` failed")


def output(*command):
    """Runs a command and returns what it says."""
    done = subprocess.run([str(part) for part in command], cwd=ROOT, stdout=subprocess.PIPE, text=True)
    if done.returncode:
        stop(f"`{' '.join(map(str, command))}` failed")
    return done.stdout


def read(name):
    return (ROOT / name).read_text(encoding="utf-8")


def check():
    """The mod's id, its version and its mod.toml, once everything agrees."""
    missing = [name for name in NEEDED if not (ROOT / name).is_file()]
    if missing:
        stop(f"missing: {', '.join(missing)}")
    cargo, mod = tomllib.loads(read("Cargo.toml")), tomllib.loads(read("mod.toml"))
    mod_id, version = cargo["package"]["name"], cargo["package"]["version"]
    locked = {part["name"]: part["version"] for part in tomllib.loads(read("Cargo.lock"))["package"]}
    tag = os.environ["GITHUB_REF_NAME"] if os.environ.get("GITHUB_REF_TYPE") == "tag" else f"v{version}"
    rules = [
        (re.fullmatch(r"[a-z0-9]+(-[a-z0-9]+)*", mod_id),
         f"Cargo.toml: {mod_id!r} is the mod's id, so use small letters, digits and dashes"),
        (mod.keys() <= MOD_KEYS, f"mod.toml: PengVIn knows no {', '.join(sorted(mod.keys() - MOD_KEYS))}"),
        (mod.get("name") and mod.get("author") and mod.get("description"),
         "mod.toml: give a name, an author and a description"),
        (mod.get("version") == version, f"mod.toml has version {mod.get('version')}, Cargo.toml {version}"),
        (locked.get(mod_id) == version, f"Cargo.lock has version {locked.get(mod_id)}, Cargo.toml {version}"),
        (re.fullmatch(r"[\w-]+\.so", mod.get("library", "")), "mod.toml: name the library, such as libmy_mod.so"),
        (mod.get("enabled") is False, "mod.toml: say enabled = false, the player switches the mod on"),
        (f"## {version}\n" in read("CHANGELOG.md"), f"CHANGELOG.md has no part \"## {version}\""),
        (tag == f"v{version}", f"the tag is {tag}, but the version {version}"),
    ]
    wrong = [why for holds, why in rules if not holds]
    if wrong:
        stop("\n       ".join(wrong))
    texts = json.loads(read(".github/catalog.json"))
    allowed([mod["name"], mod["description"], *(v for v in texts.values() if isinstance(v, str))])
    for name in texts.get("leave_out", []):
        if not (ROOT / name).exists():
            stop(f".github/catalog.json: leave_out names {name}, which does not exist")
        if LEGAL.match(Path(name).name):
            stop(f".github/catalog.json: {name} has to stay in the package")
    return mod_id, version, mod


def allowed(texts):
    """Stops at a name the catalog does not take. A link to a repository may have one."""
    for text in texts:
        found = NOT_ALLOWED.search(re.sub(r"https?://\S+", "", text))
        if found:
            stop(f"the catalog does not take {found[0]!r}, say \"the title\": {text}")


def set_version(version):
    if not re.fullmatch(r"\d+\.\d+\.\d+(-[0-9A-Za-z.]+)?", version):
        stop(f"{version!r} is not a version such as 1.2.0")
    for name in ("Cargo.toml", "mod.toml"):
        text, found = re.subn(r'(?m)^version = ".*?"', f'version = "{version}"', read(name), count=1)
        if not found:
            stop(f"{name} has no line version = \"…\"")
        (ROOT / name).write_text(text, encoding="utf-8")
    run("cargo", "update", "--workspace")
    print(f"Now write what changed under \"## {version}\" in CHANGELOG.md.")


def check_library(library):
    exports = [line.split()[-1] for line in output("nm", "-D", "--defined-only", library).splitlines()]
    if exports != ["pengvin_mod_entry"]:
        stop(f"the library must export pengvin_mod_entry alone, not {', '.join(exports) or 'nothing'}")
    absent = re.findall(r"(\S+) => not found", output("ldd", library))
    if absent:
        stop(f"the library needs {', '.join(absent)}, which this system does not have")
    versions = re.findall(r"GLIBC_(\d+)\.(\d+)", output("objdump", "-T", library))
    glibc = max(((int(major), int(minor)) for major, minor in versions), default=(2, 0))
    if glibc > NEWEST_GLIBC:
        why = f"this build needs glibc {glibc[0]}.{glibc[1]}, and players may have {NEWEST_GLIBC[0]}.{NEWEST_GLIBC[1]}"
        stop(why) if "GITHUB_ACTIONS" in os.environ else print(f"note: {why}: only share what the workflow built")


def packed(info):
    """How a file goes into the archive: without its owner here, and never a link."""
    if not (info.isfile() or info.isdir()):
        stop(f"{info.name} is a link: the Launcher refuses an archive with one")
    info.uid = info.gid = 0
    info.uname = info.gname = ""
    info.mode = 0o755 if info.isdir() or info.mode & 0o100 else 0o644
    return info


def legal_files(own):
    """Licenses and notices in the folders that are left out, such as third_party/name/LICENSE."""
    for name in sorted((LEFT_OUT | own) - {"dist", "target"}):
        for file in sorted((ROOT / name).rglob("*")) if (ROOT / name).is_dir() else ():
            if file.is_file() and LEGAL.match(file.name):
                yield file, file.relative_to(ROOT)


def pack():
    mod_id, version, mod = check()
    run("cargo", "test", "--release", "--locked", "--no-fail-fast")
    run("cargo", "build", "--release", "--locked")
    target = json.loads(output("cargo", "metadata", "--no-deps", "--format-version", "1"))["target_directory"]
    # Cargo's name for it. In the package it has the one in mod.toml, which an older mod may have chosen itself.
    built = tomllib.loads(read("Cargo.toml"))["lib"].get("name", mod_id.replace("-", "_"))
    library = Path(target) / "release" / f"lib{built}.so"
    check_library(library)

    # Files of its own that the installed mod does not need, such as fonts that are in the library already.
    own = {str(Path(name)) for name in json.loads(read(".github/catalog.json")).get("leave_out", [])}

    def wanted(info):
        return None if info.name.removeprefix(f"{mod_id}/") in own else packed(info)

    dist = ROOT / "target" / "dist"
    dist.mkdir(parents=True, exist_ok=True)
    archive = dist / f"{mod_id}-v{version}-linux-x86_64.tar.gz"
    with tarfile.open(archive, "w:gz") as tar:
        tar.add(library, f"{mod_id}/{mod['library']}", filter=packed)
        tar.add(ROOT / "mod.toml", f"{mod_id}/mod.toml", filter=packed)
        for entry in sorted(ROOT.iterdir()):
            name = entry.name
            if not (name.startswith(".") or name in LEFT_OUT):
                tar.add(entry, f"{mod_id}/{name}", filter=wanted)
        for file, path in legal_files(own):
            tar.add(file, f"{mod_id}/licenses/{path}", filter=packed)
        held = [info.name for info in tar.getmembers() if info.isfile()]
    changes = re.search(rf"(?ms)^## {re.escape(version)}\n(.*?)(?=^## |\Z)", read("CHANGELOG.md"))
    (dist / "notes.md").write_text(changes[1].strip() + "\n", encoding="utf-8")
    print(f"\n{archive.relative_to(ROOT)}, {archive.stat().st_size} bytes:", *held, sep="\n  ")


def fetch(url, to=None):
    """What is behind a link, in `to` if it may be large, with its checksum and size."""
    digest, size = hashlib.sha256(), 0
    out = to or io.BytesIO()
    try:
        with urllib.request.urlopen(url) as answer:
            while part := answer.read(1 << 20):
                digest.update(part)
                size += len(part)
                out.write(part)
    except urllib.error.URLError as why:
        stop(f"{url}: {why}. Is the release published, and the repository public?")
    out.seek(0)
    return out, digest.hexdigest(), size


def icon():
    """The mod's icon as the text of an SVG, which is all the catalog takes: an icon.png goes inside one."""
    if (ROOT / "icon.svg").is_file():
        name, text = "icon.svg", read("icon.svg")
    elif (ROOT / "icon.png").is_file():
        name, data = "icon.png", (ROOT / "icon.png").read_bytes()
        width, height = struct.unpack(">II", data[16:24])
        text = (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}"><image width="{width}" '
                f'height="{height}" href="data:image/png;base64,{base64.b64encode(data).decode()}"/></svg>')
    else:
        return {}
    if len(text.encode()) > LONGEST_ICON:
        print(f"note: {name} is too large for the catalog, so Browse shows the mod's first letter. "
              "It is shown at 40 pixels: 128 by 128 is plenty")
        return {}
    return {"icon": text}


def catalog(folder, own_texts=False):
    mod_id, version, mod = check()
    origin = output("git", "config", "remote.origin.url").strip()
    repo = re.search(r"github\.com[:/]([\w.-]+/[\w.-]+?)(\.git)?/?$", origin)
    if not repo:
        stop(f"origin is {origin}, not a repository on GitHub")
    repo, tag = repo[1], f"v{version}"
    # A tag with a message is an object of its own: the line with ^{} names its commit.
    tags = output("git", "ls-remote", "origin", f"refs/tags/{tag}", f"refs/tags/{tag}^{{}}").split()
    if not tags:
        stop(f"the tag {tag} is not on GitHub")
    commit = tags[-2]
    release = json.load(fetch(f"https://api.github.com/repos/{repo}/releases/tags/{tag}")[0])
    if not release.get("immutable"):
        stop(f"the release {tag} can still be changed. Turn on \"Enable release immutability\" in the repository's "
             "Settings, under Releases, and publish a new version: it counts only for releases after that")
    asset = f"{mod_id}-{tag}-linux-x86_64.tar.gz"
    data, sha256, size = fetch(f"https://github.com/{repo}/releases/download/{tag}/{asset}")
    with tarfile.open(fileobj=data) as tar:
        released = tomllib.load(tar.extractfile(f"{mod_id}/mod.toml"))
    if released != mod:
        stop(f"the release's mod.toml is not the one here: check out {tag} first")

    texts = json.loads(read(".github/catalog.json"))
    texts.pop("leave_out", None)
    for extra in texts.get("assets", []) + texts.get("optional_assets", []):
        with tempfile.TemporaryFile() as file:
            _, *there = fetch(extra["url"], file)
        if there != [extra["sha256"].lower(), extra["size"]]:
            stop(f"{extra['url']} has the checksum {there[0]} and {there[1]} bytes, not what .github/catalog.json says")
    entry = {
        "id": mod_id,
        "name": mod["name"],
        "version": version,
        "author": mod["author"],
        "updated": release["published_at"],
        "category": texts.pop("category"),
        "summary": texts.pop("summary"),
        "description": texts.pop("description"),
        "library": mod["library"],
        "source": f"https://github.com/{repo}/tree/{commit}",
        "cxx": texts.pop("cxx", False),
        "requires": mod.get("requires", []),
        **({"abi": mod["abi"]} if "abi" in mod else {}),
        "hotkeys": texts.pop("hotkeys", ""),
        "notes": texts.pop("notes", ""),
        "upstream": f"https://github.com/{repo}",
        **icon(),
        "prebuilt": {"repo": repo, "tag": tag, "asset": asset, "sha256": sha256, "size": size},
        **texts,  # assets, optional_assets
    }

    file = Path(folder) / "catalog.json"
    listed = json.loads(file.read_text(encoding="utf-8"))
    for other in listed["mods"] + listed["linked"]:
        same = [key for key in ("id", "name", "library") if other[key].lower() == entry[key].lower()]
        if same and other["id"] != mod_id:
            stop(f"the catalog has another mod with this {same[0]}: {other['name']} by {other.get('author')}")
        if same and other.get("upstream", "").lower() != entry["upstream"].lower():
            print(f"note: {mod_id} is listed with {other.get('upstream') or 'no repository'}. Say in the pull request "
                  "that its author agrees to the move.")
    old = next((other for other in listed["mods"] + listed["linked"] if other["id"] == mod_id), None)
    if old and old["library"] != entry["library"]:
        stop(f"the listed library is {old['library']}. Keep that name in mod.toml: with another one, "
             "the Launcher of PengVIn 0.3.3 and older stops offering updates")
    if old and old["version"] == version and old.get("prebuilt", {}).get("sha256", sha256) != sha256:
        stop(f"{version} is listed with another checksum: publish a new version")
    if old:
        entry = merged(old, entry, own_texts)
    if old in listed["mods"]:
        listed["mods"].remove(old)
        listed["linked"].append(entry)
        print(f"{mod_id} moves from \"mods\" to \"linked\": its folder in the catalog's repository can go.")
    elif old:
        listed["linked"][listed["linked"].index(old)] = entry
    else:
        listed["linked"].append(entry)
    file.write_text(json.dumps(listed, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(f"{mod['name']} {version} is in {file}. Look at it with `git diff`, then commit it.")


def merged(old, new, own_texts):
    """The listed entry with what this release changes, in the order it has there."""
    entry = {}
    for key in [*old, *(key for key in new if key not in old)]:
        if key in ("path", "workspace"):
            continue  # only for a mod whose source is in the catalog's repository
        if key in CHANGES or own_texts or key not in old:
            if key in new:
                entry[key] = new[key]
            continue
        entry[key] = old[key]
        if key in new and new[key] != old[key]:
            print(f"kept: {key}\n  listed: {old[key]}\n  yours:  {new[key]}\n  --texts takes yours")
    return entry


if __name__ == "__main__":
    match sys.argv[1:]:
        case ["check"]:
            print(*check()[:2], "is ready")
        case ["version", version]:
            set_version(version)
        case ["pack"]:
            pack()
        case ["catalog", folder, *more] if more in ([], ["--texts"]):
            catalog(folder, bool(more))
        case _:
            sys.exit(__doc__)

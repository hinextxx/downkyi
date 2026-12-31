"""Prepare one NSH update per desktop target, then sign the feed in a separate CI step."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile

PLATFORMS = ("macos-aarch64", "macos-x86_64", "linux-x86_64", "windows-x86_64")


def archives(folder, version):
    return {
        platform: folder / f"DownKyi-{version}-{platform}.{'zip' if platform.startswith('windows-') else 'tar.gz'}"
        for platform in PLATFORMS
    }


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def previous_release(repo, version, folder):
    release = json.loads(subprocess.check_output(["gh", "api", f"repos/{repo}/releases/latest"]))
    tag = release["tag_name"]
    if not re.fullmatch(r"v\d+\.\d+\.\d+", tag):
        raise ValueError(f"Unexpected previous release tag {tag}")
    old = tag[1:]
    if tuple(map(int, old.split("."))) >= tuple(map(int, version.split("."))):
        raise ValueError("New release must be newer than the latest stable version")
    if tag == "v0.2.0":
        print("First updater release. Existing installations have no updater.")
        return
    assets = {a["name"]: a for a in release["assets"] if a["state"] == "uploaded"}
    folder.mkdir()
    for path in archives(folder, old).values():
        asset = assets[path.name]
        subprocess.run(["gh", "release", "download", tag, "--repo", repo, "--pattern", path.name,
                        "--dir", folder], check=True)
        if asset["digest"] != "sha256:" + digest(path):
            raise ValueError(f"Incorrect previous archive {path}")
    (folder / "version").write_text(old)


def check_file(entry, base, path):
    if (entry["url"] != f"{base}/{path.name}" or entry["size"] != path.stat().st_size
            or entry["sha256"] != digest(path)):
        raise ValueError(f"Manifest does not match {path}")


def numbered_notes(path):
    """One change per paragraph or list item. Keep wrapped lines in the same item."""
    changes = path.read_text(encoding="utf-8").partition("### 下载与安装")[0].strip()
    if not changes:
        raise ValueError(f"Missing release notes in {path}")
    marker = r"(?:[-*+]|\d+[.)])[ \t]+"
    items = re.split(rf"\n(?:[ \t]*\n)+|\n(?={marker})", changes)
    lines = []
    for number, item in enumerate(items, start=1):
        text = re.sub(rf"^{marker}", "", item.strip()).replace("\n", "\n   ")
        lines.append(f"{number}. {text}")
    return "\n\n".join(lines)


def sign(config, repo, folder, previous):
    version = config["version"]
    base = f"https://github.com/{repo}/releases/download/v{version}"
    current = archives(folder, version)
    command = ["nsh", "update-manifest", *current.values(), "--base-url", base, "--out", folder]
    old = None
    if previous.exists():
        old = (previous / "version").read_text().strip()
        for path in archives(previous, old).values():
            command.extend(["--previous", path])
    elif version != "0.3.0":
        raise ValueError("Missing verified previous release for delta updates")

    notes = numbered_notes(Path(f"docs/releases/v{version}.md"))
    localized = {}
    for lang in ("en", "ja", "zh-Hant"):
        path = Path(f"docs/releases/v{version}.{lang}.md")
        if path.is_file():
            localized[lang] = numbered_notes(path)
    secret = os.environ.pop("NSH_UPDATE_SECRET", "").strip()
    if not secret:
        raise ValueError("Missing NSH_UPDATE_SECRET")
    # Keep the private key out of argv, the child environment and the published directory.
    with tempfile.TemporaryDirectory() as tmp:
        key = Path(tmp) / "update.secret"
        key.write_text(secret, encoding="ascii")
        key.chmod(0o600)
        changes = Path(tmp) / "changes.txt"
        changes.write_text(notes, encoding="utf-8")
        for lang, text in localized.items():
            path = Path(tmp) / f"changes.{lang}.md"
            path.write_text(text, encoding="utf-8")
            command.extend(["--notes", f"{lang}={path}"])
        subprocess.run([*command, "--key", key, "--notes", changes], check=True)

    # NSH also verifies that the signing key matches nsh.json's publicKey.
    data = json.loads((folder / "latest.json").read_bytes())
    if (data["version"] != version or data["id"] != config["id"] or
            set(data["platforms"]) != set(current) or not (folder / "latest.json.sig").stat().st_size):
        raise ValueError("Invalid or incomplete signed feed")
    expected = {"latest.json", "latest.json.sig"}
    translations = data.get("localizedNotes", {})
    if data.get("notes") != notes or set(translations) != set(localized):
        raise ValueError("Incorrect default notes or languages in signed release notes")
    for lang, text in localized.items():
        path = folder / f"notes.{lang}.md"
        entry = translations[lang]
        if (entry["url"] != f"{base}/{path.name}" or entry["sha256"] != digest(path)
                or path.read_text(encoding="utf-8") != text):
            raise ValueError(f"Incorrect signed release notes for {lang}")
        expected.add(path.name)
    for platform, path in current.items():
        entry = data["platforms"][platform]
        check_file(entry, base, path)
        expected.add(path.name)
        deltas = entry.get("deltas", [])
        if old:
            if len(deltas) != 1 or deltas[0]["from"] != old:
                raise ValueError(f"Missing {platform} delta from {old}")
            patch = folder / f"DownKyi-{version}-{platform}.from-{old}.patch"
            check_file(deltas[0], base, patch)
            expected.add(patch.name)
        elif deltas:
            raise ValueError(f"Unexpected delta for {platform}")
    if {p.name for p in folder.iterdir()} != expected:
        raise ValueError("Unexpected file in update assets")
    print(f"Verified {len(current)} update archives and {len(current) if old else 0} patches")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("action", choices=("previous", "sign"))
    parser.add_argument("--updates", type=Path, required=True)
    parser.add_argument("--previous", type=Path, required=True)
    args = parser.parse_args()
    config = json.loads(Path("nsh.json").read_bytes())
    repo = os.environ["GH_REPO"]
    if config["updater"]["github"] != repo or not config["updater"]["publicKey"]:
        raise ValueError("Updater must be pinned to this repository and a public key")
    if args.action == "previous":
        previous_release(repo, config["version"], args.previous)
    else:
        sign(config, repo, args.updates, args.previous)

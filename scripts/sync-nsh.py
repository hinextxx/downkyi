"""Follow an installed stable NSH release, keeping both desktop workflows pinned."""
import json
from pathlib import Path
import re
import subprocess
import sys
from urllib.request import Request, urlopen


def version(value):
    return tuple(map(int, value.split(".")))


def sync(installed):
    if not re.fullmatch(r"\d+\.\d+\.\d+", installed):
        return
    cargo = Path("Cargo.toml")
    build = Path(".github/workflows/build.yml")
    publish = Path(".github/workflows/release.yml")
    docs = [Path(name) for name in ("README.md", "README.en.md", "README.ja.md",
                                    "docs/development.md", "THIRD-PARTY-NOTICES.md")]
    files = [cargo, build, publish, *docs]
    original = {p: p.read_bytes() for p in files}
    current = re.search(rb'^nsh-core = "=(\d+\.\d+\.\d+)"', original[cargo], re.M)[1].decode()
    if version(installed) <= version(current):
        return

    print(f"Syncing NSH {current} → {installed}", flush=True)
    url = f"https://api.github.com/repos/longbridge/nsh/releases/tags/v{installed}"
    with urlopen(Request(url, headers={"User-Agent": "DownKyi-dev"}), timeout=30) as response:
        release = json.load(response)
    if release["tag_name"] != "v" + installed or release["draft"] or release["prerelease"]:
        sys.exit("Expected a stable NSH release")
    assets = {a["name"]: a["digest"] for a in release["assets"] if a["state"] == "uploaded"}
    revised = original.copy()
    old_version, new_version = current.encode(), installed.encode()
    revised[cargo] = original[cargo].replace(b'nsh-core = "=' + old_version + b'"',
                                              b'nsh-core = "=' + new_version + b'"')
    for path in (build, publish):
        pin = b"NSH_VERSION: " + old_version
        if original[path].count(pin) != 1:
            sys.exit(f"Expected NSH {current} in {path}")
        revised[path] = original[path].replace(pin, b"NSH_VERSION: " + new_version)
    for path in docs:
        for prefix in (b"[NSH ", b"longbridge/nsh/releases/tag/v", b"longbridge/nsh/tree/v",
                       b"longbridge/nsh/blob/v"):
            revised[path] = revised[path].replace(prefix + old_version, prefix + new_version)

    for target in ("macos-arm64", "macos-x86_64", "linux-x86_64", "windows-x86_64"):
        ext = "zip" if target.startswith("windows-") else "tar.gz"
        digest = assets[f"nsh-{target}.{ext}"]
        if not digest or not re.fullmatch(r"sha256:[0-9a-f]{64}", digest):
            sys.exit(f"No release checksum for {target}")
        row = original[build].split(f"- target: {target}".encode())[1].split(b"- target:")[0]
        old = re.search(rb"sha256: ([0-9a-f]{64})", row)[1]
        new = digest[7:].encode()
        revised[build] = revised[build].replace(b"sha256: " + old, b"sha256: " + new)
        if target.startswith("macos-"):
            if b"NSH_SHA256=" + old not in original[publish]:
                sys.exit(f"Build and publish checksums disagree for {target}")
            revised[publish] = revised[publish].replace(b"NSH_SHA256=" + old, b"NSH_SHA256=" + new)

    # Check for concurrent edits before writing and on rollback.
    written = []
    try:
        for path in files:
            if path.read_bytes() != original[path]:
                sys.exit(f"{path} changed while syncing NSH")
            path.write_bytes(revised[path])
            written.append(path)
        subprocess.run(["cargo", "update", "-p", "nsh-core", "--precise", installed], check=True)
    except BaseException:
        for path in written:
            if path.read_bytes() == revised[path]:
                path.write_bytes(original[path])
        raise


if __name__ == "__main__":
    sync(sys.argv[1])

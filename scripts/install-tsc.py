#!/usr/bin/env python3
"""Verify the pinned TypeScript archive before installing it in the NSH cache."""
import base64
import hashlib
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile

dev = Path(__file__).resolve().with_name("dev")
root = Path(subprocess.check_output([dev, "root"], text=True).rstrip("\n"))
archive = Path(sys.argv[1]) if len(sys.argv) > 1 else root / "tmp/typescript.tgz"
expected = "gowzar9MwS/aRWp6f3a4KUqzRjAZjOsmGNCM6LcTgXum+dBfgsBVMN+AgvOCCbguXyick6LJhpBszxMebJ8syA=="
actual = base64.b64encode(hashlib.sha512(archive.read_bytes()).digest()).decode()
if actual != expected:
    raise SystemExit("TypeScript archive failed NSH's SHA-512 integrity check")
target = root / "cache/nsh/typescript-7.0.2-darwin-arm64"
staging = target.with_suffix(f".install-{os.getpid()}")
staging.mkdir(parents=True, exist_ok=False)
try:
    with tarfile.open(archive, "r:gz") as bundle:
        for item in bundle.getmembers():
            if not (item.isfile() or item.isdir()) or not (staging / item.name).resolve().is_relative_to(staging.resolve()):
                raise SystemExit("Unsafe compiler archive member")
        # Entries were checked explicitly; also supports the system Python 3.9.
        bundle.extractall(staging)
    if not (staging / "package/lib/tsc").is_file():
        raise SystemExit("Compiler executable missing")
    if not target.exists():
        staging.rename(target)
    print("Verified and installed TypeScript 7.0.2 in", target)
finally:
    if staging.exists():
        shutil.rmtree(staging)

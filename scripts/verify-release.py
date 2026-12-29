"""Check all desktop archives without executing them in the publishing job."""
import argparse
import json
import os
from pathlib import Path
import plistlib
import shutil
import subprocess
import sys
import tarfile
import zipfile

from dmg import mounted


NOTICES = ("LICENSE", "THIRD-PARTY-NOTICES.md", "ffmpeg/LICENSE", "licenses/Apache-2.0.txt",
           "licenses/shadcn-nsh-LICENSE.txt", "licenses/shadcn-nsh-NOTICE.txt")


def check_feed(data, config):
    feed = json.loads(data)
    for field in ("id", "version"):
        if feed.get(field) != config[field]:
            raise ValueError(f"Wrong packaged updater {field}")
    for field in ("github", "publicKey"):
        if feed.get(field) != config["updater"][field]:
            raise ValueError(f"Wrong packaged updater {field}")


def inspect(path, tag, config, updates):
    # NSH's original build archives predate FFmpeg injection and final signing.
    # Always start from the tested, manually downloadable installation packages.
    platform = path.name.removeprefix("DownKyi-").split(".")[0].replace("macos-arm64", "macos-aarch64")
    ext = "zip" if path.suffix == ".zip" else "tar.gz"
    target = updates / f"DownKyi-{config['version']}-{platform}.{ext}" if updates else None
    if path.suffix == ".dmg":
        with mounted(path) as app:
            contents = app / "Contents"
            version = plistlib.loads((contents / "Info.plist").read_bytes())["CFBundleShortVersionString"]
            resources = contents / "Resources"
            check_feed((resources / "nsh/assets/nsh-updater.json").read_bytes(), config)
            for name in NOTICES:
                if not (resources / name).stat().st_size:
                    raise ValueError(f"Empty file in {path}: {name}")
            source = (resources / "ffmpeg/SOURCE.txt").read_bytes()
            if target:
                subprocess.run(["tar", "-czf", target.resolve(), "-C", app.parent, app.name],
                               env=dict(os.environ, COPYFILE_DISABLE="1"), check=True)
    else:
        windows = path.suffix == ".zip"
        suffix = ".exe" if windows else ""
        with (zipfile.ZipFile(path) if windows else tarfile.open(path, "r:gz")) as archive:
            def read(name):
                name = "DownKyi/" + name
                return archive.read(name) if windows else archive.extractfile(name).read()

            version = json.loads(read("nsh/app.json"))["version"]
            check_feed(read("nsh/assets/nsh-updater.json"), config)
            source = read("ffmpeg/SOURCE.txt")
            for name in (*NOTICES, "DownKyi" + suffix, "nsh/bundle.nshc",
                         "ffmpeg/ffmpeg" + suffix, "ffmpeg/ffprobe" + suffix):
                entry = "DownKyi/" + name
                size = archive.getinfo(entry).file_size if windows else archive.getmember(entry).size
                if not size:
                    raise ValueError(f"Empty file in {path}: {entry}")
        if target:
            shutil.copyfile(path, target)
    if f"v{version}" != tag:
        raise ValueError(f"{path} contains {version}, expected {tag}")
    return source


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--updates", type=Path)
    parser.add_argument("tag")
    parser.add_argument("archives", type=Path, nargs="+")
    args = parser.parse_args()
    if args.updates:
        args.updates.mkdir()
    config = json.loads(Path("nsh.json").read_bytes())
    sources = {inspect(path, args.tag, config, args.updates) for path in args.archives}
    if len(sources) != 1:
        sys.exit("Desktop packages must use the same FFmpeg source")
    sys.stdout.buffer.write(sources.pop())

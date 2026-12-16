"""Check all desktop archives without executing them in the publishing job."""
import json
from pathlib import Path
import plistlib
import sys
import tarfile
import zipfile

from dmg import mounted


def inspect(path, tag):
    if path.suffix == ".dmg":
        with mounted(path) as app:
            contents = app / "Contents"
            version = plistlib.loads((contents / "Info.plist").read_bytes())["CFBundleShortVersionString"]
            resources = contents / "Resources"
            for name in ("LICENSE", "THIRD-PARTY-NOTICES.md", "ffmpeg/LICENSE"):
                if not (resources / name).stat().st_size:
                    raise ValueError(f"Empty file in {path}: {name}")
            source = (resources / "ffmpeg/SOURCE.txt").read_bytes()
    else:
        windows = path.suffix == ".zip"
        suffix = ".exe" if windows else ""
        with (zipfile.ZipFile(path) if windows else tarfile.open(path, "r:gz")) as archive:
            def read(name):
                name = "DownKyi/" + name
                return archive.read(name) if windows else archive.extractfile(name).read()

            version = json.loads(read("nsh/app.json"))["version"]
            source = read("ffmpeg/SOURCE.txt")
            for name in ("DownKyi" + suffix, "nsh/bundle.nshc", "LICENSE", "THIRD-PARTY-NOTICES.md",
                         "ffmpeg/LICENSE", "ffmpeg/ffmpeg" + suffix, "ffmpeg/ffprobe" + suffix):
                entry = "DownKyi/" + name
                size = archive.getinfo(entry).file_size if windows else archive.getmember(entry).size
                if not size:
                    raise ValueError(f"Empty file in {path}: {entry}")
    if f"v{version}" != tag:
        raise ValueError(f"{path} contains {version}, expected {tag}")
    return source


if __name__ == "__main__":
    sources = {inspect(Path(name), sys.argv[1]) for name in sys.argv[2:]}
    if len(sources) != 1:
        sys.exit("Desktop packages must use the same FFmpeg source")
    sys.stdout.buffer.write(sources.pop())

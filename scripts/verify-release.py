"""Check all desktop archives without executing them in the publishing job."""
import json
from pathlib import Path
import plistlib
import sys
import tarfile
import zipfile


def read_manifest(archive, name):
    if isinstance(archive, tarfile.TarFile):
        member = archive.getmember(name)
        if not member.isfile():
            raise ValueError(f"Not a file: {name}")
        return archive.extractfile(member).read()
    return archive.read(name)


def inspect(path, tag):
    mac = path.name.startswith("DownKyi-macos-")
    suffix = ".exe" if "windows" in path.name else ""
    with (tarfile.open(path, "r:gz") if path.name.endswith(".tar.gz") else zipfile.ZipFile(path)) as archive:
        if mac:
            resources = "DownKyi.app/Contents/Resources/"
            runner = "DownKyi.app/Contents/MacOS/DownKyi"
            info = plistlib.loads(read_manifest(archive, "DownKyi.app/Contents/Info.plist"))
            version = info["CFBundleShortVersionString"]
        else:
            resources = "DownKyi/"
            runner = resources + "DownKyi" + suffix
            version = json.loads(read_manifest(archive, resources + "nsh/app.json"))["version"]
        if f"v{version}" != tag:
            raise ValueError(f"{path} contains {version}, expected {tag}")
        required = [runner, resources + "LICENSE", resources + "THIRD-PARTY-NOTICES.md",
                    resources + "ffmpeg/LICENSE", resources + "ffmpeg/ffmpeg" + suffix,
                    resources + "ffmpeg/ffprobe" + suffix]
        if isinstance(archive, tarfile.TarFile):
            for name in required:
                if not archive.getmember(name).size:
                    raise ValueError(f"Empty file in {path}: {name}")
        else:
            for name in required:
                if not archive.getinfo(name).file_size:
                    raise ValueError(f"Empty file in {path}: {name}")
        return read_manifest(archive, resources + "ffmpeg/SOURCE.txt")


if __name__ == "__main__":
    sources = {inspect(Path(name), sys.argv[1]) for name in sys.argv[2:]}
    if len(sources) != 1:
        sys.exit("Desktop packages must use the same FFmpeg source")
    sys.stdout.buffer.write(sources.pop())

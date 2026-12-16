"""Build a Finder drag-install image and inspect it read-only before use."""
from contextlib import contextmanager
from pathlib import Path
import os
import plistlib
import subprocess
import sys

LOCATIONS = {"DownKyi.app": (150, 115), "Applications": (490, 115)}


@contextmanager
def mounted(image):
    subprocess.run(["hdiutil", "verify", image], check=True, stdout=sys.stderr)
    info = subprocess.check_output(["hdiutil", "attach", "-nobrowse", "-noautoopen",
                                    "-readonly", "-plist", image])
    entities = plistlib.loads(info)["system-entities"]
    try:
        mount = next(Path(item["mount-point"]) for item in entities if "mount-point" in item)
        app = mount / "DownKyi.app"
        if os.readlink(mount / "Applications") != "/Applications":
            raise ValueError("Incorrect Applications link")
        for name in (".DS_Store", ".background.tiff"):
            if not (mount / name).is_file():
                raise ValueError(f"Missing Finder layout file: {name}")
        subprocess.run(["codesign", "--verify", "--deep", "--strict", app], check=True)
        arch = image.stem.split("-")[-1]
        for path in ("MacOS/DownKyi", "Resources/ffmpeg/ffmpeg", "Resources/ffmpeg/ffprobe"):
            binary = app / "Contents" / path
            actual = subprocess.check_output(["lipo", "-archs", binary], text=True).strip()
            if actual != arch:
                raise ValueError(f"{path} is {actual}, expected {arch}")
        yield app
    finally:
        subprocess.run(["hdiutil", "detach", entities[0]["dev-entry"]], check=True, stdout=sys.stderr)


def build(app, image, verify_dir):
    import dmgbuild
    from ds_store import DSStore

    dmgbuild.build_dmg(str(image), "DownKyi", settings={
        "files": [str(app)],
        "symlinks": {"Applications": "/Applications"},
        "background": "builtin-arrow",
        "window_rect": ((180, 170), (640, 240)),
        "icon_locations": LOCATIONS,
        "icon_size": 112,
        "text_size": 14,
        "format": "UDZO",
    })
    with mounted(image) as packaged:
        with DSStore.open(str(packaged.parent / ".DS_Store"), "r") as store:
            for item, point in LOCATIONS.items():
                if tuple(store[item]["Iloc"]) != point:
                    raise ValueError(f"Wrong Finder position for {item}")
        # Exercise a writable copy, as if the user dragged the app out of the DMG.
        subprocess.run(["ditto", packaged, verify_dir / packaged.name], check=True)
    print("Verified DMG layout, Applications link, signature and CPU architecture")


if __name__ == "__main__":
    build(*(Path(arg).resolve() for arg in sys.argv[1:]))

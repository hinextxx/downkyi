"""Exercise the actual media binaries and NSH app from an unpacked archive."""
import json
import os
from pathlib import Path
import plistlib
import subprocess
import sys
import time


root = Path(sys.argv[1]).resolve()
config = json.loads(Path("nsh.json").read_text(encoding="utf-8"))
suffix = ".exe" if sys.platform == "win32" else ""
if sys.platform == "darwin":
    contents = root / "DownKyi.app/Contents"
    resources = contents / "Resources"
    executable = contents / "MacOS/DownKyi"
    version = plistlib.loads((contents / "Info.plist").read_bytes())["CFBundleShortVersionString"]
else:
    resources = root / "DownKyi"
    executable = resources / ("DownKyi" + suffix)
    version = json.loads((resources / "nsh/app.json").read_bytes())["version"]
if version != config["version"]:
    sys.exit(f"Expected {config['version']}, got {version}")

env = dict(os.environ, DOWNKYI_DATA_DIR=str(root / "data"), DOWNKYI_OUTPUT_DIR=str(root / "media"))
# Don't let Git, MSYS2 or the runner's own FFmpeg mask missing DLLs.
env["PATH"] = os.path.join(os.environ["SYSTEMROOT"], "System32") if suffix else "/usr/bin:/bin"
tools = resources / "ffmpeg"
sample = root / "sample.mp4"
subprocess.run([tools / ("ffmpeg" + suffix), "-nostdin", "-v", "error", "-f", "lavfi",
                "-i", "color=black:s=128x72:r=1", "-frames:v", "1", "-c:v", "mpeg4", sample],
               env=env, cwd=root, check=True, timeout=30)
probe = subprocess.check_output([tools / ("ffprobe" + suffix), "-v", "error", "-of", "json",
                                "-show_entries", "stream=codec_name,width,height", sample],
                               env=env, cwd=root, timeout=30)
if json.loads(probe)["streams"] != [{"codec_name": "mpeg4", "width": 128, "height": 72}]:
    sys.exit("Unexpected media probe result")

db = root / "data/downkyi.db"
with subprocess.Popen([executable], env=env, cwd=root) as app:
    try:
        for _ in range(120):
            if app.poll() is not None:
                sys.exit(f"Application exited during startup with {app.returncode}")
            if db.exists() and db.stat().st_size:
                time.sleep(2)
                if app.poll() is None:
                    break
            time.sleep(0.25)
        else:
            sys.exit("Application did not initialize the isolated Turso database")
    finally:
        if app.poll() is None:
            app.terminate()
            try:
                app.wait(timeout=5)
            except subprocess.TimeoutExpired:
                app.kill()
print(f"DownKyi {version} started with local storage. FFmpeg and ffprobe passed.")

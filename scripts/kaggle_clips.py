"""Convert local imsparsh/gesture-recognition PNG clips into offline pose_probe input."""
import collections
import subprocess
import sys
import zipfile
from pathlib import Path

with zipfile.ZipFile(sys.argv[1]) as z:
    clips = collections.defaultdict(list)
    for name in z.namelist():
        if name.endswith(".png"):
            clips[name.rsplit("/", 1)[0]].append(name)
    for split in ("train", "val"):
        groups = collections.defaultdict(list)
        for line in z.read(split + ".csv").decode().splitlines():
            folder, _, label = line.split(";")
            key = split + "/" + folder
            if len(clips[key]) == 30:
                groups[label].append(key)
        for label, keys in groups.items():
            limit = int(sys.argv[2]) if len(sys.argv) > 2 else 5
            if len(sys.argv) > 3 and label not in sys.argv[3:]:
                continue
            limit = min(len(keys), limit)
            assert limit > 0
            path = Path("target") / f"clips-{split}-{label}.bgra"
            with path.open("wb") as out:
                for key in keys[:limit]:
                    subprocess.run(["ffmpeg", "-loglevel", "error", "-f", "image2pipe", "-vcodec", "png",
                                    "-i", "-", "-vf", "scale=256:256:force_original_aspect_ratio=decrease,pad=256:256:(ow-iw)/2:(oh-ih)/2",
                                    "-pix_fmt", "bgra", "-f", "rawvideo", "-"],
                                   input=b"".join(z.read(n) for n in sorted(clips[key])), stdout=out, check=True)
            assert path.stat().st_size == limit * 30 * 256 * 256 * 4
            print(path,keys[0],flush=True)

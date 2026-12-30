"""Local pre-push guard. Review text and package contents manually as well."""
from hashlib import sha256
from pathlib import PurePosixPath
import re
import subprocess
import sys

PRIVATE = frozenset("""
.codex .swarm target test-results playwright-report phonecam-artifacts
lab-results benchmark-results private-captures captures recordings
""".split())
ARTIFACTS = frozenset("""
.log .csv .tsv .jsonl .pcap .pcapng .dmp .hprof .etl .trace .yuv .nv12 .raw
.h264 .avc .mp4 .mov .mkv .webm .gif .jpg .jpeg .png .webp .bmp .heic
.wav .flac .aac .pcm .mp3 .m4a .opus .zip .7z .tar .gz .apk .aab .exe
""".split())

# Generated promotional artwork. Check the exact committed bytes so these paths
# cannot subsequently carry screenshots or camera captures.
PUBLIC_ARTWORK = {
    "website/media/studio-hero.webp": "1f9b62d6b7a4bafbc0efd0749ff2d34a88f51b83d1606f57dab91aa6e2e180e2",
    "website/media/studio-subject.webp": "d98447532e4532e8f7eecdcf35c4a017d4b6646250ed8e8be713770414720120",
}


def restricted(name):
    p = PurePosixPath(name.replace(chr(92), "/").casefold())
    return bool(PRIVATE.intersection(p.parts) or p.suffix in ARTIFACTS
                or p.name in {"devices.json", "settings.json", "framebuffer-v2.bin"}
                or re.search(r"-(android-clock|clock[12])\.txt$", p.name))


def git(*args):
    return subprocess.check_output(["git", *args])


def restricted_change(commit, name):
    if not restricted(name):
        return False
    expected = PUBLIC_ARTWORK.get(name)
    return expected is None or sha256(git("show", f"{commit}:{name}")).hexdigest() != expected


def outgoing(remote, lines):
    for line in lines:
        _, head, _, old = line.split()
        if not head.strip("0"):
            continue
        # Inspect intermediate commits too, including files later deleted.
        exclude = f"^{old}" if old.strip("0") else f"--remotes={remote}"
        args = [head, exclude] if old.strip("0") else [head, "--not", exclude]
        for commit in git("rev-list", *args).decode().splitlines():
            paths = git("diff-tree", "--root", "-m", "--no-commit-id", "-r",
                        "--no-renames", "--diff-filter=ACMRT", "--name-only", "-z", commit)
            for name in paths.split(b"\0"):
                if name:
                    yield commit, name.decode("utf8", "surrogateescape")


if __name__ == "__main__":
    if any(restricted_change(commit, path) for commit, path in outgoing(sys.argv[1], sys.stdin)):
        sys.exit("Push blocked. Review private evidence and binary assets locally.")

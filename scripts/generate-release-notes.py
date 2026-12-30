#!/usr/bin/env python3
"""
CamWisp Release Notes & Contributor Profile Generator
=====================================================
Generates structured Markdown release notes from Conventional Commits
with author GitHub avatars, categorized changelogs, and pull request links.
"""

import os
import re
import subprocess
import sys
from collections import defaultdict

# Known GitHub username mappings by commit author name or email
CONTRIBUTOR_MAP = {
    "primahagantha": "primahagantha",
    "prima hagantha": "primahagantha",
    "prima": "primahagantha",
    "regenadejester": "RegenadeJester",
    "regenade jester": "RegenadeJester",
    "hagantha": "primahagantha",
}

CATEGORY_MAP = [
    ("Features & Enhancements", ["feat"]),
    ("Bug Fixes & Stability", ["fix"]),
    ("Performance Optimizations", ["perf"]),
    ("Architecture & Core Refactoring", ["refactor"]),
    ("Android Streaming & Kotlin Engine", ["android"]),
    ("Virtual Camera & Drivers", ["vcam"]),
    ("Documentation, Skills & Standards", ["docs"]),
    ("CI/CD, Multi-Platform & Packaging", ["ci", "build"]),
    ("Maintenance & Dependencies", ["chore", "style", "test"]),
]

def run_git(cmd):
    try:
        result = subprocess.run(
            ["git"] + cmd,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            encoding="utf-8",
            check=True
        )
        return result.stdout.strip()
    except Exception as e:
        return ""

def get_latest_tags():
    tags = run_git(["tag", "--sort=-creatordate"]).splitlines()
    tags = [t.strip() for t in tags if t.strip()]
    return tags

def get_commits_range(tag_from=None, tag_to="HEAD"):
    if tag_from:
        commit_range = f"{tag_from}..{tag_to}"
    else:
        commit_range = tag_to
    
    # Format: hash|author_name|author_email|subject
    output = run_git(["log", commit_range, "--pretty=format:%H|%an|%ae|%s"])
    commits = []
    for line in output.splitlines():
        parts = line.strip().split("|", 3)
        if len(parts) == 4:
            commits.append({
                "hash": parts[0],
                "author_name": parts[1],
                "author_email": parts[2],
                "subject": parts[3],
            })
    return commits

def resolve_github_user(name, email):
    key_name = name.lower().strip()
    key_email = email.lower().split("@")[0].strip()
    if key_name in CONTRIBUTOR_MAP:
        return CONTRIBUTOR_MAP[key_name]
    if key_email in CONTRIBUTOR_MAP:
        return CONTRIBUTOR_MAP[key_email]
    
    # Heuristic for GitHub noreply emails (e.g., 12345+username@users.noreply.github.com)
    if "noreply.github.com" in email:
        match = re.search(r'(?:\d+\+)?([^@]+)@users\.noreply\.github\.com', email)
        if match:
            return match.group(1)
            
    # Default fallback
    clean_name = re.sub(r'[^a-zA-Z0-9-]', '', name)
    return clean_name if clean_name else "contributor"

def categorize_commit(subject):
    # Conventional commit regex: type(scope): message
    match = re.match(r'^([a-zA-Z]+)(?:\(([^\)]+)\))?!?:\s*(.+)$', subject)
    if match:
        ctype = match.group(1).lower()
        scope = match.group(2)
        desc = match.group(3)
        return ctype, scope, desc
    return "other", None, subject

def generate_markdown(version, commits):
    categorized = defaultdict(list)
    contributors = {}

    for c in commits:
        gh_user = resolve_github_user(c["author_name"], c["author_email"])
        if gh_user not in contributors:
            contributors[gh_user] = {
                "name": c["author_name"],
                "username": gh_user,
                "avatar": f"https://github.com/{gh_user}.png?size=64",
                "count": 0,
            }
        contributors[gh_user]["count"] += 1

        ctype, scope, desc = categorize_commit(c["subject"])
        short_hash = c["hash"][:7]
        
        # Link PR if #123 is present in desc
        linked_desc = re.sub(r'#(\d+)', r'[#\1](https://github.com/primahagantha/camwisp/pull/\1)', desc)
        entry = f"- {f'**({scope})** ' if scope else ''}{linked_desc} ([`{short_hash}`](https://github.com/primahagantha/camwisp/commit/{c['hash']})) - @{gh_user}"
        categorized[ctype].append(entry)

    md = []
    raw_ver = version.lstrip("v")
    titles = {
        "1.6.5": "CamWisp v1.6.5 — Live Score",
        "1.9.0": "CamWisp v1.9.0: One Studio for Phone and Webcam",
    }
    title = titles.get(raw_ver, f"CamWisp {version}")
    md.append(f"## {title}\n")
    md.append("Your phone. Your webcam. Effortlessly.\n")
    if raw_ver == "1.9.0":
        md.append("### Highlights")
        md.append("- **Unified Phone & Webcam Studio**: Preview Android phones, physical Windows webcams, and compatible virtual sources privately before clicking **Turn output on**. Mirror preview and output independently, crop digitally, save views per camera, and press **F11** for full screen.")
        md.append("- **Full webcam output parity**: Virtual camera registration status, **Register Virtual Camera** repair, tray status parity, independent error reporting, aspect-preserving NV12 scaling, and live mirror/rotation updates on open writers.")
        md.append("- **Resilient capture & recovery**: Cancellable Media Foundation async capture avoids hangs on stalled drivers. A video-only DirectShow fallback handles compatible virtual sources when Media Foundation denies access, and format rollbacks preserve manual driver controls.")
        md.append("- **Clearer Studio UI & readable HUD**: Full-width non-truncated status card with short AI badges (`ONNX DirectML`, `ONNX CPU`, `Pure-Rust`), unwrapped custom `.cube` LUT filenames, dual-tone rule-of-thirds grid, and high-contrast video overlay chips.")
        md.append("- **Lighter local AI & safer gestures**: Idle vision sessions and Studio buffers release after 10 seconds idle. Strict ONNX tensor validation and fingertip-contact checks reduce false `Pinch / OK` triggers. **Practice only** blocks all Studio 16 commands in both modes.")
        md.append("- **Reliable Android streaming & alerts**: SPS/PPS-only codec config caching, inline Annex-B IDR startup checks, monotonic framebus staleness watchdogs, and low-battery warnings at **20%, 15%, 10%, and 5%** with one-time Windows tray alerts.")
        md.append("- **Hardened upgrades & supply chain**: In-place NSIS upgrades fail loudly on extraction or camera-registration errors. Releases include SPDX SBOM, `SHA256SUMS.txt`, provenance attestations, experimental Linux `.deb`, and versioned Android APK filenames.")
        md.append("")
        md.append("### Known limits")
        md.append("- Windows 10 DirectShow live VM validation is deferred until reports arrive. Linux hardware camera sessions remain untested.")
        md.append("- Released packages include the upstream MediaPipe selfie segmentation model. Hand gestures, face tracking, 2D AR, and background replacement remain experimental and off by default; Studio 16 can still mistake a swipe for a held palm.")
        md.append("- Windows binaries are unsigned unless signing secrets are configured. Start at **Auto** or **720p30** if software AVC lags at 1080p.")
        md.append("")
    if raw_ver == "1.6.5":
        md.append("PhoneCam is now CamWisp. Download filenames now start with CamWisp. The Android package ID and signing identity are unchanged. If the old update checker no longer finds releases after the move, download manually from https://github.com/primahagantha/camwisp/releases/latest. Select CamWisp Camera in your calling app.\n")
        md.append("This build separates face focus from framing and adds gesture practice, Finger pointer and new face overlays. New profiles cover the video on mask loss. Vision is experimental. Hardware quality, multi-session behavior and application compatibility still require validation.\n")
    
        md.append("### Validation limits")
        md.append("- No physical Android phone or USB upgrade test. Camera2 focus, thermal behavior, gesture accuracy, mask edges and AR tracking need device validation.")
        md.append("- Windows multi-user sessions, upgrades and end-to-end video call compatibility remain unverified. Windows packages may be unsigned.")
        md.append("- Cargo audit during release preparation reported 14 unmaintained dependency warnings and one soundness warning for rustix 1.1.5. These remain under review.")
        md.append("- The 20-run call lab, eight-person setup study and screen reader checks are pending. Live Score is the release name, not a measured performance score.\n")
    if version.lstrip("v") == "1.6.6":
        md.append("### Windows camera and vision fixes")
        md.append("- Windows 11 can now recognize CamWisp Camera when Media Foundation omits the transform ID. Output distinguishes delayed detection from missing registration.")
        md.append("- Quit CamWisp from the tray before installing. Shortcuts now use the CamWisp icon path. If an old taskbar pin persists, unpin it and pin the updated Start menu entry.")
        md.append("- Conflicting hand commands cancel the hold. Brief face loss keeps framing without reusing stale focus. Background edges react to repeated mask changes. Decorative AR hides when tracked hands cover the eyes or nose.")
        md.append("### Validation limits")
        md.append("Vision tests used synthetic inputs. Real gesture accuracy, fine hair, autofocus on physical lenses, USB upgrades, multi-user Windows sessions, live calls, screen readers and the user study remain unverified. The camera input is still Android.\n")
    if version.lstrip("v") == "1.8.0":
        md.append("### Performance and Studio")
        md.append("- Use Android video with phone audio or a Windows communications microphone. Open Audio (Ctrl+5) to start capture, select a voice preset and adjust noise reduction. PC echo cancellation depends on Windows hardware and drivers. A virtual cable is still required for processed call audio.")
        md.append("- Studio (Ctrl+6) includes revised gesture timing. Hardware H.264 decode is opt-in on supported Windows systems. OpenH264 remains the default.")
        md.append("- Android avoids resizing the preview buffer on unchanged UI updates. This addresses one potential source of flicker.")
        md.append("- USB now asks for confirmation on the phone. A tunnel alone does not mean video has started. Local preview stays visible when virtual camera output is off or unavailable. A repeated Start request no longer forces a healthy camera to reopen.")
        md.append("### What we tested")
        md.append("- USB and Wi-Fi delivered real camera frames on one Android 15 phone with an isolated test APK. The signed upgrade and end-to-end calling apps still need validation.")
        md.append("- Gesture control, person focus, AR and backgrounds remain experimental. In one front-camera run, hand candidates did not trigger a command and the privacy cover engaged during background effects. Reliable optical focus, edge quality, preview flicker and accuracy across devices are unverified.")
        md.append("- The experimental landmark checkpoint stays outside the release. See [test methods and results](https://github.com/primahagantha/camwisp/blob/v1.8.0/docs/performance-1.8.md).\n")
    if version.lstrip("v") == "1.8.1":
        md.append("### Camera controls and compatibility")
        md.append("Desktop controls wake on input. Android discards stale lens selections and prefers a supported output with the same aspect ratio when Auto needs a lighter software encoder preset.")
        md.append("")
        md.append("### Known limits")
        md.append("- Start with **Auto** or **720p30**. Manual 1080p can lag on software AVC. Requested frame rates depend on the camera, encoder and PC.")
        md.append("- Changing physical lenses can pause video. The sub-500 ms switching target is not guaranteed. Choose your lens before a call if a pause would be disruptive.")
        md.append("- Studio 16 is experimental. A swipe can still trigger a held-palm command. Turn gestures off when unintended actions would interrupt a call.")
        md.append("- USB tethering can provide a second network path. A network connection alone does not establish that video is travelling over Wi-Fi.")
        md.append("- Windows webcam controls vary by source. Press Esc or F11 to leave full screen. Linux support remains experimental.")
        md.append("")
    raw_ver = version.lstrip('v')
    channel = os.getenv("RELEASE_CHANNEL", "").strip().lower()
    is_prerelease = os.getenv("IS_PRERELEASE", "").strip().lower() == "true" or "-" in raw_ver
    if not channel:
        channel = "pre-release" if is_prerelease else "stable"

    if is_prerelease:
        md.append(f"> **Pre-release ({channel})** — This build is intended for early testing and is not marked `Latest`. Experimental features (Linux, Studio 16, hand gestures, background replacement) may change or misbehave. Please report issues without private media or pairing secrets.\n")
    else:
        md.append(f"> **Channel: Stable (`{channel}`)** — Linux support, hand gestures, face tracking, and background replacement remain experimental.\n")

    asset_base = f"https://raw.githubusercontent.com/primahagantha/camwisp/{version}/assets"
    md.append("### Visual Preview")
    md.append("| Desktop (Windows) | Android Companion | Audio (Ctrl+5) |")
    md.append("| :---: | :---: | :---: |")
    md.append(
        f'| <img src="{asset_base}/camwisp-desktop.png" width="320" alt="CamWisp Windows desktop controls" /> '
        f'| <img src="{asset_base}/camwisp-android.png" width="160" alt="CamWisp Android pairing screen" /> '
        f'| <img src="{asset_base}/camwisp-audio-preview.png" width="260" alt="CamWisp Audio tab" /> |'
    )
    md.append("")
    md.append("<sub>Product UI previews from the public repository assets. Replace with release-specific synthetic captures or GIFs when updating major features; never attach private test recordings.</sub>\n")

    # Highlights / Summary table
    md.append("### Release Assets & Artifacts")
    md.append(f"- **Windows 10/11 x64 Installer**: `CamWisp-Setup-{raw_ver}.exe` (NSIS installer including desktop app, open-source Win11 Media Foundation & Win10 DirectShow virtual camera binaries, optional ADB, firewall rules, and Android APK)")
    md.append(f"- **Windows 64-bit Portable**: `CamWisp-v{raw_ver}-windows-x64.zip` (Standalone bundle with `run-portable.bat` and virtual camera registration scripts)")
    md.append(f"- **Linux 64-bit Tarball (Experimental)**: `CamWisp-v{raw_ver}-linux-x64.tar.gz` (Experimental native binary with `v4l2loopback` NV12 writer)")
    md.append(f"- **Linux 64-bit Debian Package (Experimental)**: `CamWisp-v{raw_ver}-linux-x64.deb` (`sudo apt install ./CamWisp-v{raw_ver}-linux-x64.deb`)")
    md.append(f"- **Android APKs**: `CamWisp-v{raw_ver}-android-universal.apk` (single canonical universal build) or per-ABI splits: `CamWisp-v{raw_ver}-android-arm64-v8a.apk`, `CamWisp-v{raw_ver}-android-armeabi-v7a.apk`, `CamWisp-v{raw_ver}-android-x86_64.apk`")
    md.append(f"- **Supply Chain**: `CamWisp-v{raw_ver}-sbom.spdx.json` (SPDX SBOM) and `SHA256SUMS.txt`")
    md.append("")
    md.append("### Verification & Supply Chain")
    md.append("```sh")
    md.append("# Verify checksums (Linux / macOS / Git Bash)")
    md.append("sha256sum -c SHA256SUMS.txt")
    md.append("")
    md.append("# Verify GitHub build provenance attestation")
    md.append(f"gh attestation verify CamWisp-v{raw_ver}-windows-x64.zip --repo primahagantha/camwisp")
    md.append("```")
    md.append("> Windows binaries are unsigned unless Authenticode / SignPath Foundation signing secrets are configured. Checksums and provenance attestations verify integrity and CI origin, not a commercial publisher certificate.")
    md.append("")

    # Categories
    categorized_rendered = set()
    maintenance_rendered = False
    for cat_title, prefixes in CATEGORY_MAP:
        entries = []
        for p in prefixes:
            if p in categorized:
                entries.extend(categorized[p])
                categorized_rendered.add(p)
        if entries:
            md.append(f"### {cat_title}")
            md.extend(entries)
            if cat_title == "Maintenance & Dependencies":
                md.append("- **Checksums**: `SHA256SUMS.txt`")
                maintenance_rendered = True
            md.append("")

    # Checksums always sit under Maintenance & Dependencies, even when
    # that section has no commits of its own in this release.
    if not maintenance_rendered:
        md.append("### Maintenance & Dependencies")
        md.append("- **Checksums**: `SHA256SUMS.txt`")
        md.append("")

    # Leftover commits
    other_entries = []
    for k, v in categorized.items():
        if k not in categorized_rendered and v:
            other_entries.extend(v)
    if other_entries:
        md.append("### Other Changes")
        md.extend(other_entries)
        md.append("")

    # Contributors section with avatars & profiles
    md.append("### Contributors")
    md.append("| Avatar | Contributor | Commits | Profile |")
    md.append("| :---: | :--- | :---: | :--- |")
    for u, data in sorted(contributors.items(), key=lambda x: x[1]["count"], reverse=True):
        avatar_img = f'<img src="{data["avatar"]}" width="40" height="40" style="border-radius:50%;" />'
        profile_link = f'[@{data["username"]}](https://github.com/{data["username"]})'
        md.append(f'| {avatar_img} | **{data["name"]}** | {data["count"]} | {profile_link} |')
    md.append("")

    md.append("---")
    md.append(f"**Full Changelog**: https://github.com/primahagantha/camwisp/commits/{version}")
    return "\n".join(md)

def main():
    target_version = sys.argv[1] if len(sys.argv) > 1 else "v1.0.0"
    output_path = sys.argv[2] if len(sys.argv) > 2 else "release-notes.md"
    
    tags = get_latest_tags()
    prev_tag = None
    if tags:
        for t in tags:
            if t != target_version:
                prev_tag = t
                break
                
    commits = get_commits_range(tag_from=prev_tag, tag_to="HEAD")
    if not commits:
        commits = get_commits_range(tag_from=None, tag_to="HEAD")

    notes = generate_markdown(target_version, commits)
    with open(output_path, "w", encoding="utf-8") as f:
        f.write(notes)
    print(f"Generated release notes for {target_version} ({len(commits)} commits) -> {output_path}")

if __name__ == "__main__":
    main()

<img src="assets/camwisp.svg" width="72" height="72" alt="CamWisp" />

# CamWisp

**One local camera studio for your Android phone and PC webcam.**

**CamWisp** turns your Android phone or existing Windows webcam into a clean, customizable **CamWisp Camera** feed for OBS Studio, Zoom, Microsoft Teams, Discord, and Google Meet. Every effect, frame conversion, and detection model runs locally on your machine with no watermark and no cloud account.

Preview your shot privately before going live, frame your angle with digital crop and separate preview/output mirroring, drop in virtual backgrounds or 3D `.cube` LUTs, and recover automatically when a link or driver stalls.

[Download 1.9.0](https://github.com/primahagantha/camwisp/releases/latest) · [Interactive walkthrough](https://primahagantha.github.io/camwisp/) · [Setup and recovery](https://primahagantha.github.io/camwisp/docs.html) · [Build from source](#building-from-source)

**1.9.0** · Windows 10/11 x64, Android 10+, experimental Linux x64 · Formerly PhoneCam · [Changelog and known limits](CHANGELOG.md)

<p align="center">
  <a href="assets/camwisp-desktop.png"><img src="assets/camwisp-desktop.png" width="66%" alt="CamWisp Windows desktop studio controls and pairing panel"></a>
  <a href="assets/camwisp-android.png"><img src="assets/camwisp-android.png" width="30%" alt="CamWisp Android pairing over Wi-Fi or USB"></a>
</p>

Windows desktop UI in offline mode and Android 16 in BlueStacks. [View Android camera controls](assets/camwisp-android-camera.png).

## What is new in 1.9.0

| Area | What you get |
| --- | --- |
| **Unified Phone & Webcam Studio** | Open an Android phone, physical webcam, or compatible virtual camera in one desk. Check framing privately with **Start preview**, then click **Turn output on** when ready. |
| **True webcam output parity** | Virtual camera registration status, **Register Virtual Camera** repair, persistent output error alerts, tray status, aspect-preserving scaling, and live mirror/rotation updates now work in webcam mode too. |
| **Resilient capture & recovery** | Cancellable Media Foundation capture prevents hangs on stalled drivers. DirectShow compatibility fallback handles compatible virtual sources (such as DroidCam). Format rollbacks preserve manual driver values. |
| **Sharper Studio & readable HUD** | Full-width Studio status card with short AI badges (`ONNX DirectML`, `ONNX CPU`, `Pure-Rust`), unwrapped custom `.cube` LUT filenames, dual-tone rule-of-thirds grid, and high-contrast video overlay chips that stay legible over bright footage. |
| **Lighter local AI & safer gestures** | Idle vision sessions and Studio buffers release after 10 seconds idle. Strict tensor validation and fingertip-contact checks cut false `Pinch / OK` triggers. **Practice only** blocks live commands in both phone and webcam modes. |
| **Reliable Android streaming & alerts** | SPS/PPS-only codec config caching stops stale IDR replay, watchdog checks guard direct NV12 and FX output, and low-battery warnings fire at **20%, 15%, 10%, and 5%** with one-time Windows tray alerts. |
| **Interactive web walkthrough** | Redesigned [CamWisp website](https://primahagantha.github.io/camwisp/) with scroll-driven setup steps from 320 px to 1920 px and an interactive Studio demo. |
| **Hardened installer & supply chain** | In-place Windows upgrades preserve existing paths and fail loudly on file or camera-registration errors. Releases ship SPDX SBOM, `SHA256SUMS.txt`, provenance attestations, `.deb` (experimental Linux), and versioned APK names. |

### Webcam input on Windows

Open **Webcam list** and choose **Start preview** beside a webcam or compatible virtual camera such as NVIDIA Broadcast or DroidCam. Use **Mirror preview** for yourself and **Mirror output** independently for viewers. Crop digitally, pan inside the sensor frame, pick an aspect ratio, save the view per camera, and press **F11** for full screen (**Esc** to exit). Select **Turn output on** before picking **CamWisp Camera** in your calling app. Webcam inputs are video-only; pair them with **Audio (Ctrl+5)** for your PC microphone. See [Webcam controls and troubleshooting](docs/windows-camera.md).

CamWisp requests NV12 first, then YUY2, with an automatic video-only DirectShow fallback for compatible virtual sources when Media Foundation denies access. Physical webcam and NVIDIA Broadcast hardware compatibility vary by driver and still benefit from live testing on your setup. Never feed **CamWisp Camera** back into the selected source.

### Android battery, camera & pairing

When streaming from Android, the desktop preview warns at **20%, 15%, 10%, and 5%** battery and sends a one-time Windows tray notification when system settings allow it. Alerts pause while the phone reports charging and stay out of shared video. Optional microphone permission is requested separately before a session, and a phone counts as connected to live output only after decoded video arrives.

On the pairing screen, **Use phone camera** displays a public QR that opens CamWisp or its GitHub page without embedding pairing secrets. Return to **Back to pairing** and scan inside the CamWisp app to link offline.

### Studio effects & local vision

Open **Studio (Ctrl+6)** to control color, framing, backgrounds, overlays, and gestures on both phone and webcam feeds:

- **Virtual Backgrounds**: **Blur**, **Studio Dark**, **Green Key**, and **Custom Image** stay upright across display rotations with reduced shoulder halo and edge bleed. Enable **Cover video if face or cutout is lost** for stricter privacy coverage when a face disappears from a fresh cutout. Release packages use the standard upstream segmentation model; check hair edges before joining a call.
- **Color & Framing**: Built-in LUT presets plus custom `.cube` files, studio vignette, auto-framing, dual-tone rule-of-thirds grid, and high-contrast HUD chips that render consistently in normal and full-screen views.
- **Local AI engines**: Automatic **ONNX DirectML** (Windows GPU), **ONNX CPU**, or pure-Rust fallback. Unused vision models and buffers reclaim memory automatically after 10 seconds idle; reactivation reloads them on demand.
- **Known limits**: Start at **Auto** or **720p30** if your picture trails movement; software AVC at 1080p can add delay, and physical lens switches can pause video briefly. Hand gestures, face tracking, 2D AR, and background replacement remain experimental.

## First call

1. Install the Windows x64 desktop app (**CamWisp-Setup-1.9.0.exe**) and register **CamWisp Camera**. For Android mode, install **CamWisp-v1.9.0-android-universal.apk** (or your CPU ABI split) on Android 10 or later. TLS 1.3 is required.
2. **Android Wi-Fi**: Scan the desktop QR inside CamWisp and approve the matching code on your PC. **Android USB**: Use a data cable, enable USB debugging, authorize only your own computer, click **Connect via USB**, then tap **Connect** on the phone. **PC Webcam**: Pick a device in **Webcam list** and click **Start preview**.
3. Click **Start Streaming** (or **Turn output on** for webcam input). If the toolbar shows **Preview only**, **Driver missing**, or **Output error**, open **Output** or click **Register Virtual Camera**. Select **CamWisp Camera** in your calling app and verify the picture updates.

For phone audio or processed PC microphone audio in a call, route **Audio (Ctrl+5)** through a virtual cable such as VB-Cable.

> [!NOTE]
> **Windows 10 & Linux validation status.** Windows 11 Media Foundation and DirectShow DLL loading/recovery were tested with synthetic frames on Windows 11. Live Windows 10 DirectShow VM verification is deferred until user reports arrive. Linux CI builds and tests pass, but full Linux hardware camera sessions still need community testing: [report results](https://github.com/primahagantha/camwisp/issues/new) without pairing codes, secret logs, or personal footage.
>
> **Desktop ARM builds are planned.** Android ARM APKs ship today.

### Audio (Ctrl+5)

Use your phone for video and your PC microphone for audio, or stream the phone mic over TLS 1.3. Open **Audio (Ctrl+5)**, pick Phone or PC microphone, check the 16-segment LED level meter, and press **Start microphone**. On Windows, PC microphone mode offers echo cancellation, five voice presets, noise reduction, room-tail reduction, bass, presence, and gain controls. Processed audio still needs a virtual audio cable for calling apps.

[![Audio tab with PC microphone, five presets and a level meter](assets/camwisp-audio-preview.png)](assets/camwisp-audio-preview.png)

## Keyboard & view controls

| Control | Action |
| --- | --- |
| **Ctrl+B** | Hide or show the side panel |
| **Ctrl+5** / **Ctrl+6** | Jump to **Audio** / **Studio** |
| **F11** / **Esc** | Toggle or leave full-screen video |
| **Reset view** | Center framing, clear tracking lock, and request 1x phone zoom |
| **Appearance** | Preview accent colors and interface fonts before saving |

## Hand gestures (experimental, off by default)

Enable **Hand gestures** in **Studio** to trigger framing hands-free. Hold a pose beside your face for at least half a second, then lower your hand. **Practice only** mode lets you rehearse any pose, including Studio 16 commands, without altering zoom, framing, or phone focus. On Windows webcams, your driver controls optical zoom and focus.

### Studio 10 (default gesture set)

| Pose | Action |
| --- | --- |
| Open palm | Lock or unlock face tracking when enabled |
| V sign or thumbs up | Toggle 1x and 2x |
| Shaka | Reset framing |
| Index | 1.5x |
| OK / Pinch | 2.2x detail (fingertip-contact checked to reduce crossed-hand false triggers) |
| Fist | Return to 1x and unlock |
| Three fingers | 1.25x |
| Thumb, index, and little finger | 1.75x |
| Index and little finger | Request Android autofocus |

The last four poses require local hand landmark models. Studio 10 inspects the full incoming frame before digital zoom. Existing profiles keep their saved gesture set.

### Vision Studio 16 (experimental)

Select **Studio 16** to add six motion and landmark commands to Studio 10. Start moving before the static pose triggers, move at least 14% of the source width or height, and hold the end position to confirm. Directions use the unmirrored source. Lower both hands between commands. Studio 16 can mistake a swipe for a held palm, so disable gestures whenever an accidental command would interrupt a call.

| Action | Gesture |
| --- | --- |
| Wider / closer | Swipe a V left or right for the previous or next zoom level. |
| Adjust zoom | Slide an OK pinch up or down. |
| Group framing | Hold both palms open and apart with face tracking on. |
| Follow a presenter | With face tracking and YuNet, raise four fingers with the thumb folded beside one face. |
| Object focus | Enable Android person focus in Auto and point horizontally just short of the object. |

### Setup and updates

Wi-Fi and Windows webcams work without ADB. For USB phone mode, select **Android USB tools** during setup or use your own platform tools, then press **Check USB**. Automatic USB monitoring stays off by default.

Open **About** to view your installed version, repository, and release notes. Update checks run on request or once per launch if enabled. On Windows, stop video before running **Download and run setup**; CamWisp checks asset size and SHA-256 against GitHub metadata before launching Setup. Quit CamWisp from the tray before upgrading. Checksums and build provenance verify integrity and CI origin rather than a commercial Authenticode signature.

## Benchmark CamWisp on your PC

CPU conversion and Studio effect benchmarks run independently of live cameras. At 30 fps the frame interval target is **33.33 ms**; at 60 fps it is **16.67 ms**. These are interval budgets rather than measured latency.

```sh
cargo run --locked --release -p phonecam-media --example publish_bench
cargo run --locked --release -p phonecam-media --example vision_bench
```

Compare identical resolutions and effects across three runs. For live video, measure first preview, steady frame rate, and lens-switch pauses separately on USB and Wi-Fi, and keep personal results local.

[How to read the benchmark](https://primahagantha.github.io/camwisp/docs.html#benchmarks) · [Camera measurement protocol](docs/performance-1.8.1.md) · [Microphone setup](https://primahagantha.github.io/camwisp/docs.html#audio-input)

## Local controls & caveats

| Task | Desktop control | What to expect |
| --- | --- | --- |
| Keep a tripod shot steady | Turn off Face Tracking, enable Focus on person | Supported lenses meter the primary face. Manual focus takes priority. |
| Present a product | Turn off Meter face exposure | Focus can track you without shifting exposure to your face. |
| Point at a detail | 2D AR Overlays -> Finger pointer | Raise one index finger and fold the others. Visible in the call; pauses gesture commands. |
| Replace the room | Virtual Background -> Image or Green Key | Enable cover-on-loss for stricter privacy. Check edges and motion before going live. |
| Follow a presenter | Face Tracking | Hold an open palm for 0.5 seconds to lock the crop. |

Face accessories and the pointer need the corresponding local landmark models. Visors and virtual backgrounds do not guarantee privacy.

[Migration checklist](docs/camwisp-migration.md) · [Vision guide](https://primahagantha.github.io/camwisp/docs.html#vision-controls) · [Try the gesture demo](https://primahagantha.github.io/camwisp/#gesture-demo) · [Gesture evaluation](docs/gesture-evaluation.md) · [Measurement methods](docs/benchmarks.md) · [Architecture](docs/architecture.md) · [Compatibility](docs/platform-support.md)

## Building from Source

### Prerequisites
- **Rust** `1.85+` (stable)
- **Windows 10/11 x64**: MSVC Build Tools (C++17), CMake `3.20+`, Windows 11 SDK `10.0.26100+` (`mfvirtualcamera.h` & DirectShow SDK headers), and [NSIS](https://nsis.sourceforge.io/) (optional, for installer packaging)
- **Android**: JDK 17, Android SDK (API 34), Android NDK + `cargo-ndk` (if rebuilding `.so` JNI libraries)

### Desktop & Open-Source Virtual Cameras (Windows)
```powershell
# 1. Compile Win11 MF + Win10 DirectShow Virtual Camera DLLs & registrar into gitignored dist/unpacked/
.\scripts\build-vcam.ps1

# 2. Fetch/stage official Google ADB tools (adb.exe, AdbWinApi.dll, AdbWinUsbApi.dll)
.\scripts\fetch-adb.ps1

# 3. Verify, test, and launch the desktop app
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p phonecam-app
```

### Android App & JNI Core
```powershell
# Optional: rebuild Rust JNI .so libraries for arm64-v8a, armeabi-v7a, x86_64
.\scripts\build-android-core.ps1

# Optional: configure a persistent release keystore outside the repo
.\scripts\setup-android-signing.ps1

# Run JVM unit tests and build release APKs
cd apps\android
.\gradlew.bat test
.\gradlew.bat assembleRelease
```

---

## Frequently Asked Questions (FAQ)

<details>
<summary><strong>Does CamWisp work on Windows 10, or only Windows 11?</strong></summary>
Both! On Windows 11 (22H2+), CamWisp registers its open-source Media Foundation virtual camera (<code>PhoneCamVirtualCamera.dll</code>). On Windows 10 (1809+), <code>phonecam-vcam-register.exe</code> automatically detects the OS and registers our open-source user-mode DirectShow virtual camera (<code>PhoneCamDirectShowCam.dll</code>) with zero kernel drivers.
</details>

<details>
<summary><strong>How do I use my Android phone as a 1080p60 or 4K webcam without a watermark?</strong></summary>
Install CamWisp Desktop on Windows 10/11 and CamWisp APK on Android, connect via USB or Wi-Fi, open the <strong>Camera</strong> tab, and pick your Resolution and Frame Rate independently (such as <code>1080p</code> + <code>60 fps</code> or <code>4K</code> + <code>30 fps</code>). Available modes depend on the lens, encoder, Windows camera backend and receiving app. CamWisp adds no watermark.
</details>

<details>
<summary><strong>Does CamWisp work with OBS Studio, Zoom, Discord, Microsoft Teams, and Google Meet?</strong></summary>
Choose **CamWisp Camera** in the receiving app. Restart the app after registration if the device is missing. Check camera permissions and try 720p30 first. Compatibility varies by app version and camera backend.
</details>

<details>
<summary><strong>Can I use CamWisp over USB with no Wi-Fi or internet connection?</strong></summary>
Yes. CamWisp is offline-first and requires zero internet access. Enable <strong>USB Debugging</strong> on Android and connect a USB data cable; CamWisp automatically forwards <code>adb reverse tcp:48721 tcp:48721</code> for wired video and audio.
</details>

<details>
<summary><strong>How do I use my Android phone's microphone in Zoom, Discord, or OBS?</strong></summary>
CamWisp Camera provides video. Windows will not list a separate CamWisp microphone. To use a headset directly, select it in your call app. For phone audio or processed PC audio, install a virtual audio cable such as <a href="https://vb-audio.com/Cable/">VB-CABLE</a> and reopen CamWisp and your call app.

1. Open <strong>Audio</strong> (Ctrl+5). Choose Phone and enable <strong>Stream phone microphone</strong>, or choose <strong>PC microphone</strong> and select an active input. Use <strong>Refresh</strong> after connecting a device, then press <strong>Start microphone</strong>. This selection lasts for the current app session.
2. Check the level meter. Under <strong>Destination</strong>, select <code>CABLE Input</code>.
3. In the call app, choose <code>CABLE Output</code> as the microphone. Keep your headphones as the speaker output to avoid feeding the call back into itself.

</details>

<details>
<summary><strong>Does CamWisp collect analytics or send video to any cloud server?</strong></summary>
Never. All H.264 decoding, 3D LUT color grading, auto-framing, portrait blur, and virtual camera streaming execute 100% locally on your LAN or USB cable. The optional update check contacts GitHub without sending media.
</details>

---

## Documentation & Troubleshooting

- **Docs**: [Architecture](docs/architecture.md) · [Platform Support](docs/platform-support.md) · [Pro & Labs Features](docs/pro-features.md) · [Benchmarks](docs/benchmarks.md) · [Motion Ad Script](docs/motion-ad-script.md) · [v1.6.1 Plan](docs/v1.6.1-plan.md) · [Distribution & Signing](docs/DISTRIBUTION.md) · [Code of Conduct](CODE_OF_CONDUCT.md) · [LLMs Index](llms.txt) · [Changelog](CHANGELOG.md)
- **Start in phone mode on Windows**: Run `camwisp.exe --phone` to skip the input picker. Your saved pairing and streaming preferences still apply.
- **CLI & Agent Diagnostics**: Run `camwisp.exe --help`, `camwisp.exe --version --json`, or `camwisp.exe --status --json` (read-only; exits `0`, `1`, or `2`). Check virtual camera registration with `phonecam-vcam-register.exe --status --json` (exits `0` when enumerable, `1` when missing).
- **Wi-Fi discovery fails**: Ensure PC and phone share the same subnet (guest Wi-Fi / client isolation blocks UDP `48720` and TCP `48721`), allow `camwisp.exe` on Private networks in Windows Firewall, or scan the QR code directly.
- **USB not detected**: Enable **Developer options -> USB debugging** on Android and accept the RSA authorization prompt on the phone screen.
- **Camera missing in Zoom/OBS/Discord**: Run `phonecam-vcam-register.exe --status` from an Administrator terminal (or run `phonecam-vcam-register.exe --register` to auto-register the Windows 11 MF or Windows 10 DirectShow backend).
- **Port conflict (`48721`)**: Override the listening port via `$env:CAMWISP_PORT = "48791"` (legacy `$env:PHONECAM_PORT` also works).

---

## Naming & Compatibility

CamWisp was formerly named PhoneCam. User-facing names use **CamWisp**, while selected internal identifiers remain `phonecam-*` to preserve existing upgrades, pairings, and virtual camera registrations.

| Surface | Canonical | Legacy / Compatibility |
| --- | --- | --- |
| Desktop binary & camera | `camwisp.exe`, `CamWisp Camera` | — |
| Environment variables | `CAMWISP_*` (e.g. `CAMWISP_PORT`) | `PHONECAM_*` (still supported) |
| Registrar executable | `phonecam-vcam-register.exe` | Kept for existing uninstallers/shortcuts |
| Rust crates & Android ID | `phonecam-*`, `com.phonecam.camera` | Preserved for API and APK signing lineage |
| Windows paths & registry | `%APPDATA%\CamWisp` (fresh installs) | `%APPDATA%\PhoneCam` (upgrades), `C:\ProgramData\PhoneCam\framebuffer-v2.bin`, `HKLM\Software\PhoneCam` |

---

## Contributing & License

Contributions, bug reports, and platform PRs are welcome — see [CONTRIBUTING.md](CONTRIBUTING.md), [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md), [docs/DISTRIBUTION.md](docs/DISTRIBUTION.md), and [CHANGELOG.md](CHANGELOG.md). Commits follow [Conventional Commits](https://www.conventionalcommits.org/).

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE) at your option (see [LICENSE](LICENSE)).

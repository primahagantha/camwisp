<img src="assets/camwisp.svg" width="72" height="72" alt="CamWisp" />

# CamWisp

**Your phone. Your webcam. Effortlessly.**

**CamWisp** turns your Android phone or Windows webcam into a free, open-source **CamWisp Camera** feed for OBS Studio, Zoom, Microsoft Teams, Discord, and Google Meet. Connect over USB or Wi-Fi with zero watermark and zero cloud account.

Mount your phone once. Change focus, switch lenses, and frame your shot from the PC. Or open an existing Windows webcam, check your shot privately, and apply the same local Studio effects before anyone sees you. Your video stays on your devices until you share it through a calling or streaming app.

[Get both apps](https://github.com/primahagantha/camwisp/releases/latest) · [Interactive walkthrough](https://primahagantha.github.io/camwisp/) · [Setup and recovery](https://primahagantha.github.io/camwisp/docs.html) · [Benchmarks](#benchmark-camwisp-on-your-pc) · [Build from source](#building-from-source)

**1.9.0** · Windows 10/11 x64, Android 10+, experimental Linux x64 · Formerly PhoneCam · [Changes and known limits](CHANGELOG.md)

<p align="center">
  <a href="assets/camwisp-desktop.png"><img src="assets/camwisp-desktop.png" width="66%" alt="CamWisp Windows camera settings and pairing controls"></a>
  <a href="assets/camwisp-android.png"><img src="assets/camwisp-android.png" width="30%" alt="CamWisp Android pairing over Wi-Fi or USB"></a>
</p>

Windows desktop UI in offline mode and Android 16 in BlueStacks. [View Android camera controls](assets/camwisp-android-camera.png).

### What changed in 1.9.0

- **One Studio for phone and webcam.** Preview an Android phone, physical webcam, or compatible virtual source privately (**Start preview**), then click **Turn output on**. Webcam mode now shares full output parity: registration status, **Register Virtual Camera** repair, persistent error alerts, tray status, aspect-preserving scaling, and live mirror/rotation updates.
- **Resilient capture and recovery.** Cancellable Media Foundation async capture stops cleanly when a driver stalls. Compatible virtual sources denied by Media Foundation (such as DroidCam) fall back to video-only DirectShow, and format rollbacks keep manual driver values. On Android, SPS/PPS-only codec config caching stops stale IDR replay, and monotonic framebus watchdogs guard both direct NV12 and Studio FX paths.
- **Readable Studio UI and HUD.** Full-width Studio status card with short AI engine badges (`ONNX DirectML`, `ONNX CPU`, `Pure-Rust`), unwrapped custom `.cube` LUT names, dual-tone rule-of-thirds grid, and high-contrast overlay chips tested against bright video backgrounds.
- **Lighter local AI and safer gestures.** Idle vision sessions and Studio buffers release after 10 seconds idle. Strict ONNX tensor checks and fingertip-contact verification cut false `Pinch / OK` triggers. **Practice only** blocks live Studio 16 commands in both modes.
- **Battery alerts and hardened upgrades.** Android discharge warnings appear at **20%, 15%, 10%, and 5%** with one-time Windows tray notifications (paused while charging, never in shared video). In-place Windows upgrades preserve existing paths and stop loudly if extraction or registration fails.

### Why people switch to CamWisp

| Common friction in webcam tools | What CamWisp does |
| --- | --- |
| Watermarks, time limits, or paid HD unlocks | Free and dual-licensed (MIT / Apache-2.0) with no watermark |
| Cloud accounts or telemetry | Local-only TLS 1.3 transport and offline pairing |
| Separate app for USB vs Wi-Fi | Same encrypted TCP `48721` pipeline over USB ADB reverse or LAN Wi-Fi |
| Separate workflow for phone vs PC webcam | One **Studio (Ctrl+6)** desk for Android phones, webcams, and virtual sources |

### Webcam input on Windows

Open **Webcam list** and select **Start preview** to check your framing privately. Choose **Turn output on** before selecting **CamWisp Camera** in a call. Separate **Mirror preview** and **Mirror output** controls let you keep text readable for viewers. Crop digitally, pan inside the sensor frame, pick an aspect ratio, save the view per camera, and use **F11** for full screen (**Esc** to leave). **Stop camera** releases the source; press **Ctrl+B** to hide the side panel. See [Webcam controls and troubleshooting](docs/windows-camera.md).

CamWisp shows connection changes for phones and webcams. A webcam counts as connected once its first frame arrives. CamWisp requests NV12 first, then YUY2, with a video-only DirectShow compatibility fallback when Media Foundation denies access to a compatible virtual source. Webcam inputs are video-only; pair them with **Audio (Ctrl+5)** for your PC microphone. Physical webcam and NVIDIA Broadcast compatibility vary by driver and still need live testing on your hardware. Avoid routing **CamWisp Camera** back into the selected source.

### Android pairing and camera stability

If your picture trails your movements, try **Auto** or start at **720p30**. Manual resolution remains available. Software encoding at 1080p can add delay, and a 30 fps setting does not guarantee continuous delivery during lens changes. Physical camera switches may take longer than 500 ms. Studio 16 can mistake a swipe for a held palm. [Compare USB and Wi-Fi locally](docs/performance-1.8.1.md).

When streaming from Android, the desktop preview warns you at **20%, 15%, 10%, and 5%** battery. Windows also shows a tray notification when system settings allow it. Alerts pause while the phone reports charging and stay out of shared video. Optional microphone permission is requested separately before a session.

The pairing screen offers **Use phone camera** to open CamWisp or find it on GitHub. Return to **Back to pairing** and scan inside CamWisp to connect. The public QR carries no pairing data. The private QR works offline.

## First call

1. Install the Windows x64 desktop app (**CamWisp-Setup-1.9.0.exe**) and register **CamWisp Camera**. Install the companion APK on Android 10 or later. TLS 1.3 is required.
2. On Wi-Fi, scan the desktop QR inside CamWisp and approve the matching code on your PC. For USB, use a data cable, enable USB debugging, and authorize only your own computer. Choose **Connect via USB**, then tap **Connect** on the phone. If the prompt is missing, update both apps and choose **Retry USB**.
3. Select **Start Streaming** once (or **Turn output on** for webcam input). If the desktop says **Preview only**, **Driver missing**, or **Output error**, open **Output** or click **Register Virtual Camera**. Select **CamWisp Camera** in your calling app, move your hand, and verify that the picture changes there.

Start at 720p30. Higher frame rates depend on the encoder, Windows camera backend, and receiving app. For phone audio or processed PC audio in a call, use a separate route such as VB-Cable. Linux support, hand gestures, face tracking, and background replacement are experimental.

> [!NOTE]
> **Windows 10 & Linux status.** Windows 11 Media Foundation and DirectShow DLL loading/recovery were tested with synthetic frames on Windows 11; live Windows 10 DirectShow VM verification is deferred until reports arrive. Linux CI builds and tests pass, but full Linux camera sessions still need hardware testing: [report your results](https://github.com/primahagantha/camwisp/issues/new) with your distribution, CPU architecture, connection type, and video app. Leave out pairing codes, logs with secrets, and personal footage.
>
> **Desktop ARM support is coming soon.** Native ARM desktop builds are planned. Android ARM devices already ship APKs.

### Audio & Studio

**Use your phone for video and your PC microphone for audio.** Open **Audio (Ctrl+5)**, choose Phone or PC microphone, and check the 16-segment LED level meter before your call. On Windows, try echo cancellation for the PC mic, pick a voice preset, or adjust noise reduction, room tails, bass, presence, and gain. Processed audio still requires a virtual cable for calling apps.

[![Audio tab with PC microphone, five presets and a level meter](assets/camwisp-audio-preview.png)](assets/camwisp-audio-preview.png)

**Studio (Ctrl+6)** groups color grading, virtual backgrounds, framing, AR overlays, and gestures. CamWisp includes optional D3D11 H.264 decoding (`CAMWISP_D3D11=1`), bounded parallel LUT and background composition (up to 4 threads), and local AI engines (`ONNX DirectML`, `ONNX CPU`, or pure-Rust fallback). Unused vision models and Studio buffers reclaim memory automatically after 10 seconds idle.

### Vision Studio (experimental)

Select **Studio 16** in the hand gesture controls. It keeps the ten poses below and adds six commands using local hand landmark models. Start moving before the static pose triggers, then hold the end position for confirmation. Move at least 14% of the source width or height. Directions use the unmirrored source. Lower both hands out of view between commands. **Practice only** mode blocks live Studio 16 commands in both phone and webcam modes so you can test poses safely.

| Action | Gesture |
| --- | --- |
| Wider / closer | Swipe a V left / right for the previous / next zoom level. |
| Adjust zoom | Slide an OK pinch up or down. Distance sets the size of one adjustment. |
| Group framing | Hold both palms open and apart with face tracking on. |
| Follow a presenter | With face tracking and YuNet, raise four fingers with the thumb folded next to one face. Similar distances cancel selection. |
| Object focus | Enable Android person focus in Auto. Point horizontally just short of the object. CamWisp requests a focus region beyond the tip for three seconds, then returns to face metering. |

Presenter tracking uses position and overlap. After about 1.1 seconds without a match, automatic selection resumes. The camera decides whether it can focus at the requested point. A Windows webcam uses its driver for focus.

### Recover the full picture

After a zoom gesture, check the confirmation above the preview. **Reset view** centers the frame, clears the tracking lock, and requests 1x phone zoom. If your hand is outside the shot, use the button instead of stepping back. In full screen, move the pointer to the upper right. With gestures enabled, hold **Shaka** (thumb and pinky extended) for a hands-free reset. Tracking can follow you again afterwards. Mirror and rotation stay as selected.

**Auto-rotate with phone** follows portrait and landscape on new profiles. Picking a manual angle locks the orientation. Turn auto-rotate back on to resume following the phone.

### Studio 10 gesture guide

Turn on **Hand gestures** to use the default Studio 10 set. Hold a pose beside your face for at least half a second, then lower your hand. In Studio 16 allow a full second on startup. A palm near the frame edge needs an additional 200 ms. On Windows webcam input, the source app controls optical zoom and focus.

| Pose | Action |
| --- | --- |
| Open palm | Lock or unlock face tracking when enabled |
| V sign or thumbs up | Toggle 1x and 2x |
| Shaka | Reset framing |
| Index | 1.5x |
| OK | 2.2x detail (fingertip-contact checked to reduce crossed-hand false triggers) |
| Fist | Return to 1x and unlock |
| Three fingers | 1.25x |
| Thumb, index, and little finger | 1.75x |
| Index and little finger | Request Android autofocus |

The last four poses require the local hand landmark models. Studio 10 reads the full incoming frame before zoom. You can signal outside the visible crop if your hand is still inside the source camera view. Lower the source camera zoom first if necessary. The pointer effect pauses commands. Existing profiles retain their chosen set.

### Setup and updates

Wi-Fi and Windows cameras work without ADB. For a USB phone, select **Android USB tools** during installation or use your installed platform tools. **Check USB** starts a manual check. Automatic USB monitoring is off by default, including after upgrading from 1.6.6. Re-enable it in Setup if desired.

Open **About** to see the installed version, project repository, and release notes. A GitHub check runs on request or once per launch if you opt in. On Windows, stop video before choosing **Download and run setup**. CamWisp checks the release asset size and SHA-256 against GitHub metadata before opening the installer. Approve the Windows prompt, then quit CamWisp from the tray before continuing Setup. Releases also include SPDX SBOM and build provenance attestations. These checks verify integrity and CI origin rather than a commercial Authenticode signature.

## Benchmark CamWisp on your PC

At 30 fps a new frame is due every **33.33 ms**. At 60 fps the interval is **16.67 ms**. These are frame interval budgets, not measured glass-to-glass latency.

Synthetic CPU microbenchmarks on **CamWisp 1.9.0** (`--locked --release`, median of 3 runs, synthetic deterministic frames, Intel Core i5-12500H, 16 logical cores, Windows 11 x64). In 1.9.0, 1080p LUT, Auto-Framing crop, and Portrait Bokeh share a bounded Rayon worker pool (`min(cores - 1, 4)` threads); conversion and pure-Rust detectors remain single-threaded.

![CamWisp 1.9.0 synthetic CPU frame costs](assets/benchmarks-v1.9.0.svg)

| Workload | Synthetic size | v1.6.4 baseline | **v1.9.0 median (3 runs)** | Notes |
| --- | --- | ---: | ---: | --- |
| `write_planes_nv12` | 1080p | 0.20 ms | **0.16 ms** | Direct I420 -> NV12 (FX off) |
| `GestureDetector CoreThree` | 320x180 | p50 0.302 / p95 0.409 ms | **p50 0.418 / p95 0.530 ms** | Pure-Rust fallback |
| `FaceDetector` | 320x180 | p50 0.315 / p95 0.425 ms | **p50 0.436 / p95 0.581 ms** | Pure-Rust fallback |
| `bgra_to_nv12` | 1080p | 0.88 ms | **1.05 ms** | FX on -> framebus |
| `nv12 + bgra (preview on)` | 1080p | 1.60 ms | **1.31 ms** | Combined FX-off path |
| `apply_lut_with_strength (1.0)` | 1080p | 8.25 ms | **2.60 ms** | Bounded worker pool (up to 4 threads) |
| `apply_lut_with_strength (0.5)` | 1080p | 8.09 ms | **3.45 ms** | Bounded worker pool (up to 4 threads) |
| `LUT WarmStudio (1.0)` | 1080p | p50 6.440 / p95 8.908 ms | **p50 2.568 / p95 3.354 ms** | Bounded worker pool (up to 4 threads) |
| `AutoFraming crop (1.5x)` | 1080p | p50 9.176 / p95 11.406 ms | **p50 3.711 / p95 4.984 ms** | Bounded worker pool (up to 4 threads) |
| `reuse-buffers` | 720p -> 1080p | 5.79 ms | **7.16 ms** | NV12 write + scale + BGRA write |
| `PortraitBokeh + Matte` | 1080p | p50 51.906 / p95 59.302 ms | **p50 30.009 / p95 34.220 ms** | Pool helps ~42%, p95 still >33.33 ms; use Eco preview for steady 30/60 fps |

Reproduce these synthetic benchmarks locally with Rust installed (no phone or camera required):

```sh
cargo run --locked --release -p phonecam-media --example publish_bench
cargo run --locked --release -p phonecam-media --example vision_bench
```

Run each example three times on the same power plan and compare the middle run. For live video, measure first preview, steady FPS, and lens-switch gaps separately on USB and Wi-Fi, and keep personal device results private.

[How to read the benchmark](https://primahagantha.github.io/camwisp/docs.html#benchmarks) · [Camera measurement protocol](docs/performance-1.8.1.md) · [Microphone setup](https://primahagantha.github.io/camwisp/docs.html#audio-input)

## Local controls

These features are experimental. Availability depends on the camera, models, and installed version.

| Task | Desktop control | What to expect |
| --- | --- | --- |
| Keep a tripod shot steady | Turn off Face Tracking and enable Focus on person | Supported lenses meter the primary face. Manual focus takes priority. |
| Present a product | Turn off Meter face exposure | The camera can focus on you without using your face for exposure. |
| Point at a detail | 2D AR Overlays -> Finger pointer | Raise one index finger and fold the others. The ring is visible in the call. Gesture commands pause. |
| Replace the room | Virtual Background -> Image or Green Key | Enable cover-on-loss for stricter privacy. Release packages use the upstream segmentation model; check hair and motion before going live. |
| Follow a presenter | Face Tracking | Hold an open palm for 0.5 seconds to lock the crop. Lower your hand before repeating. |

Practice a pose with one hand. The existing profile stays active until five samples register. Use **Cancel practice** or hold a fist for half a second with hand landmarks enabled to discard an incomplete session. Face accessories and the pointer need the corresponding local landmark models. Visors are decorative. Neither the visor nor a virtual background guarantees privacy.

- Switch lenses, adjust exposure, and set white balance on supported devices.
- Two-hand zoom works with All Six and unlocked Face Tracking when face and hand models are available (tested on synthetic landmarks).
- Gestures start off. Use V for zoom and shaka to reset. All Six adds index for 1.5x, pinch for 2.2x, and thumbs up for zoom.
- Use a color LUT or background effect and check the result in the receiving app before joining a meeting. Background masking can miss details.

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

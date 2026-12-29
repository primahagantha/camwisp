<img src="assets/camwisp.svg" width="72" height="72" alt="CamWisp" />

# CamWisp · Android webcam for Windows

**Your phone. Your webcam. Effortlessly.**

**CamWisp** turns your Android phone into a free, open-source webcam for Windows 10 and 11. Connect over USB or Wi-Fi and select **CamWisp Camera** in OBS Studio, Zoom, Microsoft Teams or Google Meet. No watermark or cloud account.

Mount your phone once. Change focus, switch lenses and frame your shot from the PC. Your video stays on your devices until you share it through a calling or streaming app.

[Get both apps](https://github.com/primahagantha/camwisp/releases/latest) · [Setup and recovery](https://primahagantha.github.io/camwisp/docs.html) · [Build from source](#building-from-source)

**1.8.1** · Formerly PhoneCam. See the [changes and known limits](CHANGELOG.md).

<p align="center">
  <a href="assets/camwisp-desktop.png"><img src="assets/camwisp-desktop.png" width="66%" alt="CamWisp Windows camera settings and pairing controls"></a>
  <a href="assets/camwisp-android.png"><img src="assets/camwisp-android.png" width="30%" alt="CamWisp Android pairing over Wi-Fi or USB"></a>
</p>

Windows desktop UI in offline mode and Android 16 in BlueStacks. [View Android camera controls](assets/camwisp-android-camera.png).

### Webcam input · 1.9.0 preview

On Windows, open **Webcam list** and select **Start preview** to check your framing privately. Choose **Turn output on** before selecting **CamWisp Camera** in a call. The two mirror controls let you keep text readable for viewers. Use **F11** to enter full screen and **Esc** to leave. See [Webcam controls and troubleshooting](docs/windows-camera.md).

CamWisp shows connection changes for phones and webcams. A webcam counts as connected once its first frame arrives.

When using an Android phone as the source, the desktop preview warns you at **20%, 15%, 10% and 5%** battery. Windows also shows a tray notification when system settings allow it. Alerts pause while the phone reports charging and stay out of the shared video.

### 1.8.1 · Camera stability

If your picture trails your movements, try **Auto** or start at 720p30. Manual resolution remains available. Software encoding at 1080p can add delay. A 30 fps setting does not guarantee continuous delivery during lens changes. Physical camera switches may take longer than 500 ms. Studio 16 can mistake a swipe for a held palm. [Compare USB and Wi-Fi locally](docs/performance-1.8.1.md).

The pairing screen now offers **Use phone camera** to open CamWisp or find it on GitHub. Return to **Back to pairing** and scan inside CamWisp to connect. The public QR carries no pairing data. The private QR works offline.

## First call

1. Install the Windows x64 desktop app and register the virtual camera. Install the companion APK on Android 10 or later. TLS 1.3 is required.
2. On Wi-Fi, scan the desktop QR and approve the matching code on your PC. For USB, use a data cable, enable USB debugging and authorize only your own computer. Choose **Connect via USB**, then tap **Connect** on the phone. If the prompt is missing, update both apps and choose **Retry USB**.
3. Select **Start Streaming** once. If the desktop says **Preview only**, enable the virtual camera under **Output**. Select **CamWisp Camera** in the receiving app. Move your hand and verify that the picture changes there.

Start at 720p30. Higher frame rates depend on the encoder, Windows camera backend and receiving app. For phone audio in a call use a separate route such as VB-Cable. Linux support, hand gestures, face tracking and background replacement are experimental.

> [!NOTE]
> **Linux needs real-world testing.** CI builds and tests the code, but we haven't tested a full camera session on Linux hardware yet. Please [report your results](https://github.com/primahagantha/camwisp/issues/new) with your distribution, CPU architecture, connection type and video app. Leave out pairing codes, logs with secrets and personal footage.
>
> **Desktop ARM support is coming soon.** Native ARM desktop builds are planned. Android ARM devices already have an APK.

### Webcam input · 1.8.1 (experimental)

In the **1.8.1 release**, open the Windows desktop app and choose **Start camera** beside a webcam or a virtual camera such as NVIDIA Broadcast. Select **CamWisp Camera** in the receiving app. **Stop camera** returns to the input list. To use Android, choose **Connect phone**. When switching from Android, disconnect the phone and select **Switch input**. Webcam inputs are video-only and require a compatible Media Foundation source.

Use **Ctrl+B** to hide the panel and **F11** for full-screen video. **Esc** returns to the studio. **Appearance** previews an accent color and interface font before saving.

 CamWisp requests NV12 first, then YUY2. MJPEG webcams need a Windows Media Foundation decoder that can supply one of these formats. Saved desktop effects apply. Physical webcam and NVIDIA Broadcast compatibility still need live testing. Avoid routing CamWisp Camera back into the selected source.

### Introduced in 1.8.0 · Performance

**Use your phone for video and your PC microphone for audio.** Open **Audio** (Ctrl+5), choose Phone or PC microphone and check the level before your call. On Windows, try echo cancellation for the PC mic. Select a voice preset or adjust noise reduction, room tails, bass, presence and gain. Processed audio still requires a virtual cable for calling apps.

[![Audio tab with PC microphone, five presets and a level meter](assets/camwisp-audio-preview.png)](assets/camwisp-audio-preview.png)

**Studio** (Ctrl+6) groups color and vision controls. CamWisp also includes optional D3D11 H.264 decoding, parallel LUT processing and an updated speech detector. [Setup, benchmarks and test limits](docs/performance-1.8.md).

### Vision Studio (experimental)

Select **Studio 16** in the hand gesture controls. It keeps the ten poses below and adds six commands with the local hand landmark models. Start moving before the static pose triggers, then hold the end position for confirmation. Move at least 14% of the source width or height. Directions use the unmirrored source. Lower both hands out of view between commands.

| Action | Gesture |
| --- | --- |
| Wider / closer | Swipe a V left / right for the previous / next zoom level. |
| Adjust zoom | Slide an OK pinch up or down. Distance sets the size of one adjustment. |
| Group framing | Hold both palms open and apart with face tracking on. |
| Follow a presenter | With face tracking and YuNet, raise four fingers with the thumb folded next to one face. Similar distances cancel selection. |
| Object focus | Enable Android person focus in Auto. Point horizontally just short of the object. CamWisp requests a focus region beyond the tip for three seconds, then returns to face metering. |

Presenter tracking uses position and overlap. After about 1.1 seconds without a match, automatic selection resumes. The camera decides whether it can focus at the requested point. A Windows webcam uses its driver for focus.

### Recover the full picture

After a zoom gesture, check the confirmation above the preview. **Reset view** centers the frame, clears the tracking lock and requests 1× phone zoom. If your hand is outside the shot, use the button instead of stepping back. In full screen, move the pointer to the upper right. With gestures enabled, hold **Shaka** (thumb and pinky extended) for a hands-free reset. Tracking can follow you again afterwards. Mirror and rotation stay as selected.

**Auto-rotate with phone** follows portrait and landscape on new profiles. Picking a manual angle locks the orientation. Turn auto-rotate back on to resume following the phone. [Measure preview performance locally](docs/performance-1.8.1.md).

### Studio 10 gesture guide

Turn on **Hand gestures** to use the default Studio 10 set. Hold a pose beside your face for at least half a second, then lower your hand. In Studio 16 allow a full second on startup. A palm near the frame edge needs an additional 200 ms. The illustrated guide shows each finger position. On Windows webcam input, the source app controls optical zoom and focus.

| Pose | Action |
| --- | --- |
| Open palm | Lock or unlock face tracking when enabled |
| V sign or thumbs up | Toggle 1× and 2× |
| Shaka | Reset framing |
| Index | 1.5× |
| OK | 2.2× detail |
| Fist | Return to 1× and unlock |
| Three fingers | 1.25× |
| Thumb, index and little finger | 1.75× |
| Index and little finger | Request Android autofocus |

The last four poses require the local hand landmark models. Studio 10 reads the full incoming frame before zoom. You can signal outside the visible crop if your hand is still inside the source camera view. Lower the source camera zoom first if necessary. The pointer effect pauses commands. Existing profiles retain their chosen set.

### Setup and updates

Wi-Fi and Windows cameras work without ADB. For a USB phone, select **Android USB tools** during installation or use your installed platform tools. **Check USB** starts a manual check. Automatic USB monitoring is off by default, including after upgrading from 1.6.6. Re-enable it in Setup if desired.

Open **About** to see the installed version, project repository and release notes. A GitHub check runs on request or once per launch if you opt in. On Windows, stop video before choosing **Download and run setup**. CamWisp checks the release asset size and SHA-256 against GitHub metadata before opening the installer. Approve the Windows prompt, then quit CamWisp from the tray before continuing Setup. This check does not authenticate a publisher signature.

## Benchmark CamWisp on your PC

The **1.8.1** benchmark suite measures CPU conversion and Studio effects separately from the live camera. At 30 fps a new frame is due every **33.33 ms**. At 60 fps the interval is **16.67 ms**. These are frame budgets, not measured latency.

From the repository root, run the synthetic benchmarks locally with Rust installed.

```sh
cargo run --locked --release -p phonecam-media --example publish_bench
cargo run --locked --release -p phonecam-media --example vision_bench
```

Compare the same resolution and effect across three runs. For live video, measure first preview, steady FPS and lens-switch gaps separately on USB and Wi-Fi. Keep all results private.

[How to read the benchmark](https://primahagantha.github.io/camwisp/docs.html#benchmarks) · [Camera measurement protocol](docs/performance-1.8.1.md) · [Microphone setup](https://primahagantha.github.io/camwisp/docs.html#audio-input)

## Local controls

These features are experimental. Availability depends on the camera, models and installed version.

| Task | Desktop control | What to expect |
| --- | --- | --- |
| Keep a tripod shot steady | Turn off Face Tracking and enable Focus on person | Supported lenses meter the primary face. Manual focus takes priority. |
| Present a product | Turn off Meter face exposure | The camera can focus on you without using your face for exposure. |
| Point at a detail | 2D AR Overlays → Finger pointer | Raise one index finger and fold the others. The ring is visible in the call. Gesture commands pause. |
| Replace the room | Virtual Background → Image or Green Key | Enable full cover on mask loss. Check hair and fast movement before going live. |
| Follow a presenter | Face Tracking | Hold an open palm for 0.5 seconds to lock the crop. Lower your hand before repeating. |

Practice a pose with one hand. The existing profile stays active until five samples register. Use **Cancel practice** or hold a fist for half a second with hand landmarks enabled to discard an incomplete session.

Face accessories and the pointer need the corresponding local landmark models. Visors are decorative. Neither the visor nor a virtual background guarantees privacy.


- Switch lenses, adjust exposure and set white balance on supported devices.
- Development builds also support two-hand zoom with All Six and unlocked Face Tracking. With one face in view, point both index fingers up and thumbs inward for half a second. Move your hands apart to zoom in or together to zoom out. Lower both hands before the next command. This needs face and hand models and has only been tested on synthetic landmarks.
- Gestures start off. Use V for zoom and shaka to reset. All Six adds index for 1.5×, pinch for 2.2× and thumbs up for zoom.
- Use a colour LUT or background effect and check the result in the receiving app before joining a meeting. Background masking can miss details.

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

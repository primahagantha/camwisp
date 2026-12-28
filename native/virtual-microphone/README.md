# CamWisp Audio for Windows 11 x64

This is an unsigned WaveRT development package. It is excluded from the CamWisp installer. Building it leaves Windows devices, signing policy and default routing unchanged. Do not install this package on a daily-use PC.

## Build locally

Use Visual Studio 2022 C++ tools, Windows SDK 10.0.26100.0, Python 3.10+, Git and the extracted Microsoft.Windows.WDK.x64 10.0.26100.6584 NuGet package. From the repository root run

```powershell
git clone --filter=blob:none --no-checkout https://github.com/microsoft/Windows-driver-samples target/driver-samples
git -C target/driver-samples checkout --detach bc620750290b6bd463a8168ade5e54255ab9cac7
./native/virtual-microphone/build-local.ps1 -Samples target/driver-samples -Kit target/wdk181/c
```

The build exports a pinned [Microsoft SimpleAudioSample](https://github.com/microsoft/Windows-driver-samples/tree/bc620750290b6bd463a8168ade5e54255ab9cac7/audio/simpleaudiosample) under its own MS-PL license in the local output directory. Keep the license with the generated sources. The package subdirectory contains the INF, SYS and unsigned catalog. InfVerif and Inf2Cat check package structure. They cannot establish that the Windows audio engine can load or stream from it.

## Audio path

The adapter exposes a render side for CamWisp Send and a capture side for CamWisp Audio. Windows can localize the endpoint labels. Both require explicit selection. Use a different physical input or the phone as source. The desktop still supports an existing virtual cable.

The Windows shared mixer must convert the source to 48 kHz stereo PCM16. The adapter expands each channel to PCM32 at the same rate for capture. Both streams must run. A per-adapter lock protects a 40 ms FIFO that drops expired or excess frames and fills underruns with silence. Both endpoints share mute. The bridge has no file sink, tone source, network service or private IOCTL. CaptureQueue.h remains an independent mono block experiment.

## Validation before distribution

```powershell
cmake -S native/virtual-microphone -B target/audio-queue
cmake --build target/audio-queue --config Release
ctest --test-dir target/audio-queue -C Release --output-on-failure
```

Require hardware dashboard signing, an isolated Windows test machine, Driver Verifier, HLK audio and power tests, and explicit installation approval. Check enumeration with Secure Boot and memory integrity enabled. Confirm display names, shared format conversion, software volume, mute and protected-content silence, no automatic feedback, two call clients, clock drift, sleep, hot removal, upgrades and rollback. Keep setup integration blocked until these checks pass.

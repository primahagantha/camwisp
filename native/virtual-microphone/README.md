# CamWisp Audio · endpoint prototype

This directory contains a testable audio queue. It does not install a recording device. No camera registrar, INF, production setup or signing task references this prototype.

## Endpoint contract

- One render endpoint named CamWisp Send and one capture endpoint named Microphone (CamWisp Audio). Neither should change the Windows default device. Exclude the capture endpoint from automatic source selection to avoid feedback.
- Route one explicitly selected source through the existing local voice chain. Submit mono signed PCM16 at 48 kHz to the render endpoint. The Windows shared audio engine or a tested adapter must resample the 16 kHz path before submission.
- A serialized owner moves one 10 ms block per period. The queue is fixed in size. Drop the oldest block on overflow. Silence on underrun, on clock reversal, or when queued data reaches 40 ms. Reset on stop, mute, source change, disconnect, sleep or user switch.
- The prototype assumes a single owner. It is not safe to share this object directly across threads or expose it as shared memory. A WaveRT adapter needs per-session isolation, nonpaged storage, synchronization, clock and position handling, format negotiation, stream teardown and power management.
- Require a signed driver package and explicit installation. Validate clean installation, upgrade, rollback and removal on Windows 10 and 11, with Secure Boot and memory integrity enabled. Never modify signing policy. Keep the existing cable route available when the endpoint is absent.

## Offline queue checks

Run from the repository root with CMake and a C++17 compiler.

```sh
cmake -S native/virtual-microphone -B target/audio-queue
cmake --build target/audio-queue --config Release
ctest --test-dir target/audio-queue -C Release --output-on-failure
```

Before integration, check simultaneous call clients, device hot removal, exclusive-mode contention, default device changes, mute leakage and drift against synthetic reference audio. A queue test alone cannot validate an OS endpoint.

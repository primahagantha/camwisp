# CamWisp 1.8.1 preview measurements

A front camera supplied 30 fps AVC at a requested 4 Mbps to a Windows GPUI test receiver with ONNX CPU, Studio 16 and auto-framing. The Android hardware encoder did not advertise usable AVC on this phone. All four runs used c2.android.avc.encoder. The large delay was already visible at encoder output. These are two development configurations at **different resolutions**, one short run each. They do not isolate the speed of the transpose or establish a release-to-release gain.

| Link and mode | Frames | Preview age p50 / p95 ms | Encoder output age p50 ms | Frame interval p95 ms | Rotation range ms | Mirror range ms |
|---|---:|---:|---:|---:|---:|---:|
| USB 1080p | 308 | 903.9 / 956.2 | 874.6 | 54 | 32–48 | 35–75 |
| Wi-Fi 1080p | 309 | 862.7 / 900.1 | 827.3 | 72 | 38–50 | 35–72 |
| USB Auto 720p | 305 | 133.1 / 147.3 | 110.0 | 47 | 32–59 | 43–45 |
| Wi-Fi Auto 720p | 304 | 132.7 / 150.9 | 109.1 | 49 | 21–41 | 28–53 |

1.8.0 measured local orientation changes only. There is no comparable timestamp baseline. These timings end at GPUI image submission and exclude display scanout. A fast mirror change can still show an old camera frame. No estimate of gesture accuracy, focus quality or sustained thermal performance follows from these data.

## Repeat with an instrumented test build

1. Use a separate Android test package, isolated desktop profile and test port. Disable virtual camera publication and recording. Test the same scene, front lens and settings for both resolutions. Record the chosen codec and actual negotiated mode. For USB check the loopback peer. For Wi-Fi check a LAN peer and no reverse tunnel on the test port. USB timing control may remain connected.
2. Before and after each run, sample phone wall time 32 times over a persistent USB shell. Select the shortest round trip. Write RTT in microseconds and desktop midpoint minus phone time in microseconds to PREFIX-clock1.txt and PREFIX-clock2.txt. Estimated calibration allowance was 9.1–9.3 ms including quantization and offset change. Asymmetric delays and timestamp semantics can add error.
3. Every 15 encoded frames write LABCLK followed by PTS in microseconds, elapsedRealtimeNanos / 1000, nanoTime / 1000 and currentTimeMillis to PREFIX-android-clock.txt. Reject ambiguous timebases. No raw frames, addresses, IDs or pairing fields.
4. Sample elapsed time just before set_preview_in and PC wall time immediately after it. Write space-separated zero-based ordinal, elapsed ms, video PTS us, PC Unix us, rotation, mirror boolean and queue depth to PREFIX-live.log. At indices 10, 45, 80, 115, 150, 185, 220 and 255 alternate a quarter-turn with a mirror toggle, starting with rotation. Collect at least 300 frames. Transform time ends on the first submitted frame carrying the changed property.
5. Run `python scripts/preview_latency.py PREFIX`. The analyzer accepts lab logs only. Production builds omit these probes. It reports nearest-rank percentiles and rejects clock jumps, reordered PTS and missing transforms.

For each release, retain aggregate results and test methodology. Repeat at least three times per link and codec, including a 10-minute warm session, fixed resolution A/B, camera switch, reconnect and a slow consumer. Include CPU, working set, drops, startup and p95 age. Mark unavailable cells explicitly. Do not pool phone models.

## Follow-up for issues #16 and #17

The test APK used a separate application ID. Three front camera runs per transport at 720p30 on the same software AVC device produced the following unpooled measurements. USB was used for timing and test control even on the LAN runs. The Wi-Fi peer was verified with the reverse mapping removed.

| Link | Frames per run | P50 age in ms | P95 age in ms |
|---|---|---|---|
| USB | 304, 304, 304 | 131.7, 129.8, 129.3 | 148.2, 144.8, 140.4 |
| Wi-Fi | 303, 304, 304 | 132.6, 138.4, 128.5 | 163.6, 160.7, 152.4 |

One additional switch run per link submitted 303 frames. Back at frame 36, front at 82, then six alternating requests 85 ms apart starting at frame 125, ending on front. No manual restart. Maximum gaps were 760 ms on USB and 780 ms on Wi-Fi. Each run logged three encoder starts in total. Rapid requests can collapse to the last selection. These results do not establish gapless switching. Hardware AVC and a sustained thermal run still need testing.

The Studio 16 detector now requires 1.35 seconds for an outer-edge palm or thumb and one second of initial observation for a palm. A local replay of 90 clips from imsparsh/gesture-recognition used complete 30-frame train clips 60–89 per label (zero based) for left swipe, right swipe and Stop. With pose_probe --clips, 256 × 256 and 67 ms per frame, false commands across 60 swipe clips went from 11 to 0. Stop produced 19 palm events across 30 clips both times. This is a regression set used during tuning, with no participant split. It cannot establish field accuracy or false commands per hour.

## 1.8.1 candidate · front camera and lens stress

One Windows PC, one Android device, separate debug package, 720p30 software AVC, GPUI release-mode lab receiver, Studio 16 enabled. Virtual camera and audio off. The receiver measured submission to the preview, before display scanout. USB timing control stayed attached during LAN tests, with no lab reverse mapping and the LAN peer checked. Each run starts fresh and includes 1,805 submissions.

At frames 450 through 1210, switch lenses every 40 preview frames. At 1350, submit six alternating requests spaced 85 ms apart. The burst may coalesce. Verify the final front lens, one encoder start, 20 alternating Camera2 callbacks and unchanged video, control and encoder object identities. The first and last FPS windows use frames 30–449 and 1480–1799. Overall FPS includes every pause. The switch metric is the largest inter-preview gap in each 40-frame switch window. Startup includes the test command or tap, connection and first image. Frame age uses calibrated phone video timestamps. Use `python scripts/handoff_bench.py <prefix>` on private lab captures. This analyzer does not control the device or ship in the app.

| Run | Startup ms | Preview fps before / after | Overall fps | Age p50 / p95 ms | Switch gap p50 / p95 ms |
|---|---:|---:|---:|---:|---:|
| USB initial | 1058 | 30.19 / 30.06 | 25.31 | 132.4 / 148.4 | 601 / 634 |
| Wi-Fi initial | 994 | 30.13 / 28.68 | 24.88 | 136.3 / 162.3 | 599 / 644 |
| USB revised, physical rotation | 841 | 28.96 / 30.05 | 25.11 | 132.4 / 149.9 | 600 / 643 |
| Wi-Fi revised | 1049 | 29.86 / 29.89 | 25.18 | 137.6 / 156.8 | 598 / 638 |

All four completed without manual stream restart. On the revised USB run the front camera changed from landscape to portrait at submission 326. A 459 ms gap followed at 338, with a 554 ms gap already present in the video timestamps. A separate USB rotation attempt lost the physical ADB connection and was excluded from timing. The revised Wi-Fi run still had individual gaps up to 149 ms in the first window. These are individual observations, insufficient to attribute differences to the UI wake changes. The [500 ms p95 target](https://github.com/primahagantha/camwisp/issues/18) remains unmet. Test hardware AVC, high-speed fallback, thermal soak, active virtual camera and audio separately before generalizing.

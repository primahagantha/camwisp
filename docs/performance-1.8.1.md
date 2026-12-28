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

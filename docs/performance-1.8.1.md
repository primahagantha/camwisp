# CamWisp 1.8.1 preview measurement protocol

Keep all captures and results offline, including aggregates. Preview submission excludes display scanout.

## Repeat with an instrumented test build

1. Use a separate Android test package, isolated desktop profile and test port. Disable virtual camera publication and recording. Test the same scene, front lens and settings for both resolutions. Record the chosen codec and actual negotiated mode. For USB check the loopback peer. For Wi-Fi check a LAN peer and no reverse tunnel on the test port. USB timing control may remain connected.
2. Before and after each run, sample phone wall time 32 times over a persistent USB shell. Select the shortest round trip. Write RTT in microseconds and desktop midpoint minus phone time in microseconds to PREFIX-clock1.txt and PREFIX-clock2.txt. Estimated calibration allowance was 9.1–9.3 ms including quantization and offset change. Asymmetric delays and timestamp semantics can add error.
3. Every 15 encoded frames write LABCLK followed by PTS in microseconds, elapsedRealtimeNanos / 1000, nanoTime / 1000 and currentTimeMillis to PREFIX-android-clock.txt. Reject ambiguous timebases. No raw frames, addresses, IDs or pairing fields.
4. Sample elapsed time just before set_preview_in and PC wall time immediately after it. Write space-separated zero-based ordinal, elapsed ms, video PTS us, PC Unix us, rotation, mirror boolean and queue depth to PREFIX-live.log. At indices 10, 45, 80, 115, 150, 185, 220 and 255 alternate a quarter-turn with a mirror toggle, starting with rotation. Collect at least 300 frames. Transform time ends on the first submitted frame carrying the changed property.
5. Run `python scripts/preview_latency.py PREFIX`. The analyzer accepts lab logs only. Production builds omit these probes. It reports nearest-rank percentiles and rejects clock jumps, reordered PTS and missing transforms.

For each release, privately retain aggregate results and test methodology. Repeat at least three times per link and codec, including a 10-minute warm session, fixed resolution A/B, camera switch, reconnect and a slow consumer. Include CPU, working set, drops, startup and p95 age. Mark unavailable cells explicitly. Do not pool phone models.

## Lens stress protocol

Start on the front lens. At preview frames 450 through 1210, alternate rear and front every 40 frames. At frame 1350 submit six alternating requests spaced 85 ms apart, ending on front. Stop at frame 1800. Record only the minimum timing and continuity metadata locally. Use the same mode and settings on both links.

Run `python scripts/handoff_bench.py PREFIX` locally. Use PREFIX-start for the host request epoch in milliseconds and the two clock files above. Include switch ordinal, elapsed time and facing in the live log, plus burst ordinal and elapsed time, and periodic state rows with ordinal, facing, orientation and streaming flag. Emit LABREQ followed by the requested facing and phone monotonic microseconds on receipt of each camera command. A UI queue is thread-local. Send test commands on the UI thread or through the same runtime handler, then verify receipt on the phone. PREFIX-trace.log contains LABCLK samples and LABSTART or LABLENS with facing, monotonic microseconds and three opaque, session-local continuity markers for video, control and encoder. Never use device IDs, credentials or payloads. The analyzer compares pre-switch and post-burst windows with whole-run cadence including pauses.

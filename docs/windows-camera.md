# Webcam input

These instructions cover the 1.9.0 development build on Windows.

1. Start the source application first if you use a virtual input. In **Webcam list**, choose **Start preview** beside the source. A source can appear in the list even if its driver cannot deliver frames.
2. In **Camera settings**, compare the requested capture format with the negotiated reader format. Windows may decode compressed video to NV12 or YUY2. The negotiated rate describes the format. It does not measure unique frames delivered.
3. Choose **Mirror preview** to change only your view. Use **Mirror output** separately for viewers. Hold up printed text to check orientation. **Fit preview** keeps the edges visible. **Fill preview** may hide them.
4. Choose an aspect ratio and digital crop before applying face tracking. Pan moves within the remaining sensor area. The crop feeds both preview and virtual output. Fixed virtual output dimensions remain in effect. **Save view for this camera** saves orientation, crop and preview fit locally. It never starts capture or enables sharing. **Undo view** swaps the most recent composition change.
5. Open **Studio** for color, background, framing and gesture tools. On a slow laptop, try **Eco preview** and the light vision rate first. For a lower capture load select a smaller supported camera format. Eco leaves the output rate and enabled effects alone. For a lighter preview, turn off tracking, gestures, AR and portrait backgrounds when you do not need them. After ten seconds without vision work, CamWisp releases its model sessions. Your settings and gesture profiles stay available. The first detection after reactivation may take longer while the required models load.
6. Choose **Turn output on** and pick **CamWisp Camera** in the call. Keep audio routing separate in **Audio**. Avoid feeding CamWisp Camera into an upstream virtual source.
7. Press **F11** or use **Full screen**. Press **Esc** or choose **Exit full screen** to return. **Pause output** keeps a private preview. **Stop camera** releases the source.

## Checking the preview

Open **Camera settings** to compare the selected format with two measured rates. **Input** counts samples from the driver. **Preview** counts frames submitted to the window. Both use the last two seconds and restart when the format changes. Neither measures display latency or guarantees unique camera frames.

If Preview falls behind Input with a portrait background, try **Eco preview**. In private preview, compatible frames over 960 pixels on the long edge are halved in each direction before the effects run. Small details may look softer. Sharing uses the original input dimensions for processing, so check performance again after enabling output.

**Mirror preview** changes your view. **Mirror output** changes what viewers receive when sharing starts. **Reset framing** restores the original composition. Use **Undo** to return to the previous composition.

## Background privacy

A cutout can mistake objects for people. For a stricter check, enable **Cover video if face or cutout is lost**. CamWisp covers the frame when it cannot confirm a current face inside a fresh cutout. Turning away or poor lighting can trigger the cover. Check the preview before sharing. For a confidential room, pause output instead of relying on segmentation.

## External webcams and virtual sources

If the source has a companion app, start its preview first and leave it running. In CamWisp, refresh **Webcam list**, select the source by its Windows device name and start a private preview. Stop the camera before switching inputs.

CamWisp normally uses Media Foundation. For a compatible virtual source that Windows denies access to through Media Foundation, CamWisp may try a video-only DirectShow graph for the same device instance and pin. This path requires a compatible YUY2 format and the Windows Sample Grabber. The reader label shows **DirectShow** when active. After a format change, CamWisp waits for the first sample before confirming the new mode. If no sample arrives, CamWisp tries to reopen the last working mode. If that fails, stop the preview and reconnect the source in its client. Camera controls appear only if the selected driver exposes a range and a readable current value. Audio remains separate. No driver installation or elevated privileges are required by this fallback.

## Recovery

- For access denied, check Windows camera privacy for desktop apps, close competing consumers, and verify that the source application is sending video. Select **Refresh** and retry. Listing a device does not establish Media Foundation compatibility.
- Hardware controls depend on the driver's range and current value. Use **Read current values** after changing the camera in another application. Automatic and manual settings can affect other camera clients.
- If Windows rejects a format, CamWisp attempts to restore the previous type. If the source cannot recover, restart preview. A stalled driver may take time to release a blocking read.

## Maintainer checks

Set CAMWISP_DATA_DIR to an ignored disposable directory under target. Run the webcam_smoke example with --synthetic after the Cargo argument separator. It exercises F11, Esc and focused full-screen buttons with private frames. Running without arguments lists available sources. Pass one exact, explicitly authorized camera name for a private live check. Never upload test output.

Use the synthetic check with no capture permissions. For live checks, obtain separate permission for the source, duration and mode switching first. Replace the placeholder with the exact unique source name. The format test switches between 640 × 480 and 1280 × 720 at 30 fps. The soak test changes framing and Studio presets over 30 minutes. It uses the same frame notification and fallback timer as the desktop webcam view. It requests all gesture modes and cycles through Pure Rust, CPU and automatic DirectML preferences. A requested backend does not establish that its models or acceleration are available. It keeps audio and virtual output off. Keep the test window open. Treat preview submissions and callback counts as separate from unique source frames or optical latency.

```powershell
$env:CAMWISP_DATA_DIR = Join-Path $PWD "target/webcam-private"
New-Item -ItemType Directory -Force $env:CAMWISP_DATA_DIR | Out-Null
cargo run -p phonecam-app --example ui_only -- --webcam-smoke --compact
cargo run -p phonecam-app --release --example webcam_smoke -- "<source name>" --formats
cargo run -p phonecam-app --release --example webcam_smoke -- "<source name>" --soak
```

Separately verify source loss, unplug and reconnect, identical display names, saved views, different monitor scales, tab navigation and screen reader focus. With separate permission test each physical or virtual source in a call for 30 minutes. Compare startup, frame cadence, memory and audio synchronization with Eco on and off. Verify that controls never appear in the received video.

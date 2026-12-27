# CamWisp 1.8.0 Performance

## Physical USB checks

A separate Android 15 debug package streamed 1280×720 H.264 from both cameras to an isolated Windows receiver. No microphone or virtual camera output was enabled. The front-camera run delivered 472 preview frames. The ONNX CPU pipeline produced face detections, hand candidates and segmentation masks. No gesture command fired during this run. At the end of each effect phase the privacy cover was active. Some USB attempts disconnected before the first frame. Check framing and lighting, set the correct output rotation and try fewer simultaneous effects if the video is covered. Keep privacy protection enabled when your surroundings must stay hidden.

The rear camera accepted a manual focus command. Returning to automatic mode was requested, but optical focus and sharpness were not measured. Front cameras may be fixed focus. Automated preview tests cover resizing and transform updates. They do not establish flicker-free operation, accuracy across devices or fine hair quality.

## Controls

Open Audio with Ctrl+5. Choose **Phone** for a connected Android microphone or **PC microphone** to use the Windows default communications input. The two sources are exclusive. The webcam input page also has an Audio button. Choose **Meter only** to avoid playback. Select **Start microphone** to begin PC capture and **Stop mic** in the toolbar to end it. Closing the window stops the PC mic even when CamWisp stays in the tray. Starting CamWisp does not start the PC microphone.

Windows uses the voice capture DSP at 16 kHz mono. Choose echo cancellation before starting to use the Windows render reference. Without AEC the Windows device still applies its voice capture processing. If the device fails, check microphone permissions and the default communication devices in Windows Sound. An unavailable DSP stops capture. It never switches to the phone automatically.

For calls, route to a virtual cable and select its output in the calling app. Choose Bypass to restore the unprocessed signal after sync. Clean, Studio, Radio and Robot change noise strength, room tail reduction, EQ, gain or modulation. Room processing attenuates decaying sound. The phone path lacks a synchronized speaker reference and does not support acoustic echo cancellation. Voice processing is mono, at 16 or 48 kHz. It uses a rolling 10 ms decision without delaying the audio stream.

Open Studio with Ctrl+6 for LUTs, backgrounds and vision. Gesture controls are experimental. Keep an open palm steady until confirmation.

## Reproduce offline

- Windows hardware decoding is opt-in. Set CAMWISP_D3D11=1 before starting the desktop process. The Microsoft H.264 transform must return a D3D11 decoder texture. If initialization fails OpenH264 handles the input. A processing failure discards that unit and waits for another IDR. No GPU speedup is assumed because the output still requires readback.
- Generate a red frame with `ffmpeg -f lavfi -i color=red:size=320x240 -frames:v 1 -c:v libx264 -tune zerolatency -f h264 target/red.h264`. Set CAMWISP_TEST_IDR to its absolute path. Run `cargo test -p phonecam-media --lib d3d11_red_frame -- --ignored --nocapture`. One Windows laptop produced 12/12 frames with expected YUV values. Changing resolutions and device loss need further tests.
- `cargo run --release -p phonecam-media --example publish_bench` on an i5-12500H, 100 timed synthetic 1080p LUT iterations, gave 3.67 ms/frame for full LUT and 3.58 ms/frame for 50% strength with four workers. This measures one stage, not glass-to-glass delay.
- Run `uv run --with numpy==2.3.5 scripts/train_voice.py target/speech-commands-180.zip` with [Speech Commands](https://www.kaggle.com/datasets/yashdogra/speech-commands) by Pete Warden, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The original 1.8.0 baseline derived logistic weights from mixed speech and background windows. 8,326 training windows. At 0.5, held-out speakers mixed with running tap gave 742/1,029 speech detections and 4/1,029 false positives on tap alone. On training backgrounds 678/4,163 noise windows crossed the threshold. Window scores do not measure speech quality or dB removed.
- Run `python scripts/kaggle_clips.py target/gesture-recognition-180.zip` with [Gesture Recognition](https://www.kaggle.com/datasets/imsparsh/gesture-recognition) and FFmpeg. Pass the local models directory, then --clips followed by the resulting file paths to `cargo run -p phonecam-media --example pose_probe --`. The first five complete clips per class per split give 1,500 frames at simulated 15 fps. In the initial baseline, the static hold detector fired on swipes 3 Ã¢â€ â€™ 0 times on train, 5 Ã¢â€ â€™ 4 on validation. Stop palm events changed from 4 Ã¢â€ â€™ 3 on train and 3 Ã¢â€ â€™ 3 on validation. Validation also produced one fist on stop and one thumbs-up on thumbs-down. This adjusts hold logic only. It does not retrain landmark models or measure Studio 16 command accuracy.

Raw datasets stay outside the repository. No phone, device bridge or physical microphone is needed for these checks.

## Desktop keyboard smoke test

On a graphical desktop run `cargo run -p phonecam-app --example ui_only -- --compact --smoke`. Require the final PASS line. The example opens an isolated GPUI view, activates the six tab shortcuts and checks individual Enter and Space events against the expected action for each tab, audio routes, voice presets, strength and EQ options, LUTs, vignette, resolution, bitrate, face tracking, virtual camera, diagnostics, appearance and sidebar controls. It drains actions without forwarding them to the production runtime. This does not verify actual device changes, pointer hit boxes, screen reader labels or focus traversal order.

## Decoder and audio probe

Generate a synthetic stream with three groups of pictures and no B-frames.

```sh
ffmpeg -f lavfi -i testsrc2=size=1920x1080:rate=60 -frames:v 180 -pix_fmt yuv420p -c:v libx264 -preset veryfast -tune zerolatency -x264-params "aud=1:keyint=60:bframes=0" -f h264 target/gop.h264
cargo run --release -p phonecam-media --example performance_probe -- target/gop.h264
```

Compare actual backend labels. Systems without DXVA support may report software for both runs. Each stream uses a new decoder. Steady-state times omit the first five frames, include sparse luma sampling and exclude effects, transport, rendering and camera capture. The probe checks geometry, monotonic timestamps and output count. The sum of luma samples is a diagnostic, not a pixel equivalence test.

One i5-12500H laptop with Windows x64, three alternating runs per backend, 180/180 frames each. OpenH264 medians ranged from 8.31 to 11.96 ms. D3D11 medians ranged from 2.93 to 3.48 ms with a slower first frame of 173 to 391 ms versus 15 to 27 ms for software. Each run gave the same sampled luma sum of 46,450,373.

Optional arguments after the stream are paths to local mono signed 16-bit little-endian 16 kHz PCM clips. The probe reports the change in RMS for each noise strength. On the first 30 sorted held-out Speech Commands "yes" recordings (14 speakers), 75% reduced clean speech by 1.77 dB. It reduced an equal duration of running tap alone by 5.83 dB and the mixed signal by 2.43 dB. Inputs were normalized to RMS 1800 and 900 respectively and limited to Â±16000 before mixing. These are separate level measurements. They do not quantify speech intelligibility or noise removal during speech.

## Retrained models and limits

- Speech Commands v0.02 by Pete Warden (CC BY 4.0). Run the training command above to reproduce the 24-unit tanh network over 12 features. Training used 20,756 windows. Relative to the eight-unit version, speech detections rose from 1,836 to 1,890 of 2,661 and tap-only false opens fell from 19 to 15. Additional speakers scored 1,128 versus 1,099 of 1,693 with 9 versus 12 false opens. The noise source is shared. These splits influenced calibration. At 75% the new processor reduced clean speech by 1.45 dB and tap noise by 6.04 dB. The previous version reduced them by 1.52 and 6.26 dB respectively. A lower false-open count does not guarantee stronger attenuation.
- For motion calibration use `python scripts/kaggle_clips.py target/gesture.zip 60 0 1 2` on imsparsh/gesture-recognition. Set CAMWISP_TRACE_POSE=1, run pose_probe with --clips on each output and then run scripts/train_palm_motion.py. The existing motion classifier uses eight successive palm observations.

## Experimental landmark training

Run the following locally with nextdoorturing/hand-keypoints-10k and the original OpenCV Zoo model. Keep the output directory separate from the application.

```sh
uv run --no-project --python 3.12 --with onnx==1.24.0 --with onnxruntime==1.32.0 --with numpy==2.5.5 --with opencv-python-headless python scripts/train_landmarks.py target/hands.zip models/handpose_estimation_mediapipe_2023feb.onnx target/candidate
```

The script pools the source folders and assigns blocks of 100 image IDs to disjoint folds. It excludes duplicate image bytes and incomplete annotations. It fits XY weights on 3,000 crops, selects ridge strength on 500 and checks the exported ONNX graph on 600. The 21-point mean error fell from 5.18 to 5.06 pixels and the fraction within 10 pixels rose from 88.16% to 88.83%. These crops use annotated orientation and extent. Label provenance and subject independence are unverified. Depth, world coordinates, confidence and handedness are checked against the original outputs.

For a matched replay use the first 22 complete clips per label (pass 22 instead of 60 above) from the validation split. This yields 18 left swipes, 22 right swipes and 22 stops. The startup guard now applies to fists and palms for 850 ms in Studio 16. Palms near the frame edge need another 200 ms of hold. A different gesture cannot confirm an earlier candidate.

| Configuration | Unwanted palms on swipes | Palm events on stops | Fist events on stops |
|---|---:|---:|---:|
| Previous | 7 | 15 | 3 |
| Updated timing | 6 | 16 | 1 |
| Experimental XY only | 5 | 15 | 2 |
| Experimental XY and timing | 3 | 16 | 1 |

These clips informed the changes. The candidate stays local pending independent video evaluation and redistribution review. Production keeps the original landmark model.

## Optional Android device navigation

Run `python scripts/android_nav_smoke.py` with a single unlocked USB phone, debug build installed, English or Indonesian labels and the bottom navigation visible. Leave the screen untouched during the test. The script opens the debug activity and checks each tab selection, returning to the starting tab. It never installs an APK or initiates a camera session.

## Website checks

From the repository root with Chrome and Node installed run `npm ci --prefix scripts/web_audit --ignore-scripts` then `node scripts/web_audit/test.cjs`. This exercises interactive controls and axe-core on the landing page and guide at 320, 390, 768 and 1440 CSS pixels. Requests to external sites are blocked. Check outstanding manual contrast findings, screen reader announcements, native keyboard navigation and device behavior separately.

### Preview and USB troubleshooting

Unlock Android and select Connect via USB on the desktop. Confirm the request on the phone. If the cable tunnel is open and the prompt is missing, select Retry USB with both apps updated. Confirm a new pairing on the desktop only if you initiated it. Select Start Streaming once. Preview only means the desktop receives the camera picture while virtual camera output is off. For calls, enable the virtual camera in Output and select CamWisp Camera in the calling app.

An isolated Android 15 test app and instrumented desktop received video over USB and LAN. With virtual camera output disabled, one manual USB start at 1920×1080 with 270° rotation delivered over 800 portrait preview frames. This test did not send video to a calling app. A separate 720p USB pass cycled through six LUT settings and 18 AR settings. No hand command fired. The privacy cover remained active during background processing. Switching presets does not establish tracking accuracy, lens focus, or cutout quality.

### Rotation timing

On one Android 15 phone over USB, a local GPUI harness requested eight right-angle changes at 1080p30, one every 45 preview frames. The elapsed time from queuing the rotation to receiving a frame with the new dimensions ranged from 25 to 45 ms in one run. The median preview interval was 38 ms and p95 was 53 ms. A 322 ms pause occurred near startup. The queue did not enter catch-up in that run. These numbers exclude display scan-out and camera capture latency. They do not establish a glass-to-glass latency or a speedup.

### Portrait masks

The subsequent portrait segmentation change uses the full 256 × 144 input of the landscape selfie model. In a local replay of the same six-second clip, 155 of 155 mask samples passed the basic foreground/background and age checks compared with 4 of 155 before the change, gestures off. The test repeats frames. It measures mask availability on one scene, not accuracy or privacy. Check edges and the background before joining a call.

# CamWisp 1.8.0 performance preview

This source build has a closed release gate. The latest published installer is [Vision Studio 1.7.0](https://github.com/primahagantha/camwisp/releases/tag/v1.7.0).

## Controls

Open Audio with Ctrl+5. Enable the phone microphone and choose Meter only to avoid playback. For calls, route to a virtual cable and select its output in the calling app. Choose Bypass to restore the unprocessed signal after sync. Clean, Studio, Radio and Robot change noise strength, room tail reduction, EQ, gain or modulation. Room processing attenuates decaying sound. Speaker echo cancellation still requires a playback reference. Voice processing is mono, at 16 or 48 kHz. It uses a rolling 10 ms decision without delaying the audio stream.

Open Studio with Ctrl+6 for LUTs, backgrounds and vision. Gesture controls are experimental. Keep an open palm steady until confirmation.

## Reproduce offline

- Windows hardware decoding is opt-in. Set CAMWISP_D3D11=1 before starting the desktop process. The Microsoft H.264 transform must return a D3D11 decoder texture. If initialization fails OpenH264 handles the input. A processing failure discards that unit and waits for another IDR. No GPU speedup is assumed because the output still requires readback.
- Generate a red frame with `ffmpeg -f lavfi -i color=red:size=320x240 -frames:v 1 -c:v libx264 -tune zerolatency -f h264 target/red.h264`. Set CAMWISP_TEST_IDR to its absolute path. Run `cargo test -p phonecam-media --lib d3d11_red_frame -- --ignored --nocapture`. One Windows laptop produced 12/12 frames with expected YUV values. Changing resolutions and device loss need further tests.
- `cargo run --release -p phonecam-media --example publish_bench` on an i5-12500H, 100 timed synthetic 1080p LUT iterations, gave 3.67 ms/frame for full LUT and 3.58 ms/frame for 50% strength with four workers. This measures one stage, not glass-to-glass delay.
- Run `python scripts/train_voice.py target/speech-commands-180.zip` with [Speech Commands](https://www.kaggle.com/datasets/yashdogra/speech-commands) by Pete Warden, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The script derives logistic weights from mixed speech and background windows. 8,326 training windows. At 0.5, held-out speakers mixed with running tap gave 742/1,029 speech detections and 4/1,029 false positives on tap alone. On training backgrounds 678/4,163 noise windows crossed the threshold. Window scores do not measure speech quality or dB removed.
- Run `python scripts/kaggle_clips.py target/gesture-recognition-180.zip` with [Gesture Recognition](https://www.kaggle.com/datasets/imsparsh/gesture-recognition) and FFmpeg. Pass the local models directory, then --clips followed by the resulting file paths to `cargo run -p phonecam-media --example pose_probe --`. The first five complete clips per class per split give 1,500 frames at simulated 15 fps. The static hold detector fired on swipes 3 â†’ 0 times on train, 5 â†’ 4 on validation. Stop palm events changed from 4 â†’ 3 on train and 3 â†’ 3 on validation. Validation also produced one fist on stop and one thumbs-up on thumbs-down. This adjusts hold logic only. It does not retrain landmark models or measure Studio 16 command accuracy.

Raw datasets stay outside the repository. No phone, device bridge or physical microphone is needed for these checks.

## Desktop keyboard smoke test

On a graphical desktop run `cargo run -p phonecam-app --example ui_only -- --compact --smoke`. Require the final PASS line. The example opens an isolated GPUI view, activates the six tab shortcuts and checks individual Enter events against the expected action for each tab, audio routes, voice presets, strength and EQ options, LUTs, vignette, appearance and sidebar controls. It drains actions without forwarding them to the production runtime. This does not verify actual device changes, pointer hit boxes, screen reader labels or focus traversal order.

## Decoder and audio probe

Generate a synthetic stream with three groups of pictures and no B-frames.

```sh
ffmpeg -f lavfi -i testsrc2=size=1920x1080:rate=60 -frames:v 180 -pix_fmt yuv420p -c:v libx264 -preset veryfast -tune zerolatency -x264-params "aud=1:keyint=60:bframes=0" -f h264 target/gop.h264
cargo run --release -p phonecam-media --example performance_probe -- target/gop.h264
```

Compare actual backend labels. Systems without DXVA support may report software for both runs. Each stream uses a new decoder. Steady-state times omit the first five frames, include sparse luma sampling and exclude effects, transport, rendering and camera capture. The probe checks geometry, monotonic timestamps and output count. The sum of luma samples is a diagnostic, not a pixel equivalence test.

One i5-12500H laptop with Windows x64, three alternating runs per backend, 180/180 frames each. OpenH264 medians ranged from 8.31 to 11.96 ms. D3D11 medians ranged from 2.93 to 3.48 ms with a slower first frame of 173 to 391 ms versus 15 to 27 ms for software. Each run gave the same sampled luma sum of 46,450,373.

Optional arguments after the stream are paths to local mono signed 16-bit little-endian 16 kHz PCM clips. The probe reports the change in RMS for each noise strength. On the first 30 sorted held-out Speech Commands "yes" recordings (14 speakers), 75% reduced clean speech by 1.77 dB. It reduced an equal duration of running tap alone by 5.83 dB and the mixed signal by 2.43 dB. Inputs were normalized to RMS 1800 and 900 respectively and limited to ±16000 before mixing. These are separate level measurements. They do not quantify speech intelligibility or noise removal during speech.

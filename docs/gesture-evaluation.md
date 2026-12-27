# CamWisp gesture evaluation

Use a local CSV with anonymous episode numbers. Keep frames, names, device identifiers and raw landmarks out of the CSV. Each row covers one non-overlapping period. Start the clock when a pose becomes stable. For a negative period start the clock when observation begins.

The following rows are synthetic examples.

```csv
backend,mode,profile,episode,expected,duration_ms,events
landmarks,core_three,default,1,open_palm,2000,open_palm@620
landmarks,core_three,default,2,peace_v,3000,peace_v@560 peace_v@2510
landmarks,core_three,default,3,shaka_call,2000,
landmarks,core_three,default,4,none,60000,
```

Run `python scripts/gesture_eval/episodes.py observations.csv`. The command reads the CSV locally and writes JSON to standard output.

- Select `landmarks` or `silhouette` for the actual backend. Split `default` from `personal` calibration.
- Use `core_three` for open_palm, peace_v and shaka_call. The `all_six` mode adds index_point, pinch_ok and thumbs_up.
- Use `studio_ten` for the Studio 10 preset. The landmarks backend adds `fist`, `three`, `horns` and `love`. The silhouette fallback supports only the six legacy poses. Keep the actual backend in each row.
- For `studio_sixteen`, also record `wider`, `closer`, `pinch_drag`, `group`, `presenter` and `object_focus` on landmarks. Count an executed focus request separately from optical focus success. Never use still-image guesses as executed actions.
- Check `untested_poses` before comparing runs. A null `recall_per_pose` means zero trials. A score of zero means trials were recorded and every first action was wrong or missing. The on-screen Match score is detector feedback and does not measure recall.
- Record the pose that caused each executed command with its millisecond offset, ordered by time. Leave events empty for a miss or a correct rejection. Exclude practice and pointer sessions.
- The matrix counts the first action per episode. Precision divides correct first actions by all commands, including repeats and false triggers. Recall divides correct first actions by positive episodes. Exactly-once success also requires no second command.
- The p95 uses correct first actions only. Report it alongside missed gestures. A null metric indicates a missing denominator. Zero events during negative observation include a one-sided 95% Poisson upper bound. Report the observation hours alongside it.
- Evaluate participants on separate holdout sessions. Do not use development fixtures or the synthetic rows above as product accuracy claims.

## Single-frame diagnostic

The optional Rust example reads one local file per label. Each file contains consecutive 384 × 384 BGRA frames, no header. It resets tracking before each frame, runs the CPU face and hand models and prints a histogram of static pose guesses. It stops if models are missing. Use non-identifying class names as file names.

```text
cargo run -p phonecam-media --example pose_probe -- <trusted-model-directory> <class-a.bgra> <class-b.bgra>
```

For the 1.7.0 development check we used [HaGRID sample 30k 384p](https://www.kaggle.com/datasets/innominate817/hagrid-sample-30k-384p) (CC BY-SA 4.0). For each pass, visit palm, peace, call, one, like, ok, fist, rock, three, four, mute and dislike in that order. Sort paths lexicographically in each train_val folder. Take the first 25 single-label examples matching the class, skipping every user ID already selected across both passes. Resize with aspect ratio preserved and pad to a square. Reserve the second pass for comparison. Keep images, annotations and identifiers out of Git.

The probe bypasses temporal arbitration, including the four-finger presenter command. It cannot score release behavior, motion gestures, autofocus or tracking. These samples come from the train/validation archive, with no guarantee of separation from the original models' training sets.

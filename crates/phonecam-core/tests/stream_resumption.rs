use phonecam_core::session::{
    CameraRetryTracker, SessionState, CAMERA_RETRY_DELAYS_MS, MAX_CAMERA_START_FAILURES,
};
use phonecam_protocol::StreamPhase;
use std::sync::atomic::Ordering;
use std::time::Duration;

#[test]
fn adaptive_quality_walks_the_nine_rungs_and_waits_for_the_exact_confirmation() {
    use phonecam_core::{AdaptiveQuality, QualityAction, QualityRung, QualitySample};
    use phonecam_protocol::ThermalState;
    use QualityRung::*;

    let rungs = [
        P480_30, P480_60, P720_30, P720_60, P1080_30, P1080_60, P1440_30, P1440_60, P2160_30,
    ];
    assert_eq!(QualityRung::ALL, rungs);
    let mut controller = AdaptiveQuality::new();
    let mut sample = QualitySample {
        current: P480_30,
        max_rung: P1440_60,
        dropped_percent: 0.0,
        rtt_us: 20_000,
        thermal: ThermalState::None,
        decode_struggling: false,
    };

    let mut now = 0;
    for pair in rungs[..8].windows(2) {
        let [current, target] = [pair[0], pair[1]];
        sample.current = current;
        assert_eq!(controller.observe(&sample, now).action, QualityAction::Hold);
        assert_eq!(
            controller.observe(&sample, now + 29_999).action,
            QualityAction::Hold
        );
        assert_eq!(
            controller.observe(&sample, now + 30_000).action,
            QualityAction::StepUp(target)
        );
        controller.confirm(current);
        assert_eq!(controller.pending(), Some(target));
        sample.thermal = ThermalState::Critical;
        assert_eq!(
            controller.observe(&sample, now + 30_001).action,
            QualityAction::Hold
        );
        controller.confirm(target);
        assert_eq!(controller.pending(), None);
        sample.thermal = ThermalState::None;
        now += 30_002;
    }

    sample.current = P1440_60;
    assert_eq!(controller.observe(&sample, now).action, QualityAction::Hold);
    assert_eq!(
        controller.observe(&sample, now + 60_000).action,
        QualityAction::Hold
    );
    sample.max_rung = P2160_30;
    assert_eq!(
        controller.observe(&sample, now + 60_001).action,
        QualityAction::StepUp(P2160_30)
    );
    controller.confirm(P2160_30);

    sample.current = P2160_30;
    sample.dropped_percent = 8.0;
    controller.set_enabled(false);
    assert_eq!(
        controller.observe(&sample, now + 70_000).action,
        QualityAction::Hold
    );
    assert_eq!(
        controller.observe(&sample, now + 90_000).action,
        QualityAction::Hold
    );
    controller.set_enabled(true);
    controller.reset_pending_and_streaks();
    sample.dropped_percent = 0.0;
    sample.thermal = ThermalState::Critical;
    assert_eq!(
        controller.observe(&sample, now + 90_001).action,
        QualityAction::StepDown(P1440_60)
    );
}

#[test]
fn test_stream_wanted_lifecycle() {
    let session = SessionState::default();
    assert!(!session.stream_wanted.load(Ordering::Relaxed));

    // User starts stream: stream_wanted becomes true
    session.note_start_stream();
    assert!(session.stream_wanted.load(Ordering::Relaxed));
    assert_eq!(session.phase(), StreamPhase::Connecting);

    // Control channel drops: stream_wanted remains true so reconnect can auto-resume
    session.note_control_closed();
    assert!(session.stream_wanted.load(Ordering::Relaxed));
    assert_eq!(session.phase(), StreamPhase::Reconnecting);

    // User stops stream: stream_wanted is cleared
    session.note_stop_stream();
    assert!(!session.stream_wanted.load(Ordering::Relaxed));
}

#[test]
fn test_live_frame_seen_promotes_phase_after_restart() {
    let session = SessionState::default();

    // 1. First stream attempt
    session.note_start_stream();
    assert_eq!(session.phase(), StreamPhase::Connecting);
    assert!(!session.live_frame_seen.load(Ordering::Relaxed));

    // First frame decodes: promotes from connecting to streaming
    session.note_decoded_frame();
    assert_eq!(session.phase(), StreamPhase::Streaming);
    assert!(session.live_frame_seen.load(Ordering::Relaxed));

    // 2. Stream restart / reconfigure on same channel
    // Phone pauses or reconfigures, moving phase to Connected
    session.note_phone_state(false);
    assert_eq!(session.phase(), StreamPhase::Connected);

    session.note_start_stream();
    // Clearing live_frame_seen ensures the next decoded frame does the promotion
    assert!(!session.live_frame_seen.load(Ordering::Relaxed));
    assert_eq!(session.phase(), StreamPhase::Connecting);

    // 3. Next decoded frame promotes back to streaming
    session.note_decoded_frame();
    assert_eq!(session.phase(), StreamPhase::Streaming);
    assert!(session.live_frame_seen.load(Ordering::Relaxed));
}

#[test]
fn test_stepped_camera_retry_delays_and_exhaustion() {
    let mut tracker = CameraRetryTracker::new();
    assert_eq!(tracker.failures(), 0);
    assert_eq!(tracker.max_failures(), MAX_CAMERA_START_FAILURES);

    let expected_delays = [
        Duration::from_millis(CAMERA_RETRY_DELAYS_MS[0]),
        Duration::from_millis(CAMERA_RETRY_DELAYS_MS[1]),
        Duration::from_millis(CAMERA_RETRY_DELAYS_MS[2]),
        Duration::from_millis(CAMERA_RETRY_DELAYS_MS[3]),
    ];

    for (i, expected) in expected_delays.iter().enumerate() {
        assert!(tracker.can_retry());
        let delay = tracker.record_failure();
        assert_eq!(delay, Some(*expected), "mismatch at attempt {i}");
        assert_eq!(tracker.failures(), i + 1);
    }

    // After 4 failures, cannot retry
    assert!(!tracker.can_retry());
    assert_eq!(tracker.record_failure(), None);
    assert_eq!(tracker.failures(), MAX_CAMERA_START_FAILURES);

    // Successful stream reset
    tracker.reset();
    assert_eq!(tracker.failures(), 0);
    assert!(tracker.can_retry());
}

//! Studio 16 arbitration. Motion must start before the static hold commits.
use crate::gesture::{GestureEvent, HandGesture, HandKeypoints};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StudioAction {
    Wider,
    Closer,
    Pinch(f32),
    Group,
    Presenter(f32, f32),
    Object(f32, f32),
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    V,
    Pinch,
    Group,
    Presenter,
    Object,
}
#[derive(Clone, Copy)]
struct Sample(Kind, f32, f32);

fn valid(h: &HandKeypoints) -> bool {
    (0.86..=1.).contains(&h.confidence)
        && (0.25..=4.).contains(&h.img_aspect)
        && h.lm_img_norm
            .iter()
            .flatten()
            .all(|v| (0.0..=1.).contains(v))
        && (0.035..=0.4).contains(&distance(h, 0, 9))
}
fn distance(h: &HandKeypoints, i: usize, j: usize) -> f32 {
    let p = &h.lm_img_norm;
    ((p[i][0] - p[j][0]) * h.img_aspect).hypot(p[i][1] - p[j][1])
}
fn spread(h: &HandKeypoints) -> bool {
    [8, 12, 16, 20].into_iter().all(|i| {
        distance(h, i, 0) > distance(h, i - 2, 0) + 0.18 * distance(h, 0, 9)
            && h.lm_img_norm[i][1] < h.lm_img_norm[i - 2][1]
    })
}
fn sample(hands: &[HandKeypoints], event: GestureEvent) -> Option<Sample> {
    if !hands.iter().all(valid) {
        return None;
    }
    if let [a, b] = hands {
        let [x, y] = a.lm_img_norm[9];
        let [u, v] = b.lm_img_norm[9];
        return (spread(a)
            && spread(b)
            && (a.handedness - b.handedness).abs() >= 0.5
            && (x - u).abs() > 0.22
            && (y - v).abs() < 0.2)
            .then_some(Sample(Kind::Group, (x + u) * 0.5, (y + v) * 0.5));
    }
    let [h] = hands else { return None };
    let p = &h.lm_img_norm;
    let [x, y] = p[9];
    let scale = distance(h, 0, 9);
    if spread(h) && distance(h, 4, 9) < 0.58 * scale {
        return Some(Sample(Kind::Presenter, x, y));
    }
    if let Some((tx, ty)) = crate::ml_vision::pointing_tip(hands) {
        let dx = (tx - p[5][0]) * h.img_aspect;
        if dx.abs() > 0.75 * scale && (ty - p[5][1]).abs() < 0.35 * dx.abs() {
            // Meter just beyond the finger, not on the hand.
            return Some(Sample(
                Kind::Object,
                (tx + dx.signum() * 0.07).clamp(0.07, 0.93),
                ty.clamp(0.07, 0.93),
            ));
        }
    }
    if event.ambiguous || !(0.75..=1.).contains(&event.confidence) {
        return None;
    }
    match event.gesture {
        HandGesture::PeaceV => Some(Sample(Kind::V, x, y)),
        HandGesture::PinchOk if distance(h, 4, 8) < 0.42 * scale => Some(Sample(Kind::Pinch, x, y)),
        _ => None,
    }
}

#[derive(Default)]
pub(crate) struct Studio {
    start: Option<(Instant, Sample)>,
    last: Option<(Instant, Sample)>,
    blocked: Option<Instant>,
    empty: Option<Instant>,
    moving: bool,
}
#[derive(Default)]
pub(crate) struct Decision {
    pub action: Option<StudioAction>,
    pub label: Option<&'static str>,
    pub progress: f32,
    pub suppress: bool,
}
impl Studio {
    pub fn interrupt(&mut self) {
        self.start = None;
        self.last = None;
        self.moving = false;
        self.empty = None;
    }
    /// Marks an invalid inference frame: cancels any active hold/release timer
    /// while preserving `blocked` until valid neutral observations occur.
    pub fn interrupt_invalid(&mut self) -> Decision {
        self.interrupt();
        Decision {
            suppress: true,
            ..Default::default()
        }
    }
    pub fn observe(
        &mut self,
        now: Instant,
        hands: &[HandKeypoints],
        event: GestureEvent,
    ) -> Decision {
        if let Some(at) = self.blocked {
            if hands.is_empty() {
                let clear = *self.empty.get_or_insert(now);
                if now.saturating_duration_since(clear) >= Duration::from_millis(180)
                    && now.saturating_duration_since(at) >= Duration::from_millis(1500)
                {
                    *self = Self::default();
                }
            } else {
                self.empty = None;
            }
            return Decision {
                suppress: true,
                ..Default::default()
            };
        }
        let result = self.update(now, sample(hands, event));
        if result.action.is_some() || (event.triggered && !result.suppress) {
            self.blocked = Some(now);
        }
        result
    }

    fn update(&mut self, now: Instant, current: Option<Sample>) -> Decision {
        let Some(s @ Sample(kind, x, y)) = current else {
            *self = Self::default();
            return Decision::default();
        };
        if !self.last.is_some_and(|(at, Sample(k, u, v))| {
            k == kind
                && now.saturating_duration_since(at) <= Duration::from_millis(180)
                && (x - u).hypot(y - v) < 0.18
        }) {
            self.start = None;
            self.moving = false;
        }
        self.last = Some((now, s));
        let (at, Sample(_, u, v)) = *self.start.get_or_insert((now, s));
        let (dx, dy) = (x - u, y - v);
        let elapsed = now.saturating_duration_since(at).as_millis();
        let (label, action) = match kind {
            Kind::Group => ("Two palms · Group", StudioAction::Group),
            Kind::Presenter => ("Four · Presenter", StudioAction::Presenter(x, y)),
            Kind::Object => ("Point · Object focus", StudioAction::Object(x, y)),
            Kind::V | Kind::Pinch => {
                let (travel, cross) = if kind == Kind::V { (dx, dy) } else { (-dy, dx) };
                if cross.abs() > 0.09 || elapsed > 1100 {
                    self.blocked = Some(now);
                    return Decision {
                        suppress: true,
                        ..Default::default()
                    };
                }
                self.moving |= travel.abs() >= 0.075;
                if !self.moving {
                    return Decision::default();
                }
                if travel.abs() < 0.14 {
                    return Decision {
                        suppress: true,
                        label: Some("Move a little farther"),
                        progress: 0.45,
                        ..Default::default()
                    };
                }
                if kind == Kind::Pinch {
                    (
                        "Pinch · Zoom",
                        StudioAction::Pinch((travel * 2.).clamp(-0.75, 0.75)),
                    )
                } else if dx > 0. {
                    ("V · Closer", StudioAction::Closer)
                } else {
                    ("V · Wider", StudioAction::Wider)
                }
            }
        };
        if !self.moving && dx.hypot(dy) > 0.055 {
            self.start = Some((now, s));
            return Decision {
                suppress: true,
                ..Default::default()
            };
        }
        Decision {
            action: (elapsed >= 500).then_some(action),
            label: Some(label),
            progress: (elapsed as f32 / 500.).min(1.),
            suppress: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hand(x: f32, y: f32) -> HandKeypoints {
        let mut p = [[x, y]; 21];
        p[0] = [x, y + 0.1];
        for i in [8, 12, 16, 20] {
            p[i] = [x, y - 0.1];
        }
        HandKeypoints {
            lm_img_norm: p,
            lm_crop: [[0.; 3]; 21],
            lm_world: [[0.; 3]; 21],
            confidence: 0.96,
            handedness: x,
            img_aspect: 1.,
        }
    }
    #[test]
    fn landmarks_separate_group_presenter_and_product() {
        let e = GestureEvent::default();
        let mut h = hand(0.2, 0.5);
        assert!(matches!(sample(&[h], e), Some(Sample(Kind::Presenter, ..))));
        assert!(matches!(
            sample(&[h, hand(0.8, 0.5)], e),
            Some(Sample(Kind::Group, ..))
        ));
        for i in [12, 16, 20] {
            h.lm_img_norm[i] = [0.2, 0.52];
        }
        for i in 5..=8 {
            h.lm_img_norm[i] = [0.2 + 0.06 * (i - 5) as f32, 0.5];
        }
        assert!(matches!(sample(&[h],e),Some(Sample(Kind::Object,x,_)) if x>0.38));
        h.confidence = 0.2;
        assert!(sample(&[h], e).is_none());
    }
    #[test]
    fn swipe_and_pinch_take_priority_over_the_static_pose() {
        for (gesture, action) in [
            (HandGesture::PeaceV, StudioAction::Closer),
            (HandGesture::PinchOk, StudioAction::Pinch(0.5)),
        ] {
            let mut studio = Studio::default();
            let start = Instant::now();
            for step in 0..12 {
                let offset = step.min(5) as f32 * 0.05;
                let mut h = if gesture == HandGesture::PeaceV {
                    hand(0.2 + offset, 0.5)
                } else {
                    hand(0.2, 0.6 - offset)
                };
                h.lm_img_norm[20] = h.lm_img_norm[9];
                h.lm_img_norm[4] = h.lm_img_norm[8];
                let event = GestureEvent {
                    gesture,
                    confidence: 0.95,
                    triggered: step == 5,
                    ..Default::default()
                };
                let d = studio.observe(start + Duration::from_millis(step * 100), &[h], event);
                if step >= 2 {
                    assert!(d.suppress);
                }
                assert_eq!(d.action, (step == 5).then_some(action));
            }
        }
    }
    #[test]
    fn motion_needs_continuity_and_release() {
        for (kind, dx, dy, action) in [
            (Kind::V, 0.2, 0., StudioAction::Closer),
            (Kind::V, -0.2, 0., StudioAction::Wider),
            (Kind::Pinch, 0., -0.25, StudioAction::Pinch(0.5)),
        ] {
            let mut s = Studio::default();
            let t = Instant::now();
            for i in 0..=5 {
                let d = s.update(
                    t + Duration::from_millis(100 * i),
                    Some(Sample(
                        kind,
                        0.5 + dx * i as f32 / 5.,
                        0.5 + dy * i as f32 / 5.,
                    )),
                );
                assert_eq!(d.action, (i == 5).then_some(action));
            }
            assert!(s
                .update(t + Duration::from_secs(1), Some(Sample(kind, 0.5, 0.5)))
                .action
                .is_none());
        }
        let mut s = Studio::default();
        let t = Instant::now();
        for i in 0..30 {
            let d = s.observe(
                t + Duration::from_millis(i * 100),
                &[hand(0.2, 0.5)],
                GestureEvent::default(),
            );
            assert_eq!(d.action.is_some(), i == 5);
        }
    }

    #[test]
    fn invalid_frame_resets_release_timer_without_unlocking() {
        let mut s = Studio::default();
        let t = Instant::now();
        s.blocked = Some(t);
        s.observe(
            t + Duration::from_millis(1600),
            &[],
            GestureEvent::default(),
        );
        assert!(s.empty.is_some());
        let d = s.interrupt_invalid();
        assert!(d.suppress);
        assert!(s.blocked.is_some());
        assert!(s.empty.is_none());
        // A single empty observation right after an invalid frame must not complete release.
        assert!(
            s.observe(
                t + Duration::from_millis(1700),
                &[],
                GestureEvent::default()
            )
            .suppress
        );
        assert!(s.blocked.is_some());
    }
}

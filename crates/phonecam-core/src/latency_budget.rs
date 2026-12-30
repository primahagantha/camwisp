//! Per-frame stage durations measured on monotonic clocks.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum LatencyStage {
    Capture,
    Encode,
    Queue,
    Transport,
    Decode,
    Fx,
    Present,
}

impl LatencyStage {
    pub const ALL: [Self; 7] = [
        Self::Capture,
        Self::Encode,
        Self::Queue,
        Self::Transport,
        Self::Decode,
        Self::Fx,
        Self::Present,
    ];
}

/// An exchange matched to one request on the current session. Each endpoint
/// stamps its actual send and receive boundaries with its own monotonic clock.
#[derive(Debug, Clone, Copy)]
pub struct ClockExchange {
    pub desktop_send_us: u64,
    pub phone_receive_us: u64,
    pub phone_send_us: u64,
    pub desktop_receive_us: u64,
}

/// Bounds on desktop time minus phone time. The interval allows for asymmetric
/// links and grows by the configured bound on relative clock drift.
#[derive(Debug, Clone, Copy)]
pub struct ClockCalibration {
    lower: i128,
    upper: i128,
    desktop_send_us: u64,
    validated_at_us: u64,
    max_age_us: u64,
    max_uncertainty_us: u64,
    max_relative_drift_ppm: u32,
}

impl ClockCalibration {
    /// A caller must supply a defensible combined drift bound and choose how
    /// much uncertainty to accept. A matched pong with no phone timestamps
    /// measures RTT only and cannot be used here.
    pub fn from_exchange(
        exchange: ClockExchange,
        max_age_us: u64,
        max_uncertainty_us: u64,
        max_relative_drift_ppm: u32,
    ) -> Option<Self> {
        let ClockExchange {
            desktop_send_us,
            phone_receive_us,
            phone_send_us,
            desktop_receive_us,
        } = exchange;
        if desktop_send_us >= desktop_receive_us
            || phone_receive_us > phone_send_us
            || max_age_us == 0
        {
            return None;
        }
        let calibration = Self {
            lower: i128::from(desktop_send_us) - i128::from(phone_receive_us),
            upper: i128::from(desktop_receive_us) - i128::from(phone_send_us),
            desktop_send_us,
            validated_at_us: desktop_receive_us,
            max_age_us,
            max_uncertainty_us,
            max_relative_drift_ppm,
        };
        calibration.bounds_at(desktop_receive_us)?;
        Some(calibration)
    }

    fn bounds_at(self, desktop_us: u64) -> Option<(i128, i128, u64)> {
        let age = desktop_us.checked_sub(self.validated_at_us)?;
        // Reject an exchange whose remote processing time exceeds the local
        // round trip. It has no feasible offset under the exchange model.
        if age > self.max_age_us || self.upper < self.lower {
            return None;
        }
        let drift = (i128::from(desktop_us - self.desktop_send_us)
            * i128::from(self.max_relative_drift_ppm)
            + 999_999)
            / 1_000_000;
        let uncertainty = u64::try_from((self.upper - self.lower + 1) / 2 + drift).ok()?;
        (uncertainty <= self.max_uncertainty_us).then_some((
            self.lower - drift,
            self.upper + drift,
            uncertainty,
        ))
    }

    fn transport(self, phone_send_us: u64, desktop_receive_us: u64) -> Option<(u64, u64)> {
        let (lower, upper, uncertainty) = self.bounds_at(desktop_receive_us)?;
        let delta = i128::from(desktop_receive_us) - i128::from(phone_send_us);
        // Reject timestamps whose uncertainty could put the write after the
        // read, or place the write before this calibration exchange began.
        if delta < upper || i128::from(phone_send_us) + lower < i128::from(self.desktop_send_us) {
            return None;
        }
        let duration = u64::try_from(delta - (lower + (upper - lower) / 2)).ok()?;
        Some((duration, uncertainty))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LatencyStats {
    pub samples: usize,
    pub p50_us: u64,
    pub p95_us: u64,
    pub max_us: u64,
    pub budget_us: u64,
    /// Maximum half-width of the clock offset interval in the sampled window.
    pub clock_uncertainty_us: u64,
}

#[derive(Clone, Copy)]
struct Window<const N: usize> {
    duration_us: [u64; N],
    uncertainty_us: [u64; N],
    next: usize,
    len: usize,
}

impl<const N: usize> Window<N> {
    const EMPTY: Self = Self {
        duration_us: [0; N],
        uncertainty_us: [0; N],
        next: 0,
        len: 0,
    };

    fn push(&mut self, duration_us: u64, uncertainty_us: u64) {
        self.duration_us[self.next] = duration_us;
        self.uncertainty_us[self.next] = uncertainty_us;
        self.next = (self.next + 1) % N;
        self.len = (self.len + 1).min(N);
    }

    fn stats(&self, budget_us: u64) -> Option<LatencyStats> {
        if self.len == 0 {
            return None;
        }
        let mut sorted = self.duration_us;
        let sorted = &mut sorted[..self.len];
        sorted.sort_unstable();
        // Nearest rank, including for very short windows.
        Some(LatencyStats {
            samples: self.len,
            p50_us: sorted[self.len.div_ceil(2) - 1],
            p95_us: sorted[self.len - self.len / 20 - 1],
            max_us: sorted[self.len - 1],
            budget_us,
            clock_uncertainty_us: *self.uncertainty_us[..self.len].iter().max()?,
        })
    }
}

/// Fixed-size windows of the most recent valid samples for each stage. Feed
/// each stage once per observed frame using matched timestamps. The capture,
/// encode and queue pairs are phone-local. Decode, FX and present are
/// desktop-local. Transport runs from phone socket send to desktop receipt.
/// Present can measure a submit boundary, which does not measure optical latency.
pub struct LatencyBudget<const N: usize = 120> {
    windows: [Window<N>; LatencyStage::ALL.len()],
    budgets_us: [u64; LatencyStage::ALL.len()],
    calibration: Option<ClockCalibration>,
}

impl<const N: usize> LatencyBudget<N> {
    /// Budgets are in [stage order](LatencyStage::ALL). Panics if `N` is zero.
    pub fn new(budgets_us: [u64; LatencyStage::ALL.len()]) -> Self {
        assert!(N > 0, "latency window capacity must be positive");
        Self {
            windows: [Window::EMPTY; LatencyStage::ALL.len()],
            budgets_us,
            calibration: None,
        }
    }

    /// Pass `None` to invalidate the transport window on calibration failure.
    pub fn set_calibration(&mut self, calibration: Option<ClockCalibration>) {
        let continuous = self
            .calibration
            .zip(calibration)
            .is_some_and(|(previous, next)| previous.bounds_at(next.validated_at_us).is_some());
        if !continuous {
            self.windows[LatencyStage::Transport as usize] = Window::EMPTY;
        }
        self.calibration = calibration;
    }

    /// Clear timing history and clock alignment on reconnect or clock reset.
    pub fn reset(&mut self) {
        self.windows.fill(Window::EMPTY);
        self.calibration = None;
    }

    /// Returns false when a pair is reversed, ambiguous, or uncalibrated.
    pub fn record(&mut self, stage: LatencyStage, start_us: u64, end_us: u64) -> bool {
        let sample = match stage {
            LatencyStage::Transport => self.calibration.and_then(|c| c.transport(start_us, end_us)),
            _ => end_us.checked_sub(start_us).map(|duration| (duration, 0)),
        };
        let Some((duration, uncertainty)) = sample else {
            return false;
        };
        self.windows[stage as usize].push(duration, uncertainty);
        true
    }

    /// An empty window or a transport stage without current calibration is
    /// unavailable. Sorts a stack copy so the ring order is preserved.
    pub fn stats(&self, stage: LatencyStage, desktop_now_us: u64) -> Option<LatencyStats> {
        if stage == LatencyStage::Transport {
            self.calibration?.bounds_at(desktop_now_us)?;
        }
        self.windows[stage as usize].stats(self.budgets_us[stage as usize])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exchange() -> ClockExchange {
        ClockExchange {
            desktop_send_us: 5_000,
            phone_receive_us: 105,
            phone_send_us: 115,
            desktop_receive_us: 5_020,
        }
    }

    #[test]
    fn cross_clock_requires_current_bounded_calibration() {
        let mut budget = LatencyBudget::<4>::new([20; 7]);
        let transport = LatencyStage::Transport;
        assert!(!budget.record(transport, 130, 5_045));
        assert!(budget.stats(transport, 5_045).is_none());
        assert!(ClockCalibration::from_exchange(exchange(), 100, 4, 0).is_none());
        budget.set_calibration(ClockCalibration::from_exchange(exchange(), 100, 5, 0));
        assert!(!budget.record(transport, 130, 5_031));
        assert!(!budget.record(transport, 99, 5_045));
        assert!(budget.record(transport, 130, 5_045));
        let stats = budget.stats(transport, 5_045).unwrap();
        assert_eq!(stats.p50_us, 15);
        assert_eq!(stats.clock_uncertainty_us, 5);
        assert!(budget.stats(transport, 5_121).is_none());
        budget.set_calibration(None);
        budget.set_calibration(ClockCalibration::from_exchange(exchange(), 100, 5, 0));
        assert!(budget.stats(transport, 5_045).is_none());
    }

    #[test]
    fn invalid_exchanges_and_drift_fail_closed() {
        let mut invalid = exchange();
        invalid.phone_send_us = 126;
        assert!(ClockCalibration::from_exchange(invalid, 100, 10, 0).is_none());
        invalid.phone_send_us = 104;
        assert!(ClockCalibration::from_exchange(invalid, 100, 10, 0).is_none());
        let calibration = ClockCalibration::from_exchange(exchange(), 10_000, 6, 1_000).unwrap();
        assert!(calibration.bounds_at(5_021).is_some());
        assert!(calibration.bounds_at(6_001).is_none());
    }

    #[test]
    fn percentiles_use_the_bounded_window_and_reset() {
        let mut budget = LatencyBudget::<20>::new([10; 7]);
        let decode = LatencyStage::Decode;
        assert!(!budget.record(decode, 6, 5));
        for duration in 1..=21 {
            assert!(budget.record(decode, 100, 100 + duration));
        }
        assert_eq!(
            budget.stats(decode, 121),
            Some(LatencyStats {
                samples: 20,
                p50_us: 11,
                p95_us: 20,
                max_us: 21,
                budget_us: 10,
                clock_uncertainty_us: 0,
            })
        );
        assert!(budget.stats(LatencyStage::Fx, 121).is_none());
        budget.reset();
        assert!(budget.stats(decode, 121).is_none());
    }
}

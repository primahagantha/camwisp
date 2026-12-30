/** Local staleness detector for shared-memory virtual camera consumers. */
#pragma once

#include <cstdint>

namespace phonecam::shm {

inline constexpr uint64_t kDefaultStalenessMs = 3000;

/**
 * Tracks whether a live shared-memory stream is making progress (`frameIndex`
 * or `ptsUs` advancing). If the desktop producer crashes abruptly while leaving
 * `FrameState::kLive` in shared memory, this detector holds the last frame for
 * `holdMs` (default 3000 ms) and then flips to stale so the virtual camera
 * switches to the disconnected slate.
 */
class StalenessTracker {
 public:
  explicit StalenessTracker(uint64_t holdMs = kDefaultStalenessMs)
      : holdMs_(holdMs) {}

  void Reset() {
    observed_ = false;
    previouslyLive_ = false;
    haveProgress_ = false;
    lastFrameIndex_ = 0;
    lastPtsUs_ = 0;
    lastProgressMs_ = 0;
    stale_ = false;
  }

  /**
   * Updates tracking state for the current read.
   * Returns true if the stream is currently live (either progressing or within
   * the `holdMs_` grace window), or false if not live / stalled past `holdMs_`.
   */
  bool Update(bool stateIsLive, uint64_t frameIndex, uint64_t ptsUs, uint64_t nowMs) {
    const bool progressed = observed_ &&
        (!previouslyLive_ || frameIndex != lastFrameIndex_ || ptsUs != lastPtsUs_);
    observed_ = true;
    previouslyLive_ = stateIsLive;
    lastFrameIndex_ = frameIndex;
    lastPtsUs_ = ptsUs;
    if (!stateIsLive) {
      haveProgress_ = false;
      stale_ = false;
      return false;
    }

    if (progressed) {
      haveProgress_ = true;
      lastProgressMs_ = nowMs;
      stale_ = false;
      return true;
    }

    // The first live snapshot can be left over from a terminated producer.
    if (!haveProgress_) return false;
    if ((nowMs - lastProgressMs_) >= holdMs_) {
      stale_ = true;
      return false;
    }

    return true;
  }

  bool IsStale() const { return stale_; }

 private:
  uint64_t holdMs_;
  bool observed_{false};
  bool previouslyLive_{false};
  bool haveProgress_{false};
  uint64_t lastFrameIndex_{0};
  uint64_t lastPtsUs_{0};
  uint64_t lastProgressMs_{0};
  bool stale_{false};
};

}  // namespace phonecam::shm

#pragma once
#include <array>
#include <cstddef>
#include <cstdint>

namespace camwisp::audio {
// Single-owner prototype for the render -> capture cable. The endpoint adapter
// must serialize access, provide a monotonic clock and invalidate on stream stop.
class CaptureQueue {
public:
    static constexpr std::size_t samples = 480; // 10 ms at 48 kHz
    static constexpr std::size_t capacity = 4;
    using Block = std::array<std::int16_t, samples>;

    void reset() noexcept {
        for (auto& entry : entries_) entry = {};
        head_ = count_ = 0;
        last_ = 0;
    }

    void submit(const Block& pcm, std::uint64_t now_ms) noexcept {
        expire(now_ms);
        if (count_ == capacity) discard();
        entries_[(head_ + count_) % capacity] = {pcm, now_ms};
        ++count_;
    }

    // Always fill a capture period, including on starvation or clock reset.
    bool read(Block& pcm, std::uint64_t now_ms) noexcept {
        expire(now_ms);
        if (!count_) {
            pcm.fill(0);
            return false;
        }
        pcm = entries_[head_].pcm;
        discard();
        return true;
    }

private:
    struct Entry { Block pcm{}; std::uint64_t time_ms{}; };
    std::array<Entry, capacity> entries_{};
    std::size_t head_{}, count_{};
    std::uint64_t last_{};

    void discard() noexcept {
        entries_[head_] = {};
        head_ = (head_ + 1) % capacity;
        --count_;
    }
    void expire(std::uint64_t now_ms) noexcept {
        if (now_ms < last_) reset();
        last_ = now_ms;
        while (count_ && now_ms - entries_[head_].time_ms >= 10 * capacity) discard();
    }
};
}

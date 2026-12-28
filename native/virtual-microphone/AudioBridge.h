#pragma once

// Per adapter. Caller serializes render, capture and state transitions.
// 48 kHz stereo PCM16 render -> stereo PCM32 capture. No files or heap.
class AudioBridge final {
    static constexpr unsigned limit = 48 * 40;
    short data[limit * 2]{};
    unsigned stamp[limit]{};
    unsigned head{}, count{};
    unsigned long long last{};
    bool playing{}, listening{}, blocked{}, muted{};

    void flush() noexcept {
        head = count = 0;
        for (auto& sample : data) sample = 0;
    }
    bool ready(unsigned long long ms) noexcept {
        if (ms < last || ms - last >= 40) flush();
        last = ms;
        while (count && static_cast<unsigned>(ms) - stamp[head] >= 40) {
            data[2 * head] = data[2 * head + 1] = 0;
            head = (head + 1) % limit;
            --count;
        }
        return playing && listening && !blocked && !muted;
    }
public:
    void running(bool capture, bool active) noexcept {
        bool& flag = capture ? listening : playing;
        if (!active || !flag) flush();
        flag = active;
    }
    void mute(bool value) noexcept {
        muted = value;
        flush();
    }
    void protect(bool value) noexcept {
        blocked = value;
        flush();
    }
    void render(const unsigned char* src, unsigned bytes, unsigned long long ms) noexcept {
        if (!ready(ms) || bytes % 4) return;
        if (bytes > limit * 4) {
            src += bytes - limit * 4;
            bytes = limit * 4;
        }
        while (bytes) {
            if (count == limit) {
                head = (head + 1) % limit;
                --count;
            }
            const unsigned tail = (head + count++) % limit;
            stamp[tail] = static_cast<unsigned>(ms);
            const unsigned i = tail * 2;
            for (unsigned ch = 0; ch < 2; ++ch) {
                data[i + ch] = static_cast<short>(src[0] | (src[1] << 8));
                src += 2;
            }
            bytes -= 4;
        }
    }
    void capture(unsigned char* dst, unsigned bytes, unsigned long long ms) noexcept {
        if (ready(ms) && bytes % 8 == 0) {
            while (bytes && count) {
                for (unsigned ch = 0; ch < 2; ++ch) {
                    auto& sample = data[head * 2 + ch];
                    *dst++ = 0;
                    *dst++ = 0;
                    *dst++ = static_cast<unsigned char>(sample);
                    *dst++ = static_cast<unsigned char>(static_cast<unsigned short>(sample) >> 8);
                    sample = 0;
                }
                head = (head + 1) % limit;
                --count;
                bytes -= 8;
            }
        }
        while (bytes--) *dst++ = 0;
    }
};

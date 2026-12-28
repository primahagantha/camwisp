#include "AudioBridge.h"
#include <array>
#include <algorithm>

int main() {
    AudioBridge bridge;
    const unsigned char pcm[] = {0x23, 0x41, 0x05, 0x80};
    using Frame = std::array<unsigned char, 8>;
    const Frame expected{0, 0, 0x23, 0x41, 0, 0, 0x05, 0x80};
    const Frame silence{};
    auto read = [&](unsigned ms) {
        Frame out;
        out.fill(0xff);
        bridge.capture(out.data(), 8, ms);
        return out;
    };
    auto write = [&](unsigned ms) { bridge.render(pcm, 4, ms); };
    bridge.running(false, true);
    write(0);
    bridge.running(true, true);
    if (read(1) != silence) return 1;
    write(1);
    if (read(2) != expected || read(2) != silence) return 2;
    write(3);
    bridge.mute(true);
    write(4);
    bridge.mute(false);
    if (read(4) != silence) return 3;
    write(5);
    bridge.protect(true);
    bridge.running(false, false);
    bridge.running(false, true);
    write(6);
    if (read(6) != silence) return 4;
    bridge.protect(false);
    write(7);
    if (read(47) != silence) return 5;
    write(50);
    if (read(49) != silence) return 6;
    write(51);
    bridge.running(true, false);
    bridge.running(true, true);
    if (read(52) != silence) return 7;
    for (int n = 0; n < 10000; ++n) {
        unsigned char frame[] = {static_cast<unsigned char>(n), 0, 0, 0};
        bridge.render(frame, 4, 60);
    }
    for (int n = 10000 - 1920; n < 10000; ++n) {
        if (read(61)[2] != static_cast<unsigned char>(n)) return 8;
    }
    if (read(61) != silence) return 9;
    bridge.render(pcm, 3, 62);
    if (read(62) != silence) return 10;
    write(63);
    std::array<unsigned char, 16> output;
    output.fill(0xff);
    bridge.capture(output.data(), 16, 64);
    if (!std::equal(expected.begin(), expected.end(), output.begin()) ||
        !std::equal(silence.begin(), silence.end(), output.begin() + 8)) return 11;
    write(65);
    bridge.render(pcm, 4, 91);
    if (read(106) != expected || read(106) != silence) return 12;
    write(109);
    bridge.running(false, false);
    bridge.running(false, true);
    if (read(110) != silence) return 13;
    return 0;
}

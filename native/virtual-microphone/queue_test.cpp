#include "CaptureQueue.h"
using Queue = camwisp::audio::CaptureQueue;
int main() {
    Queue q;
    Queue::Block data{}, out{}, silence{};
    out.fill(123);
    if (q.read(out, 0) || out != silence) return 1;
    for (int n = 1; n <= 9; ++n) {
        data.fill(static_cast<short>(n));
        q.submit(data, n);
    }
    for (int n = 6; n <= 9; ++n) {
        data.fill(static_cast<short>(n));
        if (!q.read(out, 10) || out != data) return 2;
    }
    q.submit(data, 20);
    q.submit(data, 30);
    if (!q.read(out, 60) || out != data || q.read(out, 60) || out != silence) return 3;
    q.submit(data, 80);
    if (q.read(out, 120) || out != silence) return 4;
    q.submit(data, 150);
    if (q.read(out, 1) || out != silence) return 5;
    q.submit(data, 20);
    q.reset();
    if (q.read(out, 21) || out != silence) return 6;
    for (int n = 0; n < 100000; ++n) {
        data.fill(static_cast<short>(n % 32768));
        q.submit(data, n * 10);
        if (!q.read(out, n * 10 + 1) || out != data) return 7;
    }
}

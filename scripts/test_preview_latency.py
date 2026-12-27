import unittest
from preview_latency import report


class TestPreview(unittest.TestCase):
    def setUp(self):
        self.frames = []
        rotation = mirror = 0
        for i in range(300):
            if i % 70 == 11:
                rotation = (rotation + 90) % 360
            if i % 70 == 46:
                mirror ^= 1
            self.frames.append([i, i*33, i*33000, i*33000+2130000, rotation, mirror, 0])
        self.samples = [[t, t+9000000, t+100000, (t+2100000)//1000]
                        for t in range(0, 9000000, 500000)]
        self.clocks = [[16000, 0], [16000, 0]]

    def run_report(self):
        return report(self.frames, self.samples, self.clocks)

    def test_timebase_and_transforms(self):
        r = self.run_report()
        self.assertEqual(r["preview_ms"], {"p50": 130, "p95": 130})
        self.assertEqual(r["encoder_ms"]["p50"], 100)
        self.assertEqual(r["transform_ms"], dict(rotation=[33]*4, mirror=[33]*4))

    def test_reject_ambiguous_timebase(self):
        for s in self.samples:
            s[1] = s[2]
        self.assertRaisesRegex(ValueError, "ambiguous", self.run_report)

    def test_reject_clock_jump(self):
        self.clocks[1][1] = 6000
        self.assertRaisesRegex(ValueError, "calibration", self.run_report)

    def test_reject_missing_flip(self):
        for f in self.frames:
            f[5] = 0
        self.assertRaisesRegex(ValueError, "missing transform", self.run_report)

    def test_reject_reordered_pts(self):
        self.frames[3][2] = 0
        self.assertRaisesRegex(ValueError, "discontinuity", self.run_report)


if __name__ == "__main__":
    unittest.main()

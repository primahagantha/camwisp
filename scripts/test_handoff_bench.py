import unittest
from handoff_bench import stress, verify_requests


class HandoffTest(unittest.TestCase):
    def setUp(self):
        self.rows = [[i, i*1000//30, i*1000000//30] for i in range(1801)]
        self.commands = [(n, "back" if n % 80 == 50 else "front") for n in range(450, 1250, 40)]
        self.events = [["LABSTART", "front", "0", "1", "2", "3"]]
        for n, lens in self.commands:
            self.events.append(["LABLENS", lens, str(self.rows[n+1][2]), "1", "2", "3"])

    def report(self):
        return stress(self.rows, self.commands, self.events)

    def test_does_not_hide_switch_stalls(self):
        for row in self.rows[451:]:
            row[1] += 600
        result = self.report()
        self.assertAlmostEqual(result["before"]["preview_fps"], 30, delta=.01)
        self.assertLess(result["overall"]["preview_fps"], 30)
        self.assertEqual(result["gaps_ms"][0], 633)

    def test_burst_needs_matching_phone_receipts_in_window(self):
        expected = ["back", "front"] * 3
        rows = [["LABREQ", lens, str(100 + i)] for i, lens in enumerate(expected)]
        verify_requests(rows, 100, 106, expected)
        for invalid in ([], rows[:-1], rows * 2, [["LABSTART", "front", "100"]]):
            self.assertRaises(ValueError, verify_requests, invalid, 100, 106, expected)
        self.assertRaises(ValueError, verify_requests, rows, 101, 107, expected)

    def test_rejects_reconnect(self):
        self.events[-1][-1] = "4"
        self.assertRaises(ValueError, self.report)

    def test_requires_every_switch(self):
        self.events.pop()
        self.assertRaises(ValueError, self.report)

    def test_missing_frame(self):
        self.rows.pop(400)
        self.assertRaises(ValueError, self.report)

    def test_timestamp_reset(self):
        self.rows[3][2] = 0
        self.assertRaises(ValueError, self.report)


if __name__ == "__main__":
    unittest.main()

"""Aggregate-only lab analysis of the fixed 1800-frame lens stress protocol."""
import argparse
import json
from pathlib import Path

from preview_latency import calibrated_age, percentiles


def cadence(rows):
    elapsed = rows[-1][1] - rows[0][1]
    if elapsed <= 0:
        raise ValueError("invalid preview duration")
    intervals = [b[1]-a[1] for a, b in zip(rows, rows[1:])]
    return dict(preview_fps=round((len(rows)-1)*1000/elapsed, 2),
                pts_fps=round((len(rows)-1)*1000000/(rows[-1][2]-rows[0][2]), 2),
                interval_ms=percentiles(intervals), max_ms=max(intervals))


def stress(rows, commands, events):
    if len(rows) < 1801 or any(r[0] != n for n, r in enumerate(rows)):
        raise ValueError("incomplete preview")
    if any(b[1] < a[1] or b[2] <= a[2] for a, b in zip(rows, rows[1:])):
        raise ValueError("timestamp discontinuity")
    expected = [(450+40*i, "front" if i%2 else "back") for i in range(20)]
    if commands != expected:
        raise ValueError("missing or out-of-order requests")
    if not events or events[0][:2] != ["LABSTART", "front"]:
        raise ValueError("missing front start")
    if any(e[0] != "LABLENS" or len(e) != 6 or e[3:] != events[0][3:] for e in events[1:]):
        raise ValueError("encoder or connection changed")
    if [e[1] for e in events[1:21]] != [lens for _, lens in expected] or events[-1][1] != "front":
        raise ValueError("lens sequence mismatch")
    gaps = []
    for (n, _), event in zip(commands, events[1:21]):
        if not rows[n][2] <= int(event[2]) < rows[n+40][2]:
            raise ValueError("handoff outside command window")
        gaps.append(max(b[1]-a[1] for a, b in zip(rows[n:n+40], rows[n+1:n+41])))
    return dict(before=cadence(rows[30:450]), after=cadence(rows[1480:1800]),
                overall=cadence(rows), gaps_ms=gaps, switch_ms=percentiles(gaps))


def verify_requests(traces, start, end, expected):
    """A desktop enqueue marker alone cannot prove phone-side delivery."""
    received = sorted((int(row[2]), row[1]) for row in traces
                      if row[0] == "LABREQ" and start <= int(row[2]) < end)
    if not expected or [lens for _, lens in received] != expected:
        raise ValueError("unverified burst delivery")


def analyze(prefix):
    def read(suffix):
        return Path(prefix+suffix).read_text(encoding="utf-8-sig").splitlines()
    log = [line.split() for line in read("-live.log") if line.strip()]
    rows = [list(map(int, line[:4])) for line in log if line[0].isdigit()]
    commands = [(int(line[1]), line[3]) for line in log if line[0] == "switch"]
    states = [line for line in log if line[0] == "state"]
    if not states or states[-1][2] != "front" or any(s[-1] != "true" for s in states):
        raise ValueError("streaming state lost or missing")
    if not rows or [line[1] for line in log if line[0] == "burst"] != ["1350"]:
        raise ValueError("missing burst or preview")
    traces = [line.split() for line in read("-trace.log") if line.strip()]
    if len(rows) < 1801:
        raise ValueError("incomplete preview")
    verify_requests(traces, rows[1350][2], rows[1480][2], ["back", "front"] * 3)
    events = sorted((e for e in traces if e[0] in ("LABSTART", "LABLENS")
                     and rows[0][2]-500000 <= int(e[2]) <= rows[-1][2]), key=lambda e: int(e[2]))
    samples = [list(map(int, e[1:])) for e in traces if e[0] == "LABCLK"
               and rows[0][2] <= int(e[1]) <= rows[-1][2]]
    clocks = [list(map(int, read(f"-clock{i}.txt")[0].split()[:2])) for i in (1, 2)]
    age, _ = calibrated_age(rows, samples, clocks)
    return dict(stress(rows, commands, events), age_ms=percentiles(age),
                startup_ms=rows[0][3]//1000-int(read("-start")[0]))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("prefix", nargs="+")
    for path in parser.parse_args().prefix:
        print(json.dumps(analyze(path)))

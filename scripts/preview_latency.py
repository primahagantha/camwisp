"""Offline, aggregate-only analysis of CamWisp lab timestamps. No ADB or network."""
import argparse
import json
import math
import re
import statistics
from pathlib import Path


def percentiles(samples):
    if not samples:
        raise ValueError("missing samples")
    values = sorted(samples)
    return {f"p{p}": round(values[math.ceil(len(values)*p/100)-1], 1) for p in (50, 95)}


def calibrated_age(frames, samples, clocks):
    if len(frames) < 30 or len(samples) < 3 or len(clocks) != 2:
        raise ValueError("incomplete capture")
    if any(b[2] <= a[2] or b[3] < a[3] for a,b in zip(frames, frames[1:])):
        raise ValueError("timestamp discontinuity")
    if any(not 0 < c[0] < 50000 for c in clocks) or abs(clocks[0][1]-clocks[1][1]) > 5000:
        raise ValueError("clock calibration out of budget")
    # Reject unknown PTS timebases instead of silently subtracting unrelated clocks.
    domains = [j for j in [1,2] if all(0 <= s[j]-s[0] <= 5000000 for s in samples)]
    if len(domains) != 1:
        raise ValueError("ambiguous or unknown source clock")
    domain = domains[0]
    wall = [s[3]*1000-s[domain] for s in samples]
    if max(wall)-min(wall)>5000:
        raise ValueError("phone clock jump")
    offset = statistics.median(wall) + statistics.mean(c[1] for c in clocks)
    age = [(f[3]-f[2]-offset)/1000 for f in frames]
    if min(age)<0:
        raise ValueError("negative age")
    return age, domain


def report(frames, samples, clocks):
    age, domain = calibrated_age(frames, samples, clocks)
    delays = {"rotation": [], "mirror": []}
    for i in range(10, min(len(frames),280),35):
        key = "rotation" if (i//35)%2 == 0 else "mirror"
        field = 4 if key == "rotation" else 5
        t = next((f[1] for f in frames[i+1:i+35] if f[field]!=frames[i][field]), None)
        if t is None:
            raise ValueError("missing transform")
        delays[key].append(t-frames[i][1])
    if any(len(v)!=4 for v in delays.values()):
        raise ValueError("incomplete transform matrix")
    return dict(frames=len(frames), clock=["","boot","monotonic"][domain],
                calibration_ms=round(max(c[0] for c in clocks)/2000+1+abs(clocks[0][1]-clocks[1][1])/1000,1),
                preview_ms=percentiles(age), encoder_ms=percentiles([(s[domain]-s[0])/1000 for s in samples]),
                interval_ms=percentiles([b[1]-a[1] for a,b in zip(frames,frames[1:])]),
                transform_ms=delays)


def analyze(prefix):
    def read(suffix):
        return Path(str(prefix)+suffix).read_text(encoding="utf-8-sig")
    frames = [[int(x) if x not in ("true","false") else int(x=="true") for x in line.split()]
              for line in read("-live.log").splitlines() if line[:1].isdigit()]
    samples = [[int(x) for x in row] for row in re.findall(r"LABCLK (\d+) (\d+) (\d+) (\d+)",read("-android-clock.txt"))
               if frames and frames[0][2] <= int(row[0]) <= frames[-1][2]]
    clocks = [list(map(int,read(f"-clock{i}.txt").split()[:2])) for i in (1,2)]
    return report(frames,samples,clocks)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("prefix", nargs="+")
    for path in parser.parse_args().prefix:
        print(json.dumps(analyze(path)))


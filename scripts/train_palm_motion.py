"""Fit an eight-observation motion veto on local pose_probe traces. No network."""
import csv
import math
import random
from pathlib import Path


def windows(split):
    for label in range(3):
        path = Path(f"target/clips-{split}-{label}.motion.csv")
        with path.open() as f:
            history = []
            for index, pose, x, y, _, _ in csv.reader(f):
                i = int(index)
                if i % 30 == 0 or pose != "OpenPalm":
                    history.clear()
                if pose != "OpenPalm":
                    continue
                history.append((float(x), float(y)))
                if len(history) < 8:
                    continue
                a = history[-8:]
                dx = abs(a[-1][0] - a[0][0])
                dy = abs(a[-1][1] - a[0][1])
                length = sum(math.dist(p, q) for p, q in zip(a, a[1:]))
                yield [1, min(dx*10, 3), min(dy*10, 3), min(length*5, 3)], int(label == 2)


def prob(x, weights):
    return 1/(1+math.exp(-sum(a*b for a,b in zip(x, weights))))


if __name__ == "__main__":
    train = list(windows("train"))
    weights = [0.0]*4
    rng = random.Random(181)
    for epoch in range(70):
        rng.shuffle(train)
        for x, y in train:
            delta = (y-prob(x, weights))*.1/(1+epoch*.1)
            for i, a in enumerate(x):
                weights[i] += delta*a
    print([round(v, 6) for v in weights])
    for split in ("train", "val"):
        data = list(windows(split))
        for y in (0, 1):
            scores = [prob(x,weights) for x,label in data if label == y]
            print(split, y, len(scores), sum(s >= .9 for s in scores))

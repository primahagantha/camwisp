"""Offline logistic speech gate calibration on Speech Commands v0.02 (CC BY 4.0, Pete Warden).
Run python scripts/train_voice.py target/speech-commands-180.zip. No recordings exported.
"""
import array
import hashlib
import io
import math
import random
import sys
import wave
import zipfile

rng = random.Random(180)


def samples(z, name):
    with wave.open(io.BytesIO(z.read(name))) as f:
        assert (f.getframerate(), f.getsampwidth(), f.getnchannels()) == (16000, 2, 1)
        x = array.array("h", f.readframes(f.getnframes()))
        if sys.byteorder != "little":
            x.byteswap()
        return x


def block(x):
    i = rng.randrange(len(x) - 159)
    return x[i:i+160]


def normalize(x):
    rms = math.sqrt(sum(v*v for v in x)/160)
    return [v/max(1, rms) for v in x]


def features(x):
    x = normalize(x)
    return [1, sum((a < 0) != (b < 0) for a, b in zip(x, x[1:]))/160,
            max(map(abs, x))/5] + [sum(a*b for a, b in zip(x, x[k:]))/160 for k in (1, 4, 8, 16, 32)]


def dataset(z, heldout):
    noises = ["running_tap"] if heldout else ["exercise_bike", "doing_the_dishes", "pink_noise", "white_noise"]
    noise = [samples(z, "_background_noise_/"+n+".wav") for n in noises]
    names = []
    for name in sorted(z.namelist()):
        if "_nohash_" in name and name.endswith(".wav"):
            speaker = name.split("/")[-1].split("_")[0]
            if (int(hashlib.sha256(speaker.encode()).hexdigest(), 16) % 5 == 0) == heldout:
                names.append(name)
    rows = []
    for name in rng.sample(names, 400 if heldout else 1600):
        x = samples(z, name)
        if len(x) < 160:
            continue
        peak = max(map(abs, x))
        for _ in range(8):
            speech = block(x)
            if sum(v*v for v in speech) < 160*(peak*.07)**2 or not peak:
                continue
            n = rng.choice(noise)
            bg = normalize(block(n))
            gain = 10**(rng.uniform(0, 20)/20)
            rows.append((features([a*gain+b for a, b in zip(normalize(speech), bg)]), 1))
            rows.append((features(block(n)), 0))
    return rows


def score(x):
    return 1/(1+math.exp(-sum(a*b for a, b in zip(x, weights))))


if __name__ == "__main__":
    with zipfile.ZipFile(sys.argv[1]) as archive:
        train = dataset(archive, False)
        test = dataset(archive, True)
    weights = [0.0]*8
    for epoch in range(35):
        rng.shuffle(train)
        for x, y in train:
            d = (y-score(x))*.12/(1+epoch*.1)
            for i, a in enumerate(x):
                weights[i] += d*a
    print(len(train), len(test), [round(w, 6) for w in weights])
    for data in (train, test):
        for y in (0, 1):
            scores = [score(x) for x, label in data if label == y]
            print(y, sum(s >= .5 for s in scores), len(scores))

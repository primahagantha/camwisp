"""Offline neural speech gate calibration on Speech Commands v0.02 (CC BY 4.0, Pete Warden).
Run uv run --with numpy==2.3.5 scripts/train_voice.py target/speech-commands-180.zip. No recordings exported.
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
            max(map(abs, x))/5] + [sum(a*b for a, b in zip(x, x[k:]))/160 for k in (1, 4, 8, 16, 32)] + [
                max(sum(a*b for a,b in zip(x,x[k:]))/160 for k in range(24, 101, 4)),
                sum(abs(a-b) for a,b in zip(x,x[1:]))/160,
                sum(abs(a) for a in x)/160,
                max(sum(a*a for a in x[i:i+40])/160 for i in range(0,160,40))]


def dataset(z, heldout, fresh=False):
    rng.seed(181 + int(heldout))
    noises = ["running_tap"] if heldout else ["exercise_bike", "doing_the_dishes", "pink_noise", "white_noise"]
    noise = [samples(z, "_background_noise_/"+n+".wav") for n in noises]
    names = []
    for name in sorted(z.namelist()):
        if "_nohash_" in name and name.endswith(".wav"):
            speaker = name.split("/")[-1].split("_")[0]
            if (int(hashlib.sha256(speaker.encode()).hexdigest(), 16) % 5 == 0) == heldout:
                names.append(name)
    rows = []
    selected = rng.sample(names, 1000 if heldout else 4000)
    if fresh:
        used = {n.split("/")[-1].split("_")[0] for n in selected}
        remaining = [n for n in names if n.split("/")[-1].split("_")[0] not in used]
        selected = rng.sample(remaining, min(600, len(remaining)))
    for name in selected:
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


if __name__ == "__main__":
    import numpy as np
    with zipfile.ZipFile(sys.argv[1]) as archive:
        train = dataset(archive, False)
        test = dataset(archive, True)
        fresh = dataset(archive, True, True)
    x,y=(np.asarray(a) for a in zip(*train))
    base=[.464463,-8.227047,2.544048,-.949331,2.024052,-.232976,-1.379431,-2.417629]
    mu=x.mean(0)
    std=x.std(0)
    mu[0],std[0]=0,1
    xx=(x-mu)/std
    gen=np.random.default_rng(181)
    w=gen.normal(0,.3,(12,24))
    v=gen.normal(0,.3,24)
    for epoch in range(11):
        for idx in np.array_split(gen.permutation(len(x)),160):
            h=np.tanh(xx[idx]@w)
            d=(y[idx]-1/(1+np.exp(-(h@v))))/len(idx)
            w+=.09*(xx[idx].T@((1-h*h)*v*d[:,None])-.0003*w)
            v+=.09*(d@h-.0003*v)

    w = w/std[:,None]
    w[0] -= mu@w
    w, v = np.round(w,6), np.round(v,6)
    print(w.T.tolist())
    print(v.tolist())
    for label, data in zip(("train", "validation", "extra speakers"), (train,test,fresh)):
        t,l = (np.asarray(a) for a in zip(*data))
        baseline = t[:,:8] @ base
        score = .65*baseline + .35*(np.tanh(t@w)@v) - .10
        for name, res in (("old", baseline), ("new", score)):
            print(label, name, "speech windows", sum(l==1), "hits", sum((res>=0)&(l==1)), "false opens", sum((res>=0)&(l==0)))

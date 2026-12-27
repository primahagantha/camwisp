"""Fit only the RGB landmark XY head. Offline experiment, no packaging or model installation."""
import hashlib
import json
import random
import sys
import zipfile
from pathlib import Path

import cv2
import numpy as np
import onnx
import onnxruntime as ort
from onnx import numpy_helper

SOURCE = "db0898ae717b76b075d9bf563af315b29562e11f8df5027a1ef07b02bef6d81c"


def crops(archive, split, limit, seen):
    # Keep adjacent numbered frames together, even across the dataset's train/val folders.
    names = sorted(n for n in archive.namelist() if n.endswith(".txt") and "/labels/" in n)
    random.Random(182).shuffle(names)
    count = 0
    for name in names:
        group = int(Path(name).stem.split("_")[-1]) // 100
        fold = int(hashlib.sha256(str(group).encode()).hexdigest(), 16) % 10
        if split != ("test" if fold == 0 else "dev" if fold == 1 else "train"):
            continue
        label = np.fromstring(archive.read(name).decode(), sep=" ")
        if label.size != 68:
            continue
        points = label[5:].reshape(21, 3)
        if not np.all(points[:, 2] == 2) or not np.isfinite(points).all():
            continue
        raw = archive.read(name.replace("/labels/", "/images/")[:-4] + ".jpg")
        digest = hashlib.sha256(raw).digest()
        if digest in seen:
            continue
        seen.add(digest)
        image = cv2.imdecode(np.frombuffer(raw, np.uint8), cv2.IMREAD_COLOR)
        xy = points[:, :2] * image.shape[1::-1]
        dx, dy = xy[9] - xy[0]
        if np.hypot(dx, dy) < 5:
            continue
        rotation = cv2.getRotationMatrix2D((0, 0), np.degrees(np.arctan2(dx, -dy)), 1)
        aligned = xy @ rotation[:, :2].T
        scale = 224 / (np.ptp(aligned, axis=0).max() * 1.5)
        rotation *= scale
        rotation[:, 2] = 112 - scale * (aligned.min(0) + aligned.max(0)) / 2
        crop = cv2.warpAffine(image, rotation, (224, 224))
        yield crop[:, :, ::-1][None].astype(np.float32) / 255, (aligned * scale + rotation[:, 2]).ravel()
        count += 1
        if count == limit:
            return
    raise ValueError(f"Only {count} eligible examples in {split}")


def session(model):
    options = ort.SessionOptions()
    options.intra_op_num_threads = 1
    return ort.InferenceSession(model.SerializeToString(), options, providers=["CPUExecutionProvider"])


def metrics(error):
    distance = np.linalg.norm(error.reshape(-1, 21, 2), axis=-1)
    return dict(images=len(distance), mean_px=float(distance.mean()),
                pck10=float((distance <= 10).mean()), p95_px=float(np.percentile(distance, 95)))


def main(dataset, source, output):
    output.mkdir(parents=True, exist_ok=True)
    destination = output / source.name
    if destination.resolve() == source.resolve():
        raise ValueError("Use a separate experiment directory")
    if hashlib.sha256(source.read_bytes()).hexdigest() != SOURCE:
        raise ValueError("Expected OpenCV Zoo handpose_estimation_mediapipe_2023feb")
    model = onnx.load(source)
    head = next(n for n in model.graph.node if n.output[0] == "Identity")
    weight = next(i for i in model.graph.initializer if i.name == head.input[1])
    w = numpy_helper.to_array(weight).copy()
    assert head.op_type == "Gemm" and w.shape == (672, 63)
    xy = np.arange(63) % 3 != 2
    model.graph.output.append(onnx.helper.make_tensor_value_info(head.input[0], onnx.TensorProto.FLOAT, [1, 672]))
    baseline = session(model)
    del model.graph.output[-1]
    seen = set()
    report = {"source": SOURCE, "dataset": hashlib.sha256(dataset.read_bytes()).hexdigest()}
    with zipfile.ZipFile(dataset) as archive:
        def collect(split, count, candidate=None):
            rows = []
            for image, target in crops(archive, split, count, seen):
                feed = {baseline.get_inputs()[0].name: image}
                pred, score, hand, world, hidden = baseline.run(None, feed)
                if candidate:
                    new, *other = candidate.run(None, feed)
                    for a, b in zip(other + [new[:, ~xy]], [score, hand, world, pred[:, ~xy]]):
                        np.testing.assert_allclose(a, b, atol=1e-5)
                    hidden = target - new[0, xy]
                rows.append((hidden.ravel(), target - pred[0, xy]))
            return [np.stack(column).astype(float) for column in zip(*rows)]

        x, y = collect("train", 3000)
        dev_x, dev_y = collect("dev", 500)
        gram = x.T @ x
        ridge = np.eye(len(gram)) * np.trace(gram) / len(gram)
        best = metrics(dev_y)["mean_px"]
        delta = None
        for penalty in (.01, .1, 1, 10, 100, 1000):
            change = np.linalg.solve(gram + penalty * ridge, x.T @ y)
            result = metrics(dev_y - dev_x @ change)
            print("dev", penalty, result, flush=True)
            if result["mean_px"] < best:
                best, delta, report["penalty"] = result["mean_px"], change, penalty
        if delta is None:
            raise ValueError("No improvement on development split")
        w[:, xy] += delta
        weight.CopyFrom(numpy_helper.from_array(w, weight.name))
        onnx.checker.check_model(model)
        onnx.save(model, destination)
        candidate = session(onnx.load(destination))
        new, old = collect("test", 600, candidate)
        report.update(before=metrics(old), after=metrics(new), train=len(x),
                      candidate=hashlib.sha256(destination.read_bytes()).hexdigest())
        print(report)
        (output / "metrics.json").write_text(json.dumps(report, indent=2))


if __name__ == "__main__":
    main(*map(Path, sys.argv[1:]))

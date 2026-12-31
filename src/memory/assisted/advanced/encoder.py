# Copyright (C) 2026 Micah Robertson
# SPDX-License-Identifier: MIT

"""Embedded offline worker for one explicitly requested Memory pickup."""
import hashlib
import json
import os
from pathlib import Path
import sys


def pinned(path, size, digest):
    # Give the inference library exactly the bytes that passed verification.
    with path.open("rb") as file:
        data = file.read(size + 1)
    if len(data) != size or hashlib.sha256(data).hexdigest() != digest:
        raise ValueError("unexpected model file")
    return data


def scores():
    if sys.version_info[:2] != (3, 12):
        raise RuntimeError("requires Python 3.12")
    packages, model = map(Path, sys.argv[1:])
    os.environ.update(
        HF_HUB_OFFLINE="1", HF_HUB_DISABLE_TELEMETRY="1", DO_NOT_TRACK="1",
        TOKENIZERS_PARALLELISM="false", OPENBLAS_NUM_THREADS="1",
    )
    sys.path.append(str(packages))
    import numpy as np
    import onnxruntime as ort
    import tokenizers

    ort.disable_telemetry_events()
    # The 1.32.0 macOS wheel is ARM64 only. Keep an exact pin for Intel Python.
    intel_mac = sys.platform == "darwin" and os.uname().machine == "x86_64"
    runtime = "1.23.2" if intel_mac else "1.32.0"
    if (np.__version__, ort.__version__, tokenizers.__version__) != (
        "2.5.5", runtime, "0.21.4"
    ):
        raise RuntimeError("unexpected encoder versions")

    tokenizer = tokenizers.Tokenizer.from_buffer(pinned(
        model / "tokenizer.json", 711396,
        "d241a60d5e8f04cc1b2b3e9ef7a4921b27bf526d9f6050ab90f9267a1f9e5c66",
    ))
    tokenizer.enable_padding()
    tokenizer.enable_truncation(max_length=512)
    options = ort.SessionOptions()
    options.intra_op_num_threads = 2
    session = ort.InferenceSession(
        pinned(
            model / "model_optimized.onnx", 66465124,
            "51f1bd0addd6e859e42c2c8021a5e5461385bb676a649f4b269aa445449f2431",
        ),
        sess_options=options,
        providers=["CPUExecutionProvider"],
    )

    rows = json.loads(sys.stdin.buffer.read(1024 * 1024 + 1).decode("utf-8"))
    if not isinstance(rows, list) or not 2 <= len(rows) <= 65:
        raise ValueError("invalid batch")
    vectors = []
    for start in range(0, len(rows), 8):
        batch = tokenizer.encode_batch(rows[start:start + 8])
        if any(item.overflowing for item in batch):
            raise ValueError("passage would be truncated")
        ids = np.asarray([item.ids for item in batch], dtype=np.int64)
        mask = np.asarray([item.attention_mask for item in batch], dtype=np.int64)
        outputs = session.run(None, {
            "input_ids": ids, "attention_mask": mask, "token_type_ids": np.zeros_like(ids),
        })
        vectors.append(outputs[0][:, 0, :].copy())

    matrix = np.concatenate(vectors).astype(np.float64)
    if matrix.shape != (len(rows), 384):
        raise ValueError("unexpected embedding shape")
    matrix /= np.linalg.norm(matrix, axis=1, keepdims=True)
    return (matrix[1:] @ matrix[0]).clip(-1.0, 1.0).tolist()


if __name__ == "__main__":
    # Reserve stdout for the complete response. Discard library diagnostics.
    with os.fdopen(os.dup(1), "wb") as output, open(os.devnull, "wb") as sink:
        os.dup2(sink.fileno(), 1)
        os.dup2(sink.fileno(), 2)
        output.write(json.dumps(scores(), allow_nan=False).encode("ascii"))

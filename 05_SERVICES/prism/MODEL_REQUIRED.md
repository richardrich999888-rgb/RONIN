# PRISM: Model Installation Requirements

## Current Status

| Backend     | Status      | Notes                                          |
|-------------|-------------|------------------------------------------------|
| Synthetic   | ✅ Installed | Deterministic score from SHA-256 hash (tests) |
| ONNX text   | ✅ Installed | onnxruntime 1.24.4, used for text detection    |
| torch/timm  | ❌ Missing   | Required for EfficientNet-B4 vision inference  |
| GPU (CUDA)  | ❌ Missing   | Optional acceleration for torch backend        |

## What is Missing

`torch==2.3.0` and `timm==1.0.3` are not installed in this environment.
These are required for image and video deepfake detection via EfficientNet-B4.

## Installation (Production)

```bash
pip install torch==2.3.0 torchvision==0.18.0 timm==1.0.3 \
  Pillow==10.3.0 numpy==1.26.4 opencv-python-headless==4.9.0.80
```

Full list in `requirements.txt`.

## STQC Accuracy Disclaimer

**The default vision backend is EfficientNet-B4 pretrained on ImageNet.**
ImageNet pretraining gives a general-purpose feature extractor; it does NOT
confer deepfake-detection capability. Classification results from this
backend MUST NOT be cited as deepfake-detection accuracy in any regulatory,
investor, or compliance submission.

To enable genuine deepfake detection (≥90% on FaceForensics++):

1. Obtain a FaceForensics++-trained checkpoint (e.g. from the FF++ authors
   or a fine-tuned checkpoint trained on FF++ / DFDC / Celeb-DF).
2. Set `PRISM_CHECKPOINT_URL` to a reachable HTTPS URL for that `.pth` file.
   The service downloads and loads it at startup automatically.
3. Only after loading a deepfake-specific checkpoint may STQC deepfake
   accuracy figures be reported.

The text detection pipeline (CAPE / EACD / MPCV + ONNX TF-IDF classifier)
is independent of the vision backend. Its accuracy metrics stand as
reported in `reports/prism_accuracy_report.md`.

## Environment Variables

| Variable                  | Default                             | Purpose                              |
|---------------------------|-------------------------------------|--------------------------------------|
| `PRISM_MODEL_MODE`        | `synthetic`                         | `synthetic`, `onnx`, or `torch`      |
| `PRISM_CHECKPOINT_URL`    | *(empty)*                           | URL for deepfake-trained .pth file   |
| `PRISM_ONNX_FALLBACK_PATH`| `<repo>/services/prism/models/fallback.onnx` | Path to fallback ONNX model |
| `PRISM_DEVICE`            | `cpu`                               | `cpu` or `cuda`                      |
| `PRISM_PORT`              | `8085`                              | Listen port                          |

## Latency Benchmarks

See `benchmarks/reports/prism_latency_comparison.json` for measured latency
across backends on the development machine. Run `python3 scripts/benchmark_latency.py`
to regenerate.

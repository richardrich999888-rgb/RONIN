#!/usr/bin/env python3
"""
Generate a quantised ONNX fallback model for PRISM at Docker build time.

Usage (called from Dockerfile):
    python scripts/generate_fallback_onnx.py --output /models/fallback.onnx

Requires: torch, timm, onnx, onnxruntime
"""

import argparse
import os
import sys

_IMAGE_SIZE = 380  # EfficientNet-B4 native input


def generate(output_path: str) -> None:
    try:
        import torch
        import timm
        import onnx
        from onnxruntime.quantization import QuantType, quantize_dynamic
    except ImportError as exc:
        print(f"[generate_fallback_onnx] Missing dependency: {exc}", file=sys.stderr)
        print("[generate_fallback_onnx] Skipping ONNX generation.", file=sys.stderr)
        sys.exit(0)  # Non-fatal — service will use torch directly

    print(f"[generate_fallback_onnx] Loading timm efficientnet_b4 (pretrained=True)...")
    model = timm.create_model("efficientnet_b4", pretrained=True, num_classes=1)
    model.eval()

    dummy = torch.zeros(1, 3, _IMAGE_SIZE, _IMAGE_SIZE)
    os.makedirs(os.path.dirname(os.path.abspath(output_path)), exist_ok=True)

    tmp_path = output_path + ".tmp.onnx"
    print(f"[generate_fallback_onnx] Exporting to ONNX at {tmp_path}...")
    torch.onnx.export(
        model,
        dummy,
        tmp_path,
        opset_version=17,
        input_names=["input"],
        output_names=["output"],
        dynamic_axes={"input": {0: "batch"}, "output": {0: "batch"}},
    )

    # Verify the graph is valid before quantisation
    onnx.checker.check_model(tmp_path)

    print("[generate_fallback_onnx] Applying INT8 dynamic quantisation...")
    quantize_dynamic(tmp_path, output_path, weight_type=QuantType.QInt8)
    os.unlink(tmp_path)

    size_mb = os.path.getsize(output_path) / (1024 ** 2)
    print(f"[generate_fallback_onnx] Done. Output: {output_path} ({size_mb:.1f} MB)")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--output",
        default=os.getenv("PRISM_ONNX_FALLBACK_PATH", "/models/fallback.onnx"),
    )
    args = parser.parse_args()
    generate(args.output)

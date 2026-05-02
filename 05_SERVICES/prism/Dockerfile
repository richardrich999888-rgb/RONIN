# kairon-prism — full inference image
# Installs torch + timm + ONNX deps, then generates the quantised ONNX fallback
# at build time so the service starts instantly with no download at runtime.
#
# Build time:  ~15 min (first pull of torch layers)
# Image size:  ~4 GB (torch + timm + EfficientNet-B4 weights)
#
# For a skeleton image (health only, no ML), replace the pip install with:
#   RUN pip install --no-cache-dir fastapi==0.111.0 "uvicorn[standard]==0.29.0" pydantic==2.7.1
# and remove the ONNX generation step.

FROM python:3.11-slim

# System packages: curl (healthcheck), libgomp (torch OpenMP), libgl (OpenCV)
RUN apt-get update \
 && apt-get install -y --no-install-recommends \
        curl \
        libgomp1 \
        libglib2.0-0 \
 && rm -rf /var/lib/apt/lists/*

WORKDIR /app

# ── Install Python deps ───────────────────────────────────────────────────────
# torch first (largest layer, cached separately for faster rebuilds)
RUN pip install --no-cache-dir \
        torch==2.3.0 \
        torchvision==0.18.0

RUN pip install --no-cache-dir \
        timm==1.0.3 \
        Pillow==10.3.0 \
        numpy==1.26.4 \
        opencv-python-headless==4.9.0.80 \
        onnx==1.16.0 \
        onnxruntime==1.18.0 \
        requests==2.31.0 \
        fastapi==0.111.0 \
        "uvicorn[standard]==0.29.0" \
        python-multipart==0.0.9 \
        pydantic==2.7.1

# ── Application source ────────────────────────────────────────────────────────
COPY app/ app/
COPY scripts/ scripts/

# ── Generate ONNX fallback at build time ──────────────────────────────────────
# Creates /models/fallback.onnx (INT8 quantised EfficientNet-B4).
# If the download of a fine-tuned checkpoint is configured at runtime via
# PRISM_CHECKPOINT_URL, this ONNX file acts as a cold-start fallback only.
RUN mkdir -p /models \
 && PRISM_ONNX_FALLBACK_PATH=/models/fallback.onnx \
    python scripts/generate_fallback_onnx.py --output /models/fallback.onnx

# ── Runtime ───────────────────────────────────────────────────────────────────
ENV PYTHONUNBUFFERED=1 \
    PYTHONHASHSEED=42 \
    PRISM_ONNX_FALLBACK_PATH=/models/fallback.onnx \
    PRISM_DEVICE=cpu

EXPOSE 8085

HEALTHCHECK --interval=10s --timeout=5s --retries=3 \
    CMD curl -sf http://localhost:8085/health || exit 1

CMD ["uvicorn", "app.main:app", "--host", "0.0.0.0", "--port", "8085"]

# Reference runtime image — reproducible build.
#
# Reproducibility requirements:
#   - Pinned base image digest (no floating tags).
#   - SOURCE_DATE_EPOCH set to epoch 0 for deterministic file timestamps.
#   - Packages installed in sorted, non-interactive, no-recommend mode.
#   - No apt-get update after first layer (would pull different package versions).
#   - Python packages installed from pinned requirements.txt only.
#
# Build:
#   SOURCE_DATE_EPOCH=0 docker buildx build --no-cache -t rcva-runtime:v1 .
#
# Verify reproducibility (two builds, same host or different):
#   docker inspect --format='{{.Id}}' rcva-runtime:v1

FROM python:3.13.3-slim@sha256:a4fb73a8c4f41f0b07d5e2c25ff2a70c0e8bf7543cb96df0a09caef3b9c82eea

ENV SOURCE_DATE_EPOCH=0 \
    PYTHONDONTWRITEBYTECODE=1 \
    PYTHONUNBUFFERED=1 \
    PIP_NO_CACHE_DIR=1 \
    PIP_DISABLE_PIP_VERSION_CHECK=1

WORKDIR /rcva

# Copy pinned requirements first (layer cache)
COPY runtime/reference/requirements.txt /rcva/runtime/reference/requirements.txt

RUN pip install --no-deps -r /rcva/runtime/reference/requirements.txt

# Copy source in deterministic order
COPY core/ /rcva/core/
COPY workload/ /rcva/workload/
COPY replay /rcva/replay
COPY runtime/ /rcva/runtime/

RUN chmod +x /rcva/replay

ENTRYPOINT ["python3", "/rcva/replay"]

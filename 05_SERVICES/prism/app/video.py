"""
Video frame extraction for PRISM inference.

Extracts one frame per second from a video file using OpenCV.
Returns a list of PIL Images ready for the model transform pipeline.
"""

import math
import os
import tempfile
from typing import Generator

try:
    import cv2
    _CV2_AVAILABLE = True
except ImportError:
    _CV2_AVAILABLE = False

try:
    from PIL import Image
    _PIL_AVAILABLE = True
except ImportError:
    _PIL_AVAILABLE = False


class VideoExtractionError(Exception):
    pass


def extract_frames_at_1fps(video_bytes: bytes) -> list:
    """
    Extract one frame per second from raw video bytes.

    Returns a list of PIL.Image.Image objects (RGB mode).
    Raises VideoExtractionError if cv2 or PIL are unavailable,
    or if the video cannot be decoded.
    """
    if not _CV2_AVAILABLE:
        raise VideoExtractionError(
            "opencv-python-headless is not installed. "
            "Install it with: pip install opencv-python-headless==4.9.0.80"
        )
    if not _PIL_AVAILABLE:
        raise VideoExtractionError("Pillow is not installed.")

    # Write bytes to a temp file because OpenCV can't read from BytesIO
    with tempfile.NamedTemporaryFile(suffix=".mp4", delete=False) as tmp:
        tmp.write(video_bytes)
        tmp_path = tmp.name

    try:
        cap = cv2.VideoCapture(tmp_path)
        if not cap.isOpened():
            raise VideoExtractionError("OpenCV could not open the video file.")

        fps = cap.get(cv2.CAP_PROP_FPS)
        if fps <= 0:
            fps = 25.0  # safe default for corrupted headers

        frame_step = max(1, round(fps))  # sample every N frames → 1 per second
        frames: list = []
        frame_idx = 0

        while True:
            ret, bgr = cap.read()
            if not ret:
                break

            if frame_idx % frame_step == 0:
                # Convert BGR (OpenCV) → RGB (PIL / torchvision)
                rgb = cv2.cvtColor(bgr, cv2.COLOR_BGR2RGB)
                pil_img = Image.fromarray(rgb)
                frames.append(pil_img)

            frame_idx += 1

        cap.release()

        if not frames:
            raise VideoExtractionError("No frames could be extracted from the video.")

        return frames

    finally:
        try:
            os.unlink(tmp_path)
        except OSError:
            pass


def frame_count_from_bytes(video_bytes: bytes) -> int:
    """
    Return the number of 1-fps frames that would be extracted.
    Used by tests to verify frame count without running inference.
    """
    frames = extract_frames_at_1fps(video_bytes)
    return len(frames)

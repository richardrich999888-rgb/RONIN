"""
Scenario 05 — GPU Inference: Landauer Bound on Real Hardware.

These tests require NVIDIA GPU + PyTorch. They gracefully skip
on CPU-only machines.
"""
import math
import pytest

from conftest import (
    requires_gpu, requires_pytorch, requires_cuda,
    HAS_GPU, HAS_PYTORCH, HAS_CUDA,
    compute_landauer_floor, compute_model_irrev_ops,
    compute_ml_ceiling, detect_substitution,
)


class TestGPUDetection:
    """GPU environment detection (always runs)."""

    def test_detection_returns_dict(self):
        from conftest import detect_gpu, detect_pytorch
        gpu = detect_gpu()
        assert "available" in gpu
        assert "count" in gpu
        assert "devices" in gpu

        pt = detect_pytorch()
        assert "available" in pt
        assert "version" in pt or pt["available"] is False


@requires_pytorch
class TestPyTorchInference:
    """PyTorch model inference energy validation."""

    def test_simple_model_forward(self):
        """Small model forward pass completes and produces output."""
        import torch
        model = torch.nn.Linear(128, 64)
        x = torch.randn(1, 128)
        with torch.no_grad():
            y = model(x)
        assert y.shape == (1, 64)

    def test_softmax_deterministic(self):
        """Softmax output sums to 1 and is deterministic with manual seed."""
        import torch
        torch.manual_seed(42)
        logits = torch.randn(1, 10)
        probs = torch.softmax(logits, dim=-1)
        assert abs(probs.sum().item() - 1.0) < 1e-5

        torch.manual_seed(42)
        logits2 = torch.randn(1, 10)
        probs2 = torch.softmax(logits2, dim=-1)
        assert torch.allclose(probs, probs2)

    def test_model_energy_plausibility(self):
        """Model energy estimate is plausible for model size."""
        import torch
        # Small model: 128*64 + 64 = 8,256 params
        model = torch.nn.Linear(128, 64)
        param_count = sum(p.numel() for p in model.parameters())

        irrev = compute_model_irrev_ops(param_count, 1, 32)
        floor = compute_landauer_floor(irrev, 340.0)
        assert floor > 0
        assert floor < 1e-10  # Tiny model → tiny floor


@requires_cuda
class TestCUDAEnergy:
    """CUDA GPU energy measurement (requires NVIDIA GPU)."""

    def test_cuda_available(self):
        import torch
        assert torch.cuda.is_available()

    def test_cuda_device_name(self):
        import torch
        name = torch.cuda.get_device_name(0)
        assert isinstance(name, str)
        assert len(name) > 0

    def test_cuda_inference_completes(self):
        import torch
        device = torch.device("cuda")
        model = torch.nn.Linear(256, 128).to(device)
        x = torch.randn(8, 256, device=device)
        with torch.no_grad():
            y = model(x)
        assert y.shape == (8, 128)
        assert y.device.type == "cuda"


class TestEnergyBoundsWithoutGPU:
    """Energy bound computations that don't need GPU."""

    def test_1b_model_bounds(self):
        """1B model: Landauer floor << measured energy << ML ceiling."""
        irrev = compute_model_irrev_ops(1_000_000_000, 512, 16)
        floor = compute_landauer_floor(irrev, 340.0)
        measured = 1.0  # 1 joule typical
        ceiling_rate = compute_ml_ceiling(measured)

        assert measured > floor
        assert ceiling_rate > 10**12  # Way above any real rate

    def test_substitution_check(self):
        """Model at typical energy passes; at 5% energy fails."""
        detected_honest, _ = detect_substitution("7B", 7.0)
        assert not detected_honest

        detected_sub, conf = detect_substitution("7B", 0.1)
        assert detected_sub
        assert conf > 0.5

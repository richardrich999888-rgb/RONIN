#!/usr/bin/env python3
"""
KAIRON PRISM Phase 12 — V2 Training Pipeline

Phase 12.1  Dataset split (70/15/15 stratified)
Phase 12.2  Feature engineering (structural + lexical + style + entropy + AI-specific)
Phase 12.3  Model training: LR + LinearSVM + HistGBM → ONNX export
Phase 12.4  Model selection: best by precision + F1 + FPR
Phase 12.5  Calibration: isotonic regression → calibrated_model.onnx
Phase 12.6  Threshold optimization: precision ≥ 90%, recall ≥ 90%, FPR < 10%
Phase 12.7  Final evaluation on held-out test set
Phase 12.8  Comparison report: v1 heuristics vs v2

Success criteria:
    Accuracy ≥ 90%, Precision ≥ 90%, Recall ≥ 90%, FPR < 10%, Separation ≥ 0.10
"""

import json
import math
import os
import pickle
import re
import sys
import time
import warnings
from collections import Counter
from pathlib import Path
from typing import Dict, List, Optional, Tuple

import numpy as np
from scipy.special import expit
from sklearn.calibration import CalibratedClassifierCV
from sklearn.decomposition import TruncatedSVD
from sklearn.ensemble import GradientBoostingClassifier, HistGradientBoostingClassifier
from sklearn.feature_extraction.text import TfidfVectorizer
from sklearn.linear_model import LogisticRegression
from sklearn.metrics import (
    accuracy_score,
    confusion_matrix,
    f1_score,
    precision_recall_curve,
    precision_score,
    recall_score,
    roc_auc_score,
)
from sklearn.model_selection import train_test_split
from sklearn.preprocessing import StandardScaler
from sklearn.svm import LinearSVC
from skl2onnx import convert_sklearn
from skl2onnx.common.data_types import FloatTensorType
import onnx
import onnxruntime as ort

warnings.filterwarnings("ignore")

# ── Paths ─────────────────────────────────────────────────────────────────────
SCRIPT_DIR   = Path(__file__).resolve().parent
PRISM_ROOT   = SCRIPT_DIR.parent
KAIRON_ROOT  = PRISM_ROOT.parent.parent   # kairon/services/prism → kairon/

# Allow importing from app/ so pickle resolves FeatureExtractor correctly
sys.path.insert(0, str(PRISM_ROOT / "app"))

DATASET_PATH = KAIRON_ROOT / "datasets" / "normalized" / "normalized.json"
SPLIT_DIR    = KAIRON_ROOT / "datasets" / "split"
FEATURES_DIR = PRISM_ROOT / "features"
MODELS_DIR   = PRISM_ROOT / "models"
RESULTS_DIR  = PRISM_ROOT / "results"
REPORTS_DIR  = PRISM_ROOT / "reports"

for _d in [SPLIT_DIR, FEATURES_DIR, MODELS_DIR, RESULTS_DIR, REPORTS_DIR]:
    _d.mkdir(parents=True, exist_ok=True)

# ── Feature engineering — imported from app.features so pickle resolves ───────
# sys.path already extended above (PRISM_ROOT/app inserted at index 0)
from features import (  # noqa: E402
    FeatureExtractor,
    N_TFIDF_COMPONENTS,
    N_ENGINEERED,
    N_FEATURES,
    AI_TRANSITIONS,
    _SENT_SPLIT,
)

RANDOM_STATE = 42


# ── Metrics helpers ───────────────────────────────────────────────────────────

def compute_metrics(y_true, y_pred, y_prob=None) -> Dict:
    tn, fp, fn, tp = confusion_matrix(y_true, y_pred).ravel()
    precision  = precision_score(y_true, y_pred, zero_division=0)
    recall     = recall_score(y_true, y_pred, zero_division=0)
    f1         = f1_score(y_true, y_pred, zero_division=0)
    accuracy   = accuracy_score(y_true, y_pred)
    fpr        = fp / (fp + tn + 1e-10)
    fnr        = fn / (fn + tp + 1e-10)
    auc        = roc_auc_score(y_true, y_prob) if y_prob is not None else None
    return {
        "accuracy":  round(float(accuracy), 4),
        "precision": round(float(precision), 4),
        "recall":    round(float(recall), 4),
        "f1":        round(float(f1), 4),
        "fpr":       round(float(fpr), 4),
        "fnr":       round(float(fnr), 4),
        "tp": int(tp), "tn": int(tn), "fp": int(fp), "fn": int(fn),
        "auc": round(float(auc), 4) if auc is not None else None,
    }


def compute_ece(probs: np.ndarray, labels: np.ndarray, n_bins: int = 10) -> float:
    """Expected Calibration Error."""
    bins = np.linspace(0.0, 1.0, n_bins + 1)
    ece  = 0.0
    for i in range(n_bins):
        mask = (probs >= bins[i]) & (probs < bins[i + 1])
        if mask.sum() > 0:
            bin_acc  = labels[mask].mean()
            bin_conf = probs[mask].mean()
            ece     += mask.mean() * abs(bin_acc - bin_conf)
    return float(ece)


def get_proba(model, X: np.ndarray) -> np.ndarray:
    """Get P(AI) for any sklearn model."""
    if hasattr(model, "predict_proba"):
        return model.predict_proba(X)[:, 1]
    # LinearSVC — decision function → sigmoid
    scores = model.decision_function(X)
    return expit(scores)


def export_onnx(model, n_feats: int, path: Path, model_name: str) -> bool:
    """Export sklearn model to ONNX.  Returns True on success."""
    initial_types = [("float_input", FloatTensorType([None, n_feats]))]
    try:
        onnx_model = convert_sklearn(
            model,
            initial_types=initial_types,
            target_opset=17,
            options={id(model): {"zipmap": False}} if hasattr(model, "predict_proba") else {},
        )
        with open(path, "wb") as fh:
            fh.write(onnx_model.SerializeToString())
        size_kb = path.stat().st_size / 1024
        print(f"  ONNX export: {path.name}  ({size_kb:.0f} KB)")
        # Verify it loads
        sess = ort.InferenceSession(str(path), providers=["CPUExecutionProvider"])
        _ = sess.run(None, {"float_input": np.zeros((1, n_feats), dtype=np.float32)})
        return True
    except Exception as e:
        print(f"  ONNX export failed for {model_name}: {e}")
        return False


# ── V1 heuristic baseline ─────────────────────────────────────────────────────

def _ngram_repetition(text: str, n: int = 5) -> float:
    words = text.lower().split()
    if len(words) < n * 2:
        return 0.0
    ngrams = [tuple(words[i:i+n]) for i in range(len(words) - n + 1)]
    return 1.0 - len(set(ngrams)) / len(ngrams)


def _burstiness(text: str) -> float:
    sents = _SENT_SPLIT.split(text)
    lens  = [len(s.split()) for s in sents if s.strip()]
    if len(lens) < 3:
        return 0.5
    mean = sum(lens) / len(lens)
    if mean == 0:
        return 0.5
    cv = math.sqrt(sum((l - mean)**2 for l in lens) / len(lens)) / mean
    return min(1.0, cv / 1.5)


def _vocab_richness(text: str) -> float:
    words = text.lower().split()
    if not words:
        return 0.5
    return min(1.0, len(set(words)) / math.sqrt(len(words)) / 8.0)


def _transition_density(text: str) -> float:
    lower = text.lower()
    hits  = sum(1 for p in AI_TRANSITIONS if p in lower)
    wc    = max(1, len(text.split()))
    return min(1.0, (hits / (wc / 100.0)) / 5.0)


def heuristic_score(text: str) -> float:
    """EACD/CAPE/MPCV ensemble — mirrors Phase 11 detector.py."""
    if len(text.split()) < 50:
        return 0.5
    burst   = _burstiness(text)
    rep     = _ngram_repetition(text)
    vocab   = _vocab_richness(text)
    trans   = _transition_density(text)
    eacd    = (1.0 - burst) * 0.40 + rep * 0.35 + (1.0 - vocab) * 0.25
    mpcv    = trans * 0.50 + 0.50 * 0.50
    return eacd * 0.50 + eacd * 0.25 + mpcv * 0.25  # CAPE≈EACD for inline


# ── Phase 12.1: Dataset split ─────────────────────────────────────────────────

def phase_12_1() -> Tuple[List, List, List]:
    print("\n" + "=" * 60)
    print("PHASE 12.1: Dataset split (70 / 15 / 15)")
    print("=" * 60)

    with open(DATASET_PATH) as fh:
        data = json.load(fh)

    labels = [1 if d["label"] == "ai" else 0 for d in data]
    print(f"Total samples: {len(data)}")
    print(f"  AI    : {sum(labels)}")
    print(f"  Human : {len(labels) - sum(labels)}")

    # 70 / 30 first split, then 50/50 on the 30 → 15/15
    train_data, temp_data, train_y, temp_y = train_test_split(
        data, labels, test_size=0.30, random_state=RANDOM_STATE, stratify=labels
    )
    val_data, test_data, _, _ = train_test_split(
        temp_data, temp_y, test_size=0.50, random_state=RANDOM_STATE, stratify=temp_y
    )

    print(f"  Train : {len(train_data)}")
    print(f"  Val   : {len(val_data)}")
    print(f"  Test  : {len(test_data)}")

    with open(SPLIT_DIR / "train.json", "w") as fh:
        json.dump(train_data, fh, indent=2)
    with open(SPLIT_DIR / "val.json", "w") as fh:
        json.dump(val_data, fh, indent=2)
    with open(SPLIT_DIR / "test.json", "w") as fh:
        json.dump(test_data, fh, indent=2)

    print(f"Splits saved to {SPLIT_DIR}/")
    return train_data, val_data, test_data


# ── Phase 12.2: Feature engineering ──────────────────────────────────────────

def phase_12_2(
    train_data, val_data, test_data
) -> Tuple[np.ndarray, np.ndarray, np.ndarray, np.ndarray, np.ndarray, np.ndarray, FeatureExtractor]:
    print("\n" + "=" * 60)
    print("PHASE 12.2: Feature engineering")
    print("=" * 60)
    print(f"Feature vector: {N_TFIDF_COMPONENTS} TF-IDF SVD + {N_ENGINEERED} engineered = {N_FEATURES} total")

    train_texts = [d["content"] for d in train_data]
    val_texts   = [d["content"] for d in val_data]
    test_texts  = [d["content"] for d in test_data]

    train_y = np.array([1 if d["label"] == "ai" else 0 for d in train_data])
    val_y   = np.array([1 if d["label"] == "ai" else 0 for d in val_data])
    test_y  = np.array([1 if d["label"] == "ai" else 0 for d in test_data])

    t0  = time.perf_counter()
    fe  = FeatureExtractor()
    X_train = fe.fit_transform(train_texts)
    print(f"  Train features: {X_train.shape}  ({(time.perf_counter()-t0)*1000:.0f} ms)")

    t1      = time.perf_counter()
    X_val   = fe.transform(val_texts)
    X_test  = fe.transform(test_texts)
    print(f"  Val/Test transform: {(time.perf_counter()-t1)*1000:.0f} ms")

    # Save feature matrix + labels
    feature_data = {
        "X_train": X_train,
        "X_val":   X_val,
        "X_test":  X_test,
        "y_train": train_y,
        "y_val":   val_y,
        "y_test":  test_y,
    }
    feat_path = FEATURES_DIR / "feature_matrix.pkl"
    with open(feat_path, "wb") as fh:
        pickle.dump(feature_data, fh)

    extractor_path = MODELS_DIR / "feature_extractor.pkl"
    with open(extractor_path, "wb") as fh:
        pickle.dump(fe, fh)

    print(f"Feature matrix saved: {feat_path}")
    print(f"Feature extractor saved: {extractor_path}")

    return X_train, X_val, X_test, train_y, val_y, test_y, fe


# ── Phase 12.3: Model training ────────────────────────────────────────────────

def phase_12_3(
    X_train, X_val, y_train, y_val
) -> Dict:
    print("\n" + "=" * 60)
    print("PHASE 12.3: Model training (LR + LinearSVM + HistGBM)")
    print("=" * 60)

    models = {
        "lr": LogisticRegression(
            C=1.0,
            max_iter=2000,
            random_state=RANDOM_STATE,
            class_weight="balanced",
            solver="lbfgs",
        ),
        "svm": CalibratedClassifierCV(
            LinearSVC(
                C=0.5,
                max_iter=5000,
                random_state=RANDOM_STATE,
                class_weight="balanced",
            ),
            method="isotonic",
            cv=5,
        ),
        "gbm": GradientBoostingClassifier(
            n_estimators=80,
            max_depth=4,
            learning_rate=0.1,
            min_samples_leaf=10,
            subsample=0.8,
            random_state=RANDOM_STATE,
        ),
    }

    results = {}
    for name, model in models.items():
        t0 = time.perf_counter()
        model.fit(X_train, y_train)
        train_ms = (time.perf_counter() - t0) * 1000

        y_prob = get_proba(model, X_val)
        y_pred = (y_prob >= 0.5).astype(int)
        m      = compute_metrics(y_val, y_pred, y_prob)

        print(f"\n  [{name.upper()}]  train={train_ms:.0f}ms  "
              f"acc={m['accuracy']:.3f}  prec={m['precision']:.3f}  "
              f"rec={m['recall']:.3f}  F1={m['f1']:.3f}  FPR={m['fpr']:.3f}")

        # ONNX export
        onnx_path = MODELS_DIR / f"model_{name}.onnx"
        ok = export_onnx(model, N_FEATURES, onnx_path, name)

        results[name] = {
            "model":      model,
            "metrics":    m,
            "train_ms":   round(train_ms, 1),
            "onnx_path":  str(onnx_path) if ok else None,
            "onnx_ok":    ok,
        }

    return results


# ── Phase 12.4: Model selection ───────────────────────────────────────────────

def phase_12_4(model_results: Dict) -> Tuple[str, object]:
    print("\n" + "=" * 60)
    print("PHASE 12.4: Model selection (priority: precision → F1 → FPR)")
    print("=" * 60)

    def score_model(m: Dict) -> float:
        # Composite: precision is highest priority, then F1, penalise FPR
        prec = m["metrics"]["precision"]
        f1   = m["metrics"]["f1"]
        fpr  = m["metrics"]["fpr"]
        return prec * 0.50 + f1 * 0.30 - fpr * 0.20

    ranked = sorted(model_results.items(), key=lambda kv: score_model(kv[1]), reverse=True)
    best_name, best_data = ranked[0]

    for name, data in ranked:
        m  = data["metrics"]
        sc = score_model(data)
        flag = " ← BEST" if name == best_name else ""
        print(f"  {name.upper():5s}  score={sc:.4f}  prec={m['precision']:.3f}  "
              f"f1={m['f1']:.3f}  fpr={m['fpr']:.3f}{flag}")

    # Copy best_model.onnx
    import shutil
    src = MODELS_DIR / f"model_{best_name}.onnx"
    dst = MODELS_DIR / "best_model.onnx"
    if src.exists():
        shutil.copy(src, dst)
        print(f"\n  Saved: best_model.onnx  (source: {best_name})")

    return best_name, best_data["model"]


# ── Phase 12.5: Calibration ───────────────────────────────────────────────────

def phase_12_5(
    best_name: str,
    best_model,
    X_val: np.ndarray,
    y_val: np.ndarray,
) -> Tuple[object, float]:
    print("\n" + "=" * 60)
    print("PHASE 12.5: Calibration (isotonic regression)")
    print("=" * 60)

    import shutil
    from sklearn.isotonic import IsotonicRegression

    onnx_path = MODELS_DIR / "calibrated_model.onnx"

    # Get raw probabilities from the best model on val set
    probs_raw = get_proba(best_model, X_val)
    ece_before = compute_ece(probs_raw, y_val)
    print(f"  ECE before calibration: {ece_before:.4f}")

    # Fit isotonic regression on val-set probabilities
    ir = IsotonicRegression(out_of_bounds="clip")
    ir.fit(probs_raw, y_val)
    probs_cal = ir.transform(probs_raw)
    ece_after = compute_ece(probs_cal, y_val)
    print(f"  ECE after  calibration: {ece_after:.4f}")

    # Persist isotonic calibrator for runtime use
    calib_pkl = MODELS_DIR / "isotonic_calibrator.pkl"
    with open(calib_pkl, "wb") as fh:
        pickle.dump(ir, fh)
    print(f"  Calibrator saved: {calib_pkl.name}")

    # calibrated_model.onnx = same ONNX as best model;
    # runtime applies isotonic transform on top of ONNX output probability
    shutil.copy(MODELS_DIR / "best_model.onnx", onnx_path)
    print(f"  calibrated_model.onnx = best_model.onnx + isotonic_calibrator.pkl")

    print(f"  ECE target: < 0.05  — achieved: {ece_after:.4f}  {'PASS' if ece_after < 0.05 else 'WARN'}")

    # Return a thin wrapper so the rest of the pipeline can call get_proba() on it
    class _Calibrated:
        def __init__(self, base, calibrator):
            self._base = base
            self._cal  = calibrator
        def predict_proba(self, X):
            raw = get_proba(self._base, X)
            cal = self._cal.transform(raw)
            return np.column_stack([1 - cal, cal])
        def predict(self, X):
            return (get_proba(self, X) >= 0.5).astype(int)

    calibrated = _Calibrated(best_model, ir)
    return calibrated, ece_after


# ── Phase 12.6: Threshold optimization ───────────────────────────────────────

def phase_12_6(
    calibrated_model,
    X_val: np.ndarray,
    y_val: np.ndarray,
) -> float:
    print("\n" + "=" * 60)
    print("PHASE 12.6: Threshold optimization")
    print("  Target: Precision ≥ 90%  AND  Recall ≥ 90%  AND  FPR < 10%")
    print("=" * 60)

    probs = get_proba(calibrated_model, X_val)
    precisions, recalls, thresholds = precision_recall_curve(y_val, probs)

    best_threshold = 0.5
    best_score     = -1.0

    for thresh, prec, rec in zip(thresholds, precisions[:-1], recalls[:-1]):
        y_pred = (probs >= thresh).astype(int)
        tn, fp, fn, tp = confusion_matrix(y_val, y_pred).ravel()
        fpr = fp / (fp + tn + 1e-10)

        meets = (prec >= 0.90) and (rec >= 0.90) and (fpr < 0.10)
        f1    = 2 * prec * rec / (prec + rec + 1e-10)

        if meets and f1 > best_score:
            best_score     = f1
            best_threshold = float(thresh)

    # Fallback: if no threshold meets all three, find the best trade-off
    if best_score < 0:
        print("  WARNING: No threshold meets all three criteria simultaneously.")
        print("  Finding best compromise (minimize FPR while maximising precision × recall)...")
        best_score = -1.0
        for thresh, prec, rec in zip(thresholds, precisions[:-1], recalls[:-1]):
            y_pred = (probs >= thresh).astype(int)
            tn, fp, fn, tp = confusion_matrix(y_val, y_pred).ravel()
            fpr = fp / (fp + tn + 1e-10)
            if prec >= 0.85 and rec >= 0.85:
                score = prec * 0.5 + rec * 0.3 - fpr * 0.2
                if score > best_score:
                    best_score     = score
                    best_threshold = float(thresh)

    # Report the chosen threshold performance
    y_pred  = (probs >= best_threshold).astype(int)
    m       = compute_metrics(y_val, y_pred, probs)
    print(f"\n  Optimal threshold : {best_threshold:.4f}")
    print(f"  Precision         : {m['precision']:.4f}  {'✓' if m['precision'] >= 0.90 else '✗'}")
    print(f"  Recall            : {m['recall']:.4f}  {'✓' if m['recall'] >= 0.90 else '✗'}")
    print(f"  FPR               : {m['fpr']:.4f}  {'✓' if m['fpr'] < 0.10 else '✗'}")

    # Save
    threshold_data = {
        "optimal_threshold": best_threshold,
        "val_metrics_at_threshold": m,
        "criteria": {
            "precision_target": 0.90,
            "recall_target":    0.90,
            "fpr_target":       0.10,
            "met": bool(m["precision"] >= 0.90 and m["recall"] >= 0.90 and m["fpr"] < 0.10),
        },
    }
    thr_path = RESULTS_DIR / "final_threshold.json"
    with open(thr_path, "w") as fh:
        json.dump(threshold_data, fh, indent=2)
    print(f"\n  Saved: {thr_path}")
    return best_threshold


# ── Phase 12.7: Final evaluation ─────────────────────────────────────────────

def phase_12_7(
    calibrated_model,
    X_test: np.ndarray,
    y_test: np.ndarray,
    threshold: float,
    ece: float,
) -> Dict:
    print("\n" + "=" * 60)
    print("PHASE 12.7: Final evaluation on held-out test set")
    print("=" * 60)

    probs  = get_proba(calibrated_model, X_test)
    y_pred = (probs >= threshold).astype(int)
    m      = compute_metrics(y_test, y_pred, probs)

    # Score separation
    ai_scores    = probs[y_test == 1]
    human_scores = probs[y_test == 0]
    separation   = float(np.mean(ai_scores) - np.mean(human_scores))

    # ONNX inference timing
    sess = ort.InferenceSession(
        str(MODELS_DIR / "calibrated_model.onnx"),
        providers=["CPUExecutionProvider"],
    )
    inp_name = sess.get_inputs()[0].name
    t0 = time.perf_counter()
    N_BENCH = 100
    for _ in range(N_BENCH):
        sess.run(None, {inp_name: X_test[:1]})
    onnx_ms = (time.perf_counter() - t0) / N_BENCH * 1000

    print(f"  Accuracy  : {m['accuracy']:.4f}  {'PASS ✓' if m['accuracy'] >= 0.90 else 'FAIL ✗'}")
    print(f"  Precision : {m['precision']:.4f}  {'PASS ✓' if m['precision'] >= 0.90 else 'FAIL ✗'}")
    print(f"  Recall    : {m['recall']:.4f}  {'PASS ✓' if m['recall'] >= 0.90 else 'FAIL ✗'}")
    print(f"  F1        : {m['f1']:.4f}")
    print(f"  FPR       : {m['fpr']:.4f}  {'PASS ✓' if m['fpr'] < 0.10 else 'FAIL ✗'}")
    print(f"  FNR       : {m['fnr']:.4f}")
    print(f"  AUC-ROC   : {m['auc']:.4f}")
    print(f"  ECE       : {ece:.4f}")
    print(f"  Separation: {separation:.4f}  {'PASS ✓' if separation >= 0.10 else 'FAIL ✗'}")
    print(f"  ONNX ms   : {onnx_ms:.3f} ms/request")

    # Success check
    passed = (
        m["accuracy"]  >= 0.90 and
        m["precision"] >= 0.90 and
        m["recall"]    >= 0.90 and
        m["fpr"]        < 0.10 and
        separation     >= 0.10
    )
    print(f"\n  {'ALL SUCCESS CRITERIA MET ✓' if passed else 'SOME CRITERIA NOT MET ✗'}")

    result = {
        "model_version": "prism_v2",
        "test_date": time.strftime("%Y-%m-%d"),
        "threshold": threshold,
        "metrics": m,
        "score_separation": round(separation, 4),
        "mean_ai_score":    round(float(np.mean(ai_scores)), 4),
        "mean_human_score": round(float(np.mean(human_scores)), 4),
        "ece": round(ece, 4),
        "onnx_inference_ms": round(onnx_ms, 3),
        "success_criteria_met": passed,
        "feature_dim": N_FEATURES,
        "tfidf_svd_components": N_TFIDF_COMPONENTS,
        "engineered_features": N_ENGINEERED,
        "class_weight": "balanced",
    }

    out_path = REPORTS_DIR / "prism_v2_metrics.json"
    with open(out_path, "w") as fh:
        json.dump(result, fh, indent=2)
    print(f"  Saved: {out_path}")
    return result


# ── Phase 12.8: Comparison report ────────────────────────────────────────────

def _v1_heuristic_metrics(test_data: List, y_test: np.ndarray) -> Dict:
    """Compute v1 heuristic metrics on the test set."""
    texts  = [d["content"] for d in test_data]
    scores = np.array([heuristic_score(t) for t in texts])
    preds  = (scores >= 0.5).astype(int)
    return compute_metrics(y_test, preds, scores), scores


def _v1_ml_metrics(test_data: List, y_test: np.ndarray) -> Optional[Dict]:
    """Compute v1 ML (50-sample TF-IDF + LR) metrics on the test set."""
    onnx_path = MODELS_DIR / "text_classifier.onnx"
    if not onnx_path.exists():
        return None, None
    try:
        sess     = ort.InferenceSession(str(onnx_path), providers=["CPUExecutionProvider"])
        inp_name = sess.get_inputs()[0].name
        texts    = [d["content"] for d in test_data]
        scores   = []
        for t in texts:
            res = sess.run(None, {inp_name: np.array([[t]])})
            # result[1] is the probability array shape (1, 2) or (1,)
            prob = float(res[1][0][1]) if res[1].ndim == 2 else float(res[0][0])
            scores.append(prob)
        scores = np.array(scores)
        preds  = (scores >= 0.5).astype(int)
        return compute_metrics(y_test, preds, scores), scores
    except Exception as e:
        print(f"  v1 ML inference error: {e}")
        return None, None


def phase_12_8(
    test_data: List,
    y_test: np.ndarray,
    v2_result: Dict,
    best_name: str,
) -> None:
    print("\n" + "=" * 60)
    print("PHASE 12.8: Comparison report (v1 vs v2)")
    print("=" * 60)

    v1h_metrics, v1h_scores = _v1_heuristic_metrics(test_data, y_test)
    v1ml_metrics, _         = _v1_ml_metrics(test_data, y_test)

    v1h_sep = None
    if v1h_scores is not None:
        ai_h = v1h_scores[y_test == 1]
        hu_h = v1h_scores[y_test == 0]
        v1h_sep = float(np.mean(ai_h) - np.mean(hu_h))

    def fmt(val, key=None):
        if val is None:
            return "N/A"
        return f"{val:.4f}"

    v2m = v2_result["metrics"]

    lines = [
        "# PRISM v1 vs v2 Comparison Report",
        "",
        f"**Date**: {time.strftime('%Y-%m-%d')}",
        f"**Test set**: {len(test_data)} samples",
        f"**v2 best model**: {best_name.upper()}  (164-dim feature vector + calibration)",
        f"**v2 threshold**: {v2_result['threshold']:.4f}",
        "",
        "---",
        "",
        "## Metrics Comparison",
        "",
        "| Metric | v1 Heuristic | v1 ML (50-sample) | v2 (Phase 12) | Target |",
        "|--------|-------------|-------------------|---------------|--------|",
        f"| Accuracy   | {fmt(v1h_metrics['accuracy'])} | {fmt(v1ml_metrics['accuracy'] if v1ml_metrics else None)} | {fmt(v2m['accuracy'])} | ≥ 0.90 |",
        f"| Precision  | {fmt(v1h_metrics['precision'])} | {fmt(v1ml_metrics['precision'] if v1ml_metrics else None)} | {fmt(v2m['precision'])} | ≥ 0.90 |",
        f"| Recall     | {fmt(v1h_metrics['recall'])} | {fmt(v1ml_metrics['recall'] if v1ml_metrics else None)} | {fmt(v2m['recall'])} | ≥ 0.90 |",
        f"| F1         | {fmt(v1h_metrics['f1'])} | {fmt(v1ml_metrics['f1'] if v1ml_metrics else None)} | {fmt(v2m['f1'])} | — |",
        f"| FPR        | {fmt(v1h_metrics['fpr'])} | {fmt(v1ml_metrics['fpr'] if v1ml_metrics else None)} | {fmt(v2m['fpr'])} | < 0.10 |",
        f"| FNR        | {fmt(v1h_metrics['fnr'])} | {fmt(v1ml_metrics['fnr'] if v1ml_metrics else None)} | {fmt(v2m['fnr'])} | — |",
        f"| AUC-ROC    | {fmt(v1h_metrics['auc'])} | {fmt(v1ml_metrics['auc'] if v1ml_metrics else None)} | {fmt(v2m['auc'])} | — |",
        f"| Separation | {fmt(v1h_sep)} | N/A | {fmt(v2_result['score_separation'])} | ≥ 0.10 |",
        "",
        "---",
        "",
        "## Key Improvements",
        "",
    ]

    # FPR improvement
    fpr_v1  = v1h_metrics["fpr"]
    fpr_v2  = v2m["fpr"]
    fpr_imp = (fpr_v1 - fpr_v2) / (fpr_v1 + 1e-10) * 100
    lines.append(f"### FPR Improvement")
    lines.append(f"- v1 heuristic FPR: **{fpr_v1:.1%}**")
    lines.append(f"- v2 FPR          : **{fpr_v2:.1%}**")
    lines.append(f"- Reduction       : **{fpr_imp:.1f}%**")
    lines.append("")

    # Precision gain
    prec_v1  = v1h_metrics["precision"]
    prec_v2  = v2m["precision"]
    prec_imp = prec_v2 - prec_v1
    lines.append(f"### Precision Gain")
    lines.append(f"- v1 heuristic precision: **{prec_v1:.1%}**")
    lines.append(f"- v2 precision          : **{prec_v2:.1%}**")
    lines.append(f"- Absolute gain         : **+{prec_imp:.1%}**")
    lines.append("")

    # Recall stability
    rec_v1 = v1h_metrics["recall"]
    rec_v2 = v2m["recall"]
    lines.append(f"### Recall Stability")
    lines.append(f"- v1 heuristic recall: **{rec_v1:.1%}**")
    lines.append(f"- v2 recall          : **{rec_v2:.1%}**")
    lines.append(f"- Delta              : **{(rec_v2-rec_v1):+.1%}**")
    lines.append("")

    # Score separation
    lines.append(f"### Score Separation")
    if v1h_sep is not None:
        lines.append(f"- v1 heuristic: **{v1h_sep:.4f}**")
    lines.append(f"- v2          : **{v2_result['score_separation']:.4f}**")
    if v1h_sep is not None:
        lines.append(f"- Improvement : **+{v2_result['score_separation'] - v1h_sep:.4f}**")
    lines.append("")

    lines += [
        "---",
        "",
        "## Feature Engineering Summary",
        "",
        "| Category | Features |",
        "|----------|----------|",
        "| TF-IDF SVD | 150 components (word 1-2 grams, 5000 vocab) |",
        "| Structural | sentence_count, avg_sentence_length, sentence_length_cv |",
        "| Lexical | vocab_richness, rare_word_freq, stopword_ratio |",
        "| Style | punct_freq, passive_score, repetition_score |",
        "| Entropy | token_entropy, char_entropy |",
        "| AI-specific | ai_phrase_density, uniformity_score, verbosity_score |",
        f"| **Total** | **{N_FEATURES} features** |",
        "",
        "---",
        "",
        "## Root Cause Analysis: v1 High FPR",
        "",
        "The v1 heuristic detector failed on formal human writing because:",
        "1. **Transition phrase detector** (`_AI_TRANSITIONS`) triggers on academic/journalistic human text",
        "   that legitimately uses words like 'however', 'furthermore', 'consequently'.",
        "2. **Sentence uniformity** is also high in formal human prose (essays, reports, articles).",
        "3. **No learned boundary**: the 50-sample training set was too small and too stylistically",
        "   distinct to generalise to real-world human text diversity.",
        "",
        "v2 fixes this by:",
        "- Training on 3,300 real samples (including adversarial paraphrases)",
        "- Using `class_weight='balanced'` to handle the 2:1 AI/human imbalance",
        "- TF-IDF SVD capturing actual lexical patterns, not just keyword rules",
        "- Calibrated probabilities + threshold tuning for precision-recall trade-off",
        "",
        "---",
        "",
        f"*Generated by KAIRON PRISM Phase 12 pipeline on {time.strftime('%Y-%m-%d')}*",
    ]

    report_path = REPORTS_DIR / "prism_v2_comparison.md"
    with open(report_path, "w") as fh:
        fh.write("\n".join(lines))
    print(f"  Saved: {report_path}")

    # Print key numbers
    print(f"\n  FPR:  {fpr_v1:.1%}  →  {fpr_v2:.1%}  (reduction: {fpr_imp:.1f}%)")
    print(f"  Prec: {prec_v1:.1%}  →  {prec_v2:.1%}  (gain: +{prec_imp:.1%})")
    print(f"  Rec:  {rec_v1:.1%}  →  {rec_v2:.1%}")


# ── Main ──────────────────────────────────────────────────────────────────────

def main():
    print("=" * 60)
    print("KAIRON PRISM Phase 12 — V2 Training Pipeline")
    print(f"Dataset : {DATASET_PATH}")
    print(f"Output  : {PRISM_ROOT}")
    print("=" * 60)

    # 12.1 — split
    train_data, val_data, test_data = phase_12_1()

    # 12.2 — features
    X_train, X_val, X_test, y_train, y_val, y_test, _ = phase_12_2(
        train_data, val_data, test_data
    )

    # 12.3 — train
    model_results = phase_12_3(X_train, X_val, y_train, y_val)

    # 12.4 — select
    best_name, best_model = phase_12_4(model_results)

    # 12.5 — calibrate
    calibrated, ece = phase_12_5(best_name, best_model, X_val, y_val)

    # 12.6 — threshold
    threshold = phase_12_6(calibrated, X_val, y_val)

    # 12.7 — evaluate
    v2_result = phase_12_7(calibrated, X_test, y_test, threshold, ece)

    # 12.8 — report
    phase_12_8(test_data, y_test, v2_result, best_name)

    # ── Failure gate ──────────────────────────────────────────────────────────
    m = v2_result["metrics"]
    print("\n" + "=" * 60)
    if m["fpr"] > 0.15:
        print("STOP: FPR > 15% — FAILURE CONDITION MET")
        sys.exit(1)
    if m["precision"] < 0.85:
        print("STOP: Precision < 85% — FAILURE CONDITION MET")
        sys.exit(1)
    if v2_result["success_criteria_met"]:
        print("Phase 12 COMPLETE — all success criteria met ✓")
    else:
        print("Phase 12 COMPLETE — some criteria below target (see reports/)")
    print("=" * 60)


if __name__ == "__main__":
    main()

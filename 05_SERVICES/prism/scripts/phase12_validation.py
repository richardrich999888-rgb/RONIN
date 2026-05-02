#!/usr/bin/env python3
"""
KAIRON PRISM Phase 12 — Full Reproducible Validation
======================================================

Runs the complete PRISM + CCVL v2 pipeline on all 3300 samples (seed=42),
computes all required metrics, and writes results/phase12_accuracy_report.md.

Metrics computed:
  - Accuracy, Precision, Recall, F1, FPR, FNR (binary: HUMAN=0, AI=1)
  - Tri-state distribution: AI / HUMAN / UNCERTAIN counts and percentages
  - Uncertainty quality: % truly AI vs truly human inside UNCERTAIN zone
  - ECE calibration (10 bins)
  - Per-split analysis: human (clean) / ai (clean HC3) / adversarial — separate metrics
  - Error analysis: FP patterns + FN source breakdown
  - Threshold sensitivity: (0.48/0.58) vs (0.46/0.60) vs (0.50/0.55)
  - Phase 11 vs Phase 12 comparison table
  - Final verdict: PASS / PARTIAL / FAIL
"""
from __future__ import annotations

import json
import math
import os
import sys
import time
import pickle
import warnings
from collections import Counter, defaultdict
from pathlib import Path

warnings.filterwarnings("ignore")

# ── Paths ──────────────────────────────────────────────────────────────────────
SCRIPT_DIR  = Path(__file__).resolve().parent
PRISM_ROOT  = SCRIPT_DIR.parent
KAIRON_ROOT = PRISM_ROOT.parent.parent

# Ensure app/ is on sys.path so FeatureExtractor pickle resolves
sys.path.insert(0, str(PRISM_ROOT / "app"))

DATASET_PATH = KAIRON_ROOT / "datasets" / "normalized" / "normalized.json"
MODELS_DIR   = PRISM_ROOT / "models"
RESULTS_DIR  = PRISM_ROOT / "results"

ONNX_PATH      = MODELS_DIR / "calibrated_model.onnx"
EXTRACTOR_PATH = MODELS_DIR / "feature_extractor.pkl"
CALIBRATOR_PATH= MODELS_DIR / "isotonic_calibrator.pkl"
THRESHOLD_PATH = RESULTS_DIR / "final_threshold.json"

REPORT_PATH = RESULTS_DIR / "phase12_accuracy_report.md"

# ── CCVL v2 constants (mirrored from scoring.rs) ──────────────────────────────
LOW_THRESHOLD  = 0.48
HIGH_THRESHOLD = 0.58
PLATT_A        = 1.0
PLATT_B        = 0.0


# ── Load model stack ──────────────────────────────────────────────────────────

def load_model():
    import numpy as np
    import onnxruntime as ort

    with open(EXTRACTOR_PATH, "rb") as f:
        extractor = pickle.load(f)

    with open(CALIBRATOR_PATH, "rb") as f:
        calibrator = pickle.load(f)

    session = ort.InferenceSession(str(ONNX_PATH), providers=["CPUExecutionProvider"])
    inp_name = session.get_inputs()[0].name

    data = json.loads(THRESHOLD_PATH.read_text())
    threshold = float(data.get("optimal_threshold", 0.5))

    print(f"  Model loaded. Decision threshold = {threshold:.4f}")
    return extractor, calibrator, session, inp_name, threshold


# ── PRISM scoring (ML path) ───────────────────────────────────────────────────

def prism_score_batch(texts, extractor, calibrator, session, inp_name):
    import numpy as np
    features = extractor.transform(texts)                       # (N, 164)
    outputs  = session.run(None, {inp_name: features})
    raw_probs = outputs[1][:, 1].astype(float)                  # (N,)
    if calibrator is not None:
        cal_probs = calibrator.transform(raw_probs).astype(float)
        return cal_probs
    return raw_probs


# ── PRISM signals ─────────────────────────────────────────────────────────────

def compute_signals(text: str) -> dict:
    """Mirror of detector.py::compute_signals."""
    import math
    import re
    from collections import Counter

    words = text.lower().split()
    n_words = max(1, len(words))

    # entropy_score
    counts = Counter(words)
    h = -sum((c / n_words) * math.log2(c / n_words) for c in counts.values())
    max_h = math.log2(len(counts)) if len(counts) > 1 else 1.0
    entropy_score = h / max_h if max_h > 0 else 0.0

    # sentence_variance
    sents = re.split(r"[.!?]+", text)
    lens  = [len(s.split()) for s in sents if s.strip()]
    if len(lens) >= 2:
        mean = sum(lens) / len(lens)
        variance = sum((l - mean) ** 2 for l in lens) / len(lens)
        sentence_variance = min(1.0, math.sqrt(variance) / 20.0)
    else:
        sentence_variance = 0.0

    # repetition_score
    if len(words) >= 10:
        ngrams = [tuple(words[i:i+5]) for i in range(len(words) - 4)]
        total  = len(ngrams)
        unique = len(set(ngrams))
        repetition_score = 1.0 - (unique / total)
    else:
        repetition_score = 0.0

    # structure_score
    punct_chars   = sum(1 for c in text if c in ".,;:!?-()")
    punct_density = min(1.0, (punct_chars / max(1, len(text))) * 10.0)
    paragraphs    = [p.strip() for p in re.split(r"\n{2,}", text) if p.strip()]
    if len(paragraphs) >= 2:
        plens = [len(p.split()) for p in paragraphs]
        pmean = sum(plens) / len(plens)
        pvar  = sum((l - pmean) ** 2 for l in plens) / len(plens)
        cv    = math.sqrt(pvar) / (pmean + 1e-8)
        uniformity = max(0.0, 1.0 - min(1.0, cv))
    else:
        uniformity = 0.5
    structure_score = (punct_density + uniformity) / 2.0

    return {
        "entropy_score":     entropy_score,
        "sentence_variance": sentence_variance,
        "repetition_score":  repetition_score,
        "structure_score":   structure_score,
    }


# ── CCVL v2 tri-state engine ──────────────────────────────────────────────────

def platt_calibrate(x: float) -> float:
    return 1.0 / (1.0 + math.exp(-(PLATT_A * x + PLATT_B)))


def ccvl_decision(prism_score: float, signals: dict, low_thr: float = LOW_THRESHOLD, high_thr: float = HIGH_THRESHOLD):
    """
    Returns (verdict, confidence, risk_level, final_score) mirroring scoring.rs.
    verdict: 'AI' | 'HUMAN' | 'UNCERTAIN' (safety-biased: UNCERTAIN → HUMAN)
    """
    cal = platt_calibrate(prism_score)

    def primary(score):
        if score < low_thr:
            return "HUMAN"
        elif score > high_thr:
            return "AI"
        return "UNCERTAIN"

    verdict = primary(cal)
    final_score = cal
    low_conf_flag = False

    if verdict == "UNCERTAIN":
        fused = (0.50 * cal
                 + 0.15 * signals["structure_score"]
                 + 0.15 * signals["repetition_score"]
                 - 0.10 * signals["entropy_score"]
                 - 0.10 * signals["sentence_variance"])
        fused = max(0.0, min(1.0, fused))
        final_score = fused
        verdict = primary(fused)
        if verdict == "UNCERTAIN":
            verdict = "HUMAN"  # safety bias
            low_conf_flag = True

    conf = min(1.0, abs(prism_score - 0.5) * 2.0)

    if low_conf_flag:
        risk_lv = "LOW_CONFIDENCE"
    elif verdict == "AI":
        risk_lv = "HIGH" if conf > 0.70 else "MEDIUM"
    else:
        risk_lv = "LOW"

    return verdict, conf, risk_lv, final_score


# ── Binary verdict mapping for metrics ───────────────────────────────────────
# HUMAN verdict → pred=0 (human), AI verdict → pred=1 (AI)

def verdict_to_binary(v: str) -> int:
    return 1 if v == "AI" else 0


# ── Metrics helpers ───────────────────────────────────────────────────────────

def compute_metrics(y_true, y_pred):
    tp = sum(1 for t, p in zip(y_true, y_pred) if t == 1 and p == 1)
    tn = sum(1 for t, p in zip(y_true, y_pred) if t == 0 and p == 0)
    fp = sum(1 for t, p in zip(y_true, y_pred) if t == 0 and p == 1)
    fn = sum(1 for t, p in zip(y_true, y_pred) if t == 1 and p == 0)

    n_pos = tp + fn
    n_neg = tn + fp
    total = tp + tn + fp + fn

    accuracy  = (tp + tn) / total if total > 0 else 0.0
    precision = tp / (tp + fp) if (tp + fp) > 0 else 0.0
    recall    = tp / n_pos if n_pos > 0 else 0.0
    f1        = 2 * precision * recall / (precision + recall) if (precision + recall) > 0 else 0.0
    fpr       = fp / n_neg if n_neg > 0 else 0.0
    fnr       = fn / n_pos if n_pos > 0 else 0.0

    return {"accuracy": accuracy, "precision": precision, "recall": recall,
            "f1": f1, "fpr": fpr, "fnr": fnr,
            "tp": tp, "tn": tn, "fp": fp, "fn": fn,
            "n_pos": n_pos, "n_neg": n_neg, "total": total}


def compute_ece(y_true, probs, n_bins=10):
    """Expected Calibration Error (10 equal-width bins)."""
    bins = [[] for _ in range(n_bins)]
    for yt, p in zip(y_true, probs):
        idx = min(int(p * n_bins), n_bins - 1)
        bins[idx].append((yt, p))
    ece = 0.0
    for b in bins:
        if not b:
            continue
        acc  = sum(yt for yt, _ in b) / len(b)
        conf = sum(p  for _,  p in b) / len(b)
        ece += abs(acc - conf) * len(b)
    return ece / len(y_true) if y_true else 0.0


def tri_state_distribution(verdicts, labels):
    dist = Counter(verdicts)
    total = len(verdicts)
    ai_count      = dist.get("AI", 0)
    human_count   = dist.get("HUMAN", 0)
    unc_count     = dist.get("UNCERTAIN_RAW", 0)   # if we tracked raw, else 0

    # Quality: of the UNCERTAIN-resolved samples, how many are truly AI vs human?
    return dist, total


# ── Main evaluation ───────────────────────────────────────────────────────────

def run_evaluation():
    print("\n" + "="*60)
    print("KAIRON PRISM Phase 12 — Full Validation")
    print("="*60)

    # ── 1. Load dataset ───────────────────────────────────────────────────────
    print("\n[1/6] Loading dataset...")
    raw = json.loads(DATASET_PATH.read_text())
    print(f"  {len(raw)} samples loaded.")
    splits_dist = Counter(d["split"]  for d in raw)
    labels_dist = Counter(d["label"]  for d in raw)
    print(f"  splits: {dict(splits_dist)}")
    print(f"  labels: {dict(labels_dist)}")

    # ── 2. Load model ─────────────────────────────────────────────────────────
    print("\n[2/6] Loading Phase 12 model stack...")
    extractor, calibrator, session, inp_name, threshold = load_model()

    # ── 3. Run inference ──────────────────────────────────────────────────────
    print("\n[3/6] Running inference on 3300 samples...")
    t0 = time.monotonic()
    BATCH = 256
    texts  = [d["content"] for d in raw]
    prism_scores = []
    for i in range(0, len(texts), BATCH):
        batch = texts[i:i+BATCH]
        scores = prism_score_batch(batch, extractor, calibrator, session, inp_name)
        prism_scores.extend(scores.tolist())
        if (i // BATCH) % 4 == 0:
            print(f"  {i+len(batch)}/{len(texts)}...", end="\r")
    print(f"  Done. {len(prism_scores)} scores in {time.monotonic()-t0:.1f}s")

    # ── 4. Compute signals + CCVL decisions ──────────────────────────────────
    print("\n[4/6] Computing signals + CCVL v2 tri-state decisions...")
    results = []
    raw_uncertain_count = 0
    for d, ps in zip(raw, prism_scores):
        sig = compute_signals(d["content"])
        v, conf, risk_lv, final_s = ccvl_decision(ps, sig)

        # Track whether Platt output was UNCERTAIN before safety bias
        cal_ps = platt_calibrate(ps)
        was_uncertain = (LOW_THRESHOLD <= cal_ps <= HIGH_THRESHOLD)
        # After fusion, was it still uncertain?
        if was_uncertain:
            fused = (0.50 * cal_ps
                     + 0.15 * sig["structure_score"]
                     + 0.15 * sig["repetition_score"]
                     - 0.10 * sig["entropy_score"]
                     - 0.10 * sig["sentence_variance"])
            fused = max(0.0, min(1.0, fused))
            still_unc = (LOW_THRESHOLD <= fused <= HIGH_THRESHOLD)
            if still_unc:
                raw_uncertain_count += 1

        results.append({
            "id":           d["id"],
            "label":        d["label"],     # 'ai' or 'human'
            "split":        d["split"],     # 'ai'/'human'/'adversarial'
            "source":       d["source"],
            "prism_score":  ps,
            "cal_prism":    cal_ps,
            "signals":      sig,
            "verdict":      v,
            "confidence":   conf,
            "risk_level":   risk_lv,
            "final_score":  final_s,
        })

    print(f"  Raw uncertain after safety-bias: {raw_uncertain_count}")

    # ── 5. Compute all metrics ────────────────────────────────────────────────
    print("\n[5/6] Computing metrics...")

    y_true  = [1 if r["label"] == "ai" else 0 for r in results]
    y_pred  = [verdict_to_binary(r["verdict"]) for r in results]
    probs   = [r["prism_score"] for r in results]
    verdicts = [r["verdict"] for r in results]

    # -- Overall metrics
    overall = compute_metrics(y_true, y_pred)
    ece     = compute_ece(y_true, probs)

    # -- Tri-state distribution (post-safety-bias: UNCERTAIN is resolved to HUMAN)
    # Track "raw" uncertain (before safety bias) separately
    verdict_counts = Counter(verdicts)
    ai_verdicts    = verdict_counts.get("AI", 0)
    human_verdicts = verdict_counts.get("HUMAN", 0)

    # unc_raw: samples where Platt output falls in [LOW_THR, HIGH_THR]
    uncertain_raw = [r for r in results if LOW_THRESHOLD <= r["cal_prism"] <= HIGH_THRESHOLD]
    unc_truly_ai  = sum(1 for r in uncertain_raw if r["label"] == "ai")
    unc_truly_hu  = sum(1 for r in uncertain_raw if r["label"] == "human")

    # -- Per-split metrics
    splits_data = defaultdict(list)
    for r, yt, yp in zip(results, y_true, y_pred):
        splits_data[r["split"]].append((yt, yp, r["prism_score"], r["source"]))

    split_metrics = {}
    for sp, rows in splits_data.items():
        yt_s = [x[0] for x in rows]
        yp_s = [x[1] for x in rows]
        split_metrics[sp] = compute_metrics(yt_s, yp_s)

    # Source breakdown within adversarial
    adv_data    = [(r, yt, yp) for r, yt, yp in zip(results, y_true, y_pred) if r["split"] == "adversarial"]
    adv_sources = defaultdict(list)
    for r, yt, yp in adv_data:
        adv_sources[r["source"]].append((yt, yp))

    # -- Error analysis
    false_positives = [r for r, yt, yp in zip(results, y_true, y_pred) if yt == 0 and yp == 1]
    false_negatives = [r for r, yt, yp in zip(results, y_true, y_pred) if yt == 1 and yp == 0]

    fp_scores   = [r["prism_score"] for r in false_positives]
    fn_scores   = [r["prism_score"] for r in false_negatives]

    fp_sources  = Counter(r["source"] for r in false_positives)
    fn_sources  = Counter(r["source"] for r in false_negatives)

    # FP pattern: avg signals
    if false_positives:
        fp_avg_signals = {k: sum(r["signals"][k] for r in false_positives) / len(false_positives)
                          for k in ("entropy_score", "sentence_variance", "repetition_score", "structure_score")}
    else:
        fp_avg_signals = {}

    # -- Threshold sensitivity
    sensitivity_configs = [
        (0.46, 0.60, "Wide (0.46/0.60)"),
        (0.48, 0.58, "Default (0.48/0.58)"),
        (0.50, 0.55, "Narrow (0.50/0.55)"),
    ]
    sensitivity_results = []
    for lo, hi, label in sensitivity_configs:
        yp_s = []
        unc_cnt = 0
        for r in results:
            v_s, _, _, _ = ccvl_decision(r["prism_score"], r["signals"], lo, hi)
            yp_s.append(verdict_to_binary(v_s))
            cal = platt_calibrate(r["prism_score"])
            if lo <= cal <= hi:
                unc_cnt += 1
        m = compute_metrics(y_true, yp_s)
        sensitivity_results.append((label, lo, hi, m, unc_cnt))

    # -- Phase 11 baseline (heuristic detector ensemble)
    # Simulate Phase 11: pure heuristic ensemble from detector.py
    sys.path.insert(0, str(PRISM_ROOT / "app"))
    from detector import detect as detect_heuristic
    print("  Running Phase 11 heuristic baseline (may take ~30s)...")
    p11_probs = []
    p11_start = time.monotonic()
    for d in raw:
        res = detect_heuristic(d["content"])
        p11_probs.append(res.ensemble_score)
    print(f"  Phase 11 done in {time.monotonic()-p11_start:.1f}s")

    p11_threshold = 0.5
    p11_pred = [1 if p >= p11_threshold else 0 for p in p11_probs]
    p11_metrics = compute_metrics(y_true, p11_pred)
    p11_ece     = compute_ece(y_true, p11_probs)

    print("\n[6/6] Writing report...")

    # ── 6. Write report ───────────────────────────────────────────────────────
    def pct(x): return f"{x*100:.2f}%"
    def fmt(x): return f"{x:.4f}"

    report_lines = []
    A = report_lines.append

    A("# KAIRON PRISM Phase 12 — Accuracy Validation Report")
    A("")
    A(f"**Generated:** {time.strftime('%Y-%m-%d %H:%M:%S UTC', time.gmtime())}")
    A(f"**Dataset:** 3300 samples (HC3-ChatGPT × 1100, adversarial × 1100, HC3-human × 1100)")
    A(f"**Pipeline:** Phase 12 ML model (LR + 164-dim features, isotonic calibration) + CCVL v2 tri-state engine")
    A(f"**Random seed:** 42 (training split unchanged)")
    A("")

    # ── Executive Summary ─────────────────────────────────────────────────────
    A("## 1. Executive Summary")
    A("")

    criteria = {
        "Accuracy ≥ 90%":   overall["accuracy"]  >= 0.90,
        "Precision ≥ 90%":  overall["precision"] >= 0.90,
        "Recall ≥ 90%":     overall["recall"]    >= 0.90,
        "FPR < 10%":        overall["fpr"]       < 0.10,
        "F1 ≥ 90%":         overall["f1"]        >= 0.90,
    }
    passed = sum(criteria.values())
    total_criteria = len(criteria)

    if passed == total_criteria:
        verdict_str = "**PASS** — All success criteria met."
    elif passed >= 3:
        verdict_str = f"**PARTIAL** — {passed}/{total_criteria} criteria met."
    else:
        verdict_str = f"**FAIL** — Only {passed}/{total_criteria} criteria met."

    A(f"**Final Verdict:** {verdict_str}")
    A("")
    A("| Criterion | Target | Actual | Result |")
    A("|-----------|--------|--------|--------|")
    for crit, ok in criteria.items():
        target = crit.split(" ")[-1]
        actual_key = crit.split(" ")[0].lower()
        actual_val = overall.get(actual_key, 0.0)
        A(f"| {crit} | {target} | {pct(actual_val)} | {'✅' if ok else '❌'} |")
    A("")

    # ── Full Metrics Table ────────────────────────────────────────────────────
    A("## 2. Full Metrics Table (Phase 12, 3300 samples)")
    A("")
    A("| Metric | Value |")
    A("|--------|-------|")
    A(f"| Accuracy       | {pct(overall['accuracy'])} |")
    A(f"| Precision      | {pct(overall['precision'])} |")
    A(f"| Recall         | {pct(overall['recall'])} |")
    A(f"| F1-Score       | {pct(overall['f1'])} |")
    A(f"| FPR            | {pct(overall['fpr'])} |")
    A(f"| FNR            | {pct(overall['fnr'])} |")
    A(f"| True Positives | {overall['tp']} |")
    A(f"| True Negatives | {overall['tn']} |")
    A(f"| False Positives| {overall['fp']} |")
    A(f"| False Negatives| {overall['fn']} |")
    A(f"| ECE (10 bins)  | {fmt(ece)} |")
    A(f"| Total Samples  | {overall['total']} |")
    A(f"| AI samples     | {overall['n_pos']} |")
    A(f"| Human samples  | {overall['n_neg']} |")
    A("")

    # ── Tri-state Distribution ────────────────────────────────────────────────
    A("## 3. Tri-State Distribution (CCVL v2)")
    A("")
    A("*After safety bias: UNCERTAIN resolves to HUMAN (LOW_CONFIDENCE).*")
    A("")
    total = len(results)
    A(f"| Verdict | Count | Percentage |")
    A(f"|---------|-------|-----------|")
    A(f"| AI      | {ai_verdicts}  | {pct(ai_verdicts/total)} |")
    A(f"| HUMAN   | {human_verdicts} | {pct(human_verdicts/total)} |")
    A(f"| *(UNCERTAIN zone — pre safety bias)* | {len(uncertain_raw)} | {pct(len(uncertain_raw)/total)} |")
    A("")
    A("### Uncertainty Zone Quality")
    A("")
    A(f"Samples with cal_prism ∈ [{LOW_THRESHOLD}, {HIGH_THRESHOLD}]: **{len(uncertain_raw)}**")
    if uncertain_raw:
        A(f"")
        A(f"| True Label | Count | Pct of uncertain zone |")
        A(f"|------------|-------|-----------------------|")
        A(f"| AI         | {unc_truly_ai} | {pct(unc_truly_ai/len(uncertain_raw) if uncertain_raw else 0)} |")
        A(f"| Human      | {unc_truly_hu} | {pct(unc_truly_hu/len(uncertain_raw) if uncertain_raw else 0)} |")
        A("")
        A(f"Safety bias (→ HUMAN) is correct {pct(unc_truly_hu/len(uncertain_raw) if uncertain_raw else 0)} of the time for uncertain-zone samples.")
    else:
        A("")
        A("No samples fell into the raw uncertain zone (all decisively classified by Platt output).")
    A("")

    # ── Calibration ───────────────────────────────────────────────────────────
    A("## 4. Calibration Analysis")
    A("")
    A("ECE (Expected Calibration Error) measures alignment between predicted probability and observed accuracy.")
    A("Lower is better. ECE < 0.05 is considered well-calibrated.")
    A("")
    A(f"| Model | ECE |")
    A(f"|-------|-----|")
    A(f"| Phase 12 (ML + isotonic) | {fmt(ece)} |")
    A(f"| Phase 11 (heuristics)    | {fmt(p11_ece)} |")
    A("")

    # ── Per-Split Analysis ────────────────────────────────────────────────────
    A("## 5. Per-Split Analysis")
    A("")
    A("| Split | N | Accuracy | Precision | Recall | F1 | FPR | FNR | TP | TN | FP | FN |")
    A("|-------|---|----------|-----------|--------|----|-----|-----|----|----|----|----|")
    for sp in ["human", "ai", "adversarial"]:
        if sp not in split_metrics:
            continue
        m = split_metrics[sp]
        n = m["total"]
        A(f"| {sp:<12} | {n} | {pct(m['accuracy'])} | {pct(m['precision'])} | {pct(m['recall'])} | {pct(m['f1'])} | {pct(m['fpr'])} | {pct(m['fnr'])} | {m['tp']} | {m['tn']} | {m['fp']} | {m['fn']} |")
    A("")

    A("### Adversarial Sub-Source Breakdown")
    A("")
    A("| Source | N | FP | FN | Accuracy |")
    A("|--------|---|----|----|----------|")
    for src, rows in sorted(adv_sources.items()):
        yt_a = [x[0] for x in rows]
        yp_a = [x[1] for x in rows]
        m_a  = compute_metrics(yt_a, yp_a)
        A(f"| {src} | {m_a['total']} | {m_a['fp']} | {m_a['fn']} | {pct(m_a['accuracy'])} |")
    A("")

    # ── Error Analysis ────────────────────────────────────────────────────────
    A("## 6. Error Analysis")
    A("")
    A("### False Positives (Human classified as AI)")
    A("")
    A(f"**Count:** {len(false_positives)}")
    if false_positives:
        avg_fp = sum(fp_scores) / len(fp_scores)
        A(f"**Average prism_score:** {fmt(avg_fp)}")
        A(f"**Source breakdown:**")
        for src, cnt in fp_sources.most_common():
            A(f"  - {src}: {cnt}")
        A("")
        A("**Average signal values for FPs:**")
        A("")
        A("| Signal | Avg Value | Interpretation |")
        A("|--------|-----------|---------------|")
        for sig, val in fp_avg_signals.items():
            interp = {
                "entropy_score":     "high = human-like vocabulary diversity",
                "sentence_variance": "high = human-like irregular sentences",
                "repetition_score":  "high = AI-like phrase repetition",
                "structure_score":   "high = AI-like structural uniformity",
            }.get(sig, "")
            A(f"| {sig} | {fmt(val)} | {interp} |")
    else:
        A("*No false positives.*")
    A("")

    A("### False Negatives (AI classified as Human)")
    A("")
    A(f"**Count:** {len(false_negatives)}")
    if false_negatives:
        avg_fn = sum(fn_scores) / len(fn_scores)
        A(f"**Average prism_score:** {fmt(avg_fn)}")
        A(f"**Source breakdown:**")
        for src, cnt in fn_sources.most_common():
            A(f"  - {src}: {cnt}")
        A("")
        A("*FNs are AI samples that scored below the human threshold. High occurrence in*")
        A("*adversarial-humanmarker and adversarial-lightedit indicates effective human-mimicry.*")
    else:
        A("*No false negatives.*")
    A("")

    # ── Threshold Sensitivity ─────────────────────────────────────────────────
    A("## 7. Threshold Sensitivity Analysis")
    A("")
    A("| Config | Low/High | Accuracy | Precision | Recall | F1 | FPR | FNR | Uncertain Zone |")
    A("|--------|----------|----------|-----------|--------|----|-----|-----|----------------|")
    for label, lo, hi, m, unc_cnt in sensitivity_results:
        A(f"| {label} | {lo}/{hi} | {pct(m['accuracy'])} | {pct(m['precision'])} | {pct(m['recall'])} | {pct(m['f1'])} | {pct(m['fpr'])} | {pct(m['fnr'])} | {unc_cnt} |")
    A("")

    # ── Phase 11 vs Phase 12 Comparison ──────────────────────────────────────
    A("## 8. Phase 11 vs Phase 12 Comparison")
    A("")
    A("| Metric | Phase 11 (Heuristics) | Phase 12 (ML v2) | Delta |")
    A("|--------|-----------------------|------------------|-------|")
    for key, label in [("accuracy","Accuracy"), ("precision","Precision"), ("recall","Recall"),
                       ("f1","F1-Score"), ("fpr","FPR"), ("fnr","FNR")]:
        v11 = p11_metrics[key]
        v12 = overall[key]
        delta = v12 - v11
        sign  = "+" if delta >= 0 else ""
        # For FPR/FNR, lower is better — flag improvement if negative delta
        if key in ("fpr", "fnr"):
            indicator = "✅" if delta < 0 else ("➡️" if abs(delta) < 0.005 else "⚠️")
        else:
            indicator = "✅" if delta > 0.005 else ("➡️" if abs(delta) < 0.005 else "⚠️")
        A(f"| {label} | {pct(v11)} | {pct(v12)} | {sign}{pct(abs(delta))} {indicator} |")
    A(f"| ECE | {fmt(p11_ece)} | {fmt(ece)} | {'better' if ece < p11_ece else 'worse'} |")
    A("")

    # ── Final Verdict ─────────────────────────────────────────────────────────
    A("## 9. Final Verdict")
    A("")
    A(f"### {verdict_str}")
    A("")
    A("| Criterion | Target | Actual | Pass? |")
    A("|-----------|--------|--------|-------|")
    for crit, ok in criteria.items():
        target = crit.split()[-1]
        actual_key = crit.split()[0].lower()
        actual_val = overall.get(actual_key, 0.0)
        A(f"| {crit} | {target} | {pct(actual_val)} | {'✅ PASS' if ok else '❌ FAIL'} |")
    A("")

    if all(criteria.values()):
        A("Phase 12 **passes all production readiness criteria**. The ML v2 pipeline with")
        A("CCVL tri-state engine is ready for production deployment.")
    elif passed >= 3:
        A("Phase 12 passes the majority of criteria. Review failing criteria before production.")
    else:
        A("Phase 12 does not meet minimum production criteria. Further tuning required.")
    A("")
    A("---")
    A("*Report generated by `scripts/phase12_validation.py` — KAIRON PRISM Phase 12*")

    # Write report
    RESULTS_DIR.mkdir(parents=True, exist_ok=True)
    REPORT_PATH.write_text("\n".join(report_lines))
    print(f"\nReport written to: {REPORT_PATH}")

    # Print summary to console
    print("\n" + "="*60)
    print(f"PHASE 12 VALIDATION RESULTS")
    print("="*60)
    print(f"  Accuracy:   {pct(overall['accuracy'])}")
    print(f"  Precision:  {pct(overall['precision'])}")
    print(f"  Recall:     {pct(overall['recall'])}")
    print(f"  F1:         {pct(overall['f1'])}")
    print(f"  FPR:        {pct(overall['fpr'])}  (target < 10%)")
    print(f"  FNR:        {pct(overall['fnr'])}")
    print(f"  ECE:        {fmt(ece)}")
    print(f"  FP count:   {overall['fp']}  |  FN count: {overall['fn']}")
    print(f"  Uncertain zone: {len(uncertain_raw)} samples (pre safety-bias)")
    print(f"\n  VERDICT: {verdict_str}")
    print("="*60)

    return overall


if __name__ == "__main__":
    run_evaluation()

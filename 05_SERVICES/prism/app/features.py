"""
KAIRON PRISM Phase 12 — Feature extraction for v2 ML model.

Shared between:
  - scripts/train_prism_v2.py  (fit + transform during training)
  - app/ml_detector.py         (transform at inference time via loaded pickle)

The FeatureExtractor must live in an importable module so that pickle
can resolve the class when loading feature_extractor.pkl at runtime.
"""
from __future__ import annotations

import math
import re
from collections import Counter
from typing import List

import numpy as np
from sklearn.decomposition import TruncatedSVD
from sklearn.feature_extraction.text import TfidfVectorizer
from sklearn.preprocessing import StandardScaler

# ── Constants ──────────────────────────────────────────────────────────────────

N_TFIDF_COMPONENTS = 150
N_ENGINEERED       = 14
N_FEATURES         = N_TFIDF_COMPONENTS + N_ENGINEERED  # 164

STOPWORDS = frozenset([
    "the", "a", "an", "and", "or", "but", "in", "on", "at", "to", "for",
    "of", "with", "by", "from", "is", "was", "are", "were", "be", "been",
    "being", "have", "has", "had", "do", "does", "did", "will", "would",
    "could", "should", "may", "might", "shall", "can", "this", "that",
    "these", "those", "it", "its", "i", "you", "he", "she", "we", "they",
    "me", "him", "her", "us", "them", "my", "your", "his", "their", "our",
    "not", "no", "as", "so", "if", "when", "what", "which", "who", "how",
    "all", "each", "both", "few", "more", "most", "other", "some", "such",
    "than", "then", "there", "up", "out", "about", "into", "through", "just",
    "also", "very", "only", "over", "after", "before", "while", "even",
    "still", "back", "down", "now", "where", "why",
])

TOP_COMMON = frozenset([
    "time", "year", "people", "way", "day", "world", "life", "work",
    "government", "number", "system", "question", "night", "point",
    "home", "water", "room", "area", "money", "story", "fact", "month",
    "right", "study", "book", "eye", "job", "word", "business", "issue",
    "side", "kind", "head", "house", "service", "friend", "father",
    "power", "hour", "game", "line", "end", "order", "door", "body",
    "family", "mind", "city", "police", "real", "society", "love",
    "state", "process", "public", "course", "problem", "food", "idea",
    "together", "next", "street", "example", "death", "control", "car",
    "team", "free", "difference", "run", "million", "past", "national",
    "moment", "relationship", "country", "change", "reason", "law",
    "result", "last", "act", "sense", "light", "cost", "look", "music",
    "support", "help", "call", "move", "hear", "set", "group", "play",
    "health", "action", "school", "war", "security", "force", "community",
    "important", "american", "white", "strong", "level", "value", "plan",
    "age", "face", "show", "data", "voice", "price", "role", "interest",
    "effect", "best", "good", "bad", "care", "possible", "land", "need",
    "center", "fire", "hold", "full", "open", "start", "provide", "use",
])

AI_TRANSITIONS = frozenset([
    "however", "therefore", "furthermore", "additionally", "moreover",
    "consequently", "in conclusion", "in summary", "it is important",
    "it should be noted", "it is worth noting", "as a result", "notably",
    "significantly", "importantly", "to summarize", "in essence",
    "it is clear", "it is evident", "on the other hand", "in contrast",
    "having said that", "in addition", "it is important to note",
    "first and foremost", "it is worth", "in light of", "with respect to",
    "it can be argued", "it is essential", "it is crucial",
    "this highlights", "this demonstrates", "this suggests",
    "this indicates", "one can observe", "it should be noted that",
    "it is widely recognized", "it has been shown", "plays a crucial role",
    "plays a key role", "plays an important role",
])

_PASSIVE_RE  = re.compile(r'\b(is|are|was|were|be|been|being)\s+\w+(?:ed|en)\b', re.IGNORECASE)
_SENT_SPLIT  = re.compile(r'[.!?]+')


# ── Feature functions ──────────────────────────────────────────────────────────

def _shannon_entropy(counts: Counter, total: int) -> float:
    if total == 0:
        return 0.0
    h     = -sum((c / total) * math.log2(c / total + 1e-12) for c in counts.values())
    denom = math.log2(len(counts) + 1)
    return h / denom if denom > 0 else 0.0


def extract_engineered(text: str) -> np.ndarray:
    """Extract 14 engineered features from a single text string."""
    words   = text.lower().split()
    n_words = max(1, len(words))

    # Structural
    raw_sents = _SENT_SPLIT.split(text)
    sents     = [s.strip() for s in raw_sents if s.strip()]
    n_sents   = max(1, len(sents))
    sent_lens = [len(s.split()) for s in sents] if sents else [n_words]

    sent_count  = min(1.0, n_sents / 20.0)
    mean_sl     = float(np.mean(sent_lens))
    std_sl      = float(np.std(sent_lens))
    cv_sl       = std_sl / (mean_sl + 1e-8)
    avg_sl      = mean_sl / 30.0
    sent_len_cv = min(1.0, cv_sl)

    # Lexical
    vocab_richness = len(set(words)) / n_words
    rare_words     = sum(1 for w in words if w not in STOPWORDS and w not in TOP_COMMON and len(w) > 3)
    rare_word_freq = rare_words / n_words
    stop_count     = sum(1 for w in words if w in STOPWORDS)
    stopword_ratio = stop_count / n_words

    # Style
    punct_chars   = sum(1 for c in text if c in '.,;:!?-()')
    punct_freq    = punct_chars / max(1, len(text))
    passive_hits  = len(_PASSIVE_RE.findall(text))
    passive_score = min(1.0, passive_hits / (n_sents * 2.0 + 1e-8))

    if n_words >= 10:
        fivegrams  = [tuple(words[i:i+5]) for i in range(n_words - 4)]
        rep_score  = 1.0 - len(set(fivegrams)) / len(fivegrams)
    else:
        rep_score  = 0.0

    # Entropy
    token_ent = _shannon_entropy(Counter(words), n_words)
    char_ent  = _shannon_entropy(Counter(text.lower()), max(1, len(text)))

    # AI-specific
    lower         = text.lower()
    ai_hits       = sum(1 for phrase in AI_TRANSITIONS if phrase in lower)
    ai_phrase_den = min(1.0, ai_hits / (n_words / 100.0 + 1e-8) / 5.0)
    uniformity    = max(0.0, 1.0 - min(1.0, cv_sl / 1.5))
    verbosity     = min(1.0, mean_sl / 25.0)

    return np.array([
        sent_count, avg_sl, sent_len_cv,
        vocab_richness, rare_word_freq, stopword_ratio,
        punct_freq, passive_score, rep_score,
        token_ent, char_ent,
        ai_phrase_den, uniformity, verbosity,
    ], dtype=np.float32)


# ── FeatureExtractor ───────────────────────────────────────────────────────────

class FeatureExtractor:
    """
    TF-IDF (word 1-2 grams, 5 000 vocab) → TruncatedSVD (150 components)
    + 14 engineered features → StandardScaler → 164-dim float32 vector.

    Fit on training data; transform at inference time.
    Serialised as models/feature_extractor.pkl.
    """

    def __init__(self) -> None:
        self.tfidf  = TfidfVectorizer(
            ngram_range=(1, 2),
            max_features=5000,
            sublinear_tf=True,
            min_df=2,
            strip_accents="unicode",
            analyzer="word",
        )
        self.svd    = TruncatedSVD(n_components=N_TFIDF_COMPONENTS, random_state=42)
        self.scaler = StandardScaler()
        self.fitted = False

    def fit(self, texts: List[str]) -> "FeatureExtractor":
        sparse   = self.tfidf.fit_transform(texts)
        tfidf_d  = self.svd.fit_transform(sparse)
        eng      = np.vstack([extract_engineered(t) for t in texts])
        combined = np.hstack([tfidf_d, eng])
        self.scaler.fit(combined)
        self.fitted = True
        return self

    def transform(self, texts: List[str]) -> np.ndarray:
        sparse   = self.tfidf.transform(texts)
        tfidf_d  = self.svd.transform(sparse)
        eng      = np.vstack([extract_engineered(t) for t in texts])
        combined = np.hstack([tfidf_d, eng])
        return self.scaler.transform(combined).astype(np.float32)

    def fit_transform(self, texts: List[str]) -> np.ndarray:
        return self.fit(texts).transform(texts)

# oracle-service — External Truth Ingestion

Fetch, normalize, validate; push verified signals into execution engine.

**Structure (planned):**
```
oracle-service/
├── adapters/     # finance/, weather/, iot/
├── normalization/
├── validator/
└── cache/
```

**Responsibilities:** External APIs (Alpha Vantage, OpenWeather, etc.); event normalization; sanity checks; cache for rate limits.

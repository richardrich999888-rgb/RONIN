# KAIRON 5-Minute Integration Quickstart

## 1) Evaluate Content (Gateway)
```bash
curl -s -X POST http://localhost:8080/v1/trust/evaluate \
  -H "x-api-key: kairon-dev-key" \
  -F "content=@./sample.txt;type=text/plain" \
  -F "content_type=text" \
  -F "agent_token=$AGENT_TOKEN" \
  -F "kts_mode=true"
```

## 2) Verify Response (Rust CLI)
```bash
cd /Users/richardrich/Desktop/KAIRON/kairon
cargo run -p kairon-kts-verify --bin kairon-verify -- ./response.json --chrono-url http://localhost:8084
```

## 3) JavaScript SDK
```ts
import { KaironClient } from "@kairon/trust-sdk";

const client = new KaironClient({ baseUrl: "http://localhost:8080" });
const response = await client.evaluateContent({
  content: "hello world",
  contentType: "text",
  agentToken: process.env.AGENT_TOKEN!,
  apiKey: "kairon-dev-key",
  ktsMode: true,
});
const report = await client.verifyResponse(response);
console.log(report.valid ? "VALID" : "INVALID");
```

## 4) Python SDK
```python
from kairon.trust_sdk import TrustClient

client = TrustClient(base_url="http://localhost:8080")
resp = client.evaluate(
    content="hello world",
    content_type="text",
    agent_token=AGENT_TOKEN,
    api_key="kairon-dev-key",
    kts_mode=True,
)
report = client.verify(resp, chrono_base_url="http://localhost:8084")
print("VALID" if report.valid else "INVALID")
```

## 5) Compatibility Mode
- Legacy response only:
```bash
-F "legacy_mode=true" -F "kts_mode=false"
```
- Full protocol response:
```bash
-F "kts_mode=true"
```

## Webhook Callback
- Send callback after evaluation:
```bash
-F "webhook_url=https://example.com/kairon-callback" -F "webhook_retries=3"
```
- Verify callback signature:
  - Header: `X-Kairon-Webhook-Timestamp`
  - Header: `X-Kairon-Webhook-Signature`
  - Signature format: `HMAC_SHA256_HEX(secret, timestamp + "." + raw_payload)`

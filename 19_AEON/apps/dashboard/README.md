# AEON Dashboard

User-facing UI: execution view, policy status, telemetry. Consumes events from telemetry/event-bus; no direct kernel access.

- **Stack:** React 18, TypeScript, Vite.
- **Workspace deps:** `@aeon/common-types`, `@aeon/event-schema`.

```bash
npm install && npm run dev   # http://localhost:3000
npm run build                # dist/
```

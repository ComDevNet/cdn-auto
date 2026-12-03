---
title: Onboarding Hub
description: Audience-tailored guides to cdn-auto, the Raspberry Pi edge automation that harvests usage logs and OC4D assessment results into a durable queue and uploads them to Amazon S3.
---

# Onboarding Hub

cdn-auto runs on Raspberry Pi field servers (CDN / Rachel OS). It **harvests** usage logs and OC4D assessment results into a durable on-disk queue, then **dispatches** them to Amazon S3 whenever the device is online and inside its upload window. It also backs up the local OC4D PostgreSQL database.

Pick the guide that matches your job. Each one stands alone.

| Guide | Audience | You will learn | Time |
|-------|----------|----------------|------|
| [Contributor Guide](./contributor-guide.md) | Engineers who will change the code (Bash and Python) | Setup, the data path end to end, the queue, tests, a first change, a 45-term glossary | 45-60 min |
| [Staff Engineer Guide](./staff-engineer-guide.md) | Staff and principal engineers evaluating or owning the design | The harvest/dispatch plus durable-queue insight, trade-offs, failure modes, reading order | 45 min |
| [Executive Guide](./executive-guide.md) | Directors, VPs, program owners | What the system delivers, where it can fail, what it costs to run | 15-20 min |
| [Product Manager Guide](./product-manager-guide.md) | Product managers and program staff | Who uses it, what each person experiences, current limits | 15-20 min |

## The one-minute version

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#1e293b','primaryTextColor':'#e2e8f0','primaryBorderColor':'#475569','lineColor':'#94a3b8','secondaryColor':'#0f172a','tertiaryColor':'#111827','background':'#0b1020','edgeLabelBackground':'#0b1020'}}}%%
flowchart LR
  A["Learning server<br/>on the Pi"] -->|"usage logs,<br/>assessment results"| H["Harvester<br/>(runs hourly or more)"]
  H --> Q[("Local queue<br/>on disk")]
  Q --> D["Dispatcher<br/>(every minute, if online<br/>and in window)"]
  D --> S3[("Amazon S3")]
  S3 --> C["OC4D cloud<br/>dashboards"]
  style A fill:#1e293b,stroke:#475569,color:#e2e8f0
  style H fill:#0f2a44,stroke:#3b82f6,color:#bfdbfe
  style Q fill:#2a1a0b,stroke:#a16207,color:#fde68a
  style D fill:#0f2a44,stroke:#3b82f6,color:#bfdbfe
  style S3 fill:#052e1c,stroke:#16a34a,color:#bbf7d0
  style C fill:#1e293b,stroke:#475569,color:#e2e8f0
```

The key idea: **collecting and sending are separate jobs joined by a queue on disk**, so power cuts and missing internet delay data instead of losing it.

## Where to go next

- Reference: [wiki home](../index.md), [Overview](../01-getting-started/overview.md), [Quick reference](../01-getting-started/quick-reference.md)
- Architecture: [System overview](../02-architecture/system-overview.md), [Harvest and dispatch](../02-architecture/harvest-dispatch.md), [Queue protocol](../02-architecture/queue-protocol.md)
- Operating it: [Runbooks](../06-operations/runbooks.md), [Troubleshooting](../06-operations/troubleshooting.md)
- Why it is built this way: [Architecture decisions](../09-decisions/adrs.md)
- Single-file reference: [DEVELOPER-WIKI.md](https://github.com/ComDevNet/cdn-auto/blob/main/docs/DEVELOPER-WIKI.md)

## Related Pages

- [Overview](../01-getting-started/overview.md)
- [Local setup](../01-getting-started/local-setup.md)
- [Testing guide](../07-testing/testing-guide.md)
- [Security](../08-security/security.md)

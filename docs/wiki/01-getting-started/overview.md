---
title: CDN Auto Overview
description: What cdn-auto is, what it owns, how the harvester and dispatcher fit together, and where to read next.
outline: deep
---

# CDN Auto Overview

CDN Auto is the **edge automation toolkit** for CDN / Rachel OS field servers (Raspberry Pi). It collects usage logs and OC4D assessment results while the device is powered on, parks the results in a durable on-disk queue, and uploads them to AWS S3 when the device is online and an upload window is open. It also backs up the local OC4D Postgres database on a timer. The project is written in Bash and Python and is **not supported on Windows** ([README.md:3](https://github.com/ComDevNet/cdn-auto/blob/main/README.md#L3)).

::: tip Source of truth
When prose and code disagree, trust the code. The single-file reference is [docs/DEVELOPER-WIKI.md](https://github.com/ComDevNet/cdn-auto/blob/main/docs/DEVELOPER-WIKI.md) and a few of its statements have drifted from the scripts. Known drift is listed in [Documentation drift](#documentation-drift).
:::

## What it does

| Capability | Where it lives |
|------------|----------------|
| Interactive operator menu (`cdn-auto`) | [main.sh:45-85](https://github.com/ComDevNet/cdn-auto/blob/main/main.sh#L45) |
| Harvest: collect → process → filter → enqueue | [scripts/data/automation/runner.sh:443-466](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L443) |
| Dispatch: window check → connectivity check → flush queue to S3 | [scripts/data/automation/runner.sh:468-487](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L468) |
| Durable queue with `pending` / `uploading` / `completed` / `failed` states | [scripts/data/lib/s3_helpers.sh:8-9](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L8) |
| OC4D assessment harvest (Postgres first, HTTP API fallback) | [scripts/data/process/processors/assessment.py:1994](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L1994) |
| systemd harvester and dispatcher timers | [scripts/data/automation/install.sh:166-249](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L166) |
| Postgres backup/restore for the `oc4d_db` container | [scripts/database/README.md](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/README.md) |
| Storage-pressure repair, service recovery, S3 gap backfill | [scripts/data/automation/README.md:85-126](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/README.md#L85) |

## The two halves

The central design idea is that **gathering data never needs the network** and **sending data never needs to re-read the logs**. Harvest writes finished files into a queue. Dispatch only moves queue files to S3.

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#1e293b','primaryTextColor':'#e2e8f0','primaryBorderColor':'#475569','lineColor':'#94a3b8','secondaryColor':'#0f172a','tertiaryColor':'#111827','background':'#0b1020','clusterBkg':'#0f172a','clusterBorder':'#334155','edgeLabelBackground':'#0b1020'}}}%%
flowchart LR
  subgraph Harvester["Harvester (offline OK)"]
    L1["RACHEL logs<br/>/var/log/oc4d etc."] --> P1["Python processor<br/>summary.csv"]
    P1 --> F1["time-window filter"]
    L2["ModuleGaze logs<br/>/var/log/modulegaze"] --> P2["modulegaze.py"]
    P2 --> F2["time-window filter"]
    DB[("OC4D Postgres<br/>oc4d_db")] --> A1["assessment.py"]
    API["OC4D HTTP API<br/>fallback"] -.-> A1
  end
  F1 --> Q[("00_UPLOAD_QUEUE<br/>stage/pending")]
  F2 --> Q
  A1 --> Q
  subgraph Dispatcher["Dispatcher (needs uplink + open window)"]
    W{"upload window<br/>open?"} -->|yes| N{"S3 reachable?"}
    N -->|yes| FL["flush_all_queues"]
  end
  Q --> W
  FL --> S3[("AWS S3")]
  style Harvester fill:#0f172a,stroke:#334155,color:#e2e8f0
  style Dispatcher fill:#0f172a,stroke:#334155,color:#e2e8f0
  style Q fill:#1e3a5f,stroke:#60a5fa,color:#e2e8f0
  style S3 fill:#14532d,stroke:#4ade80,color:#e2e8f0
  style DB fill:#3b1d4e,stroke:#c084fc,color:#e2e8f0
```

Sources: [README.md:58-64](https://github.com/ComDevNet/cdn-auto/blob/main/README.md#L58), [scripts/data/automation/runner.sh:443-487](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L443), [docs/DEVELOPER-WIKI.md:227-257](https://github.com/ComDevNet/cdn-auto/blob/main/docs/DEVELOPER-WIKI.md#L227).

## Data streams and destinations

| Stream | Source | Queue stage | Destination | Notes |
|--------|--------|-------------|-------------|-------|
| RACHEL usage | Server logs (`/var/log/apache2`, `/var/log/oc4d`, `/var/log/dhub` depending on `SERVER_VERSION`) | `RACHEL` | `S3_BUCKET` under `RACHEL/` | [runner.sh:130-170](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L130) |
| ModuleGaze | `/var/log/modulegaze` sessions logs | `ModuleGaze` | `S3_BUCKET` under `ModuleGaze/` | Optional via `MODULEGAZE_ENABLED` |
| OC4D assessments | Local Postgres, then API fallback | `OC4DAssessments` | `OC4D_BUCKET` (default `oc4d-raw-reports`) | Results plus marking-scheme CSV and subject JSON |
| DB backups | `pg_dump` in the `oc4d_db` container | none (local files) | `/var/backups/oc4d/database` | Not uploaded to S3 by this repo |

Destinations are listed in [README.md:66-70](https://github.com/ComDevNet/cdn-auto/blob/main/README.md#L66). Kolibri is explicitly out of scope ([CHANGELOG.md:26](https://github.com/ComDevNet/cdn-auto/blob/main/CHANGELOG.md#L26)).

## What this repo does not own

- OC4D Postgres schema and migrations (`oc4d-server`), cloud Lambdas, DynamoDB, Docker images, Terraform, CI workflows ([README.md:18](https://github.com/ComDevNet/cdn-auto/blob/main/README.md#L18)).
- It is an HTTP **client** only. It does not expose any API ([docs/DEVELOPER-WIKI.md:840](https://github.com/ComDevNet/cdn-auto/blob/main/docs/DEVELOPER-WIKI.md#L840)).
- Cloud-side ingest (sibling `oc4d`, re-checked 2026-03-03): `csv-report-generator-triggered` ingests **RACHEL / Kolibri / ModuleGaze** plus **Assessments / MarkingSchemes** when keys land on the watched bucket with the expected shapes — see [DEVELOPER-WIKI §14](../../DEVELOPER-WIKI.md#14-cloud-ingest-verified-against-oc4d) and [Upload and S3](../03-data-pipeline/upload-and-s3.md).

## Repository map (abridged)

| Path | Responsibility |
|------|----------------|
| `main.sh`, `install.sh`, `exit.sh` | Root menu, host bootstrap, exit |
| `scripts/data/automation/` | Harvest/dispatch runner, installers, configure, repair, recover, backfill, status |
| `scripts/data/lib/` | Queue state machine, S3 helpers, OC4D helpers, resilience gates, tests |
| `scripts/data/process/processors/` | Python log and assessment processors |
| `scripts/database/` | Backup, restore, install, status for `oc4d_db` |
| `scripts/system/`, `vpn/`, `update/`, `troubleshoot/` | Other menus (Wi-Fi, ZeroTier, self-update, storage) |
| `config/` | `automation.conf` (generated, gitignored), OC4D mapping files |
| `00_DATA/` | Runtime data (gitignored): collected logs, processed output, queue |

See [docs/DEVELOPER-WIKI.md:118-163](https://github.com/ComDevNet/cdn-auto/blob/main/docs/DEVELOPER-WIKI.md#L118) and [.gitignore:1-4](https://github.com/ComDevNet/cdn-auto/blob/main/.gitignore#L1).

## Documentation drift

The wiki and READMEs were refreshed unevenly. Where they differ from scripts, these pages follow the scripts:

| Topic | Developer wiki says | Code says |
|-------|--------------------|-----------|
| Dispatcher timer | `OnCalendar=hourly` ([DEVELOPER-WIKI.md:1068](https://github.com/ComDevNet/cdn-auto/blob/main/docs/DEVELOPER-WIKI.md#L1068)) | `OnBootSec=5min`, `OnUnitInactiveSec=60s` ([install.sh:241-245](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L241)) |
| `failed/` queue state | Reserved, not used by flush ([DEVELOPER-WIKI.md:519](https://github.com/ComDevNet/cdn-auto/blob/main/docs/DEVELOPER-WIKI.md#L519)) | Anything in `failed/` is moved back to `pending/` on every queue prepare ([s3_helpers.sh:190-203](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L190)) |
| Completed-queue purge | `QUEUE_COMPLETED_RETENTION_DAYS=7` purges old files ([DEVELOPER-WIKI.md:352](https://github.com/ComDevNet/cdn-auto/blob/main/docs/DEVELOPER-WIKI.md#L352)) | `purge_completed_queue` is a no-op ([s3_helpers.sh:208-212](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L208)) |
| Dispatcher lock wait | `flock -w 900` for all wrappers ([DEVELOPER-WIKI.md:267](https://github.com/ComDevNet/cdn-auto/blob/main/docs/DEVELOPER-WIKI.md#L267)) | Dispatcher wrapper uses non-blocking `flock -n` ([install.sh:101](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L101)) |
| Memory and disk gates | Not described | Tiered memory gates and disk-pressure pause ([resilience_helpers.sh:7-82](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L7)) |

## Related Pages

- [Local setup](./local-setup.md)
- [Quick reference](./quick-reference.md)
- [Systemd and scheduling](../06-operations/systemd-and-scheduling.md)
- [Runbooks](../06-operations/runbooks.md)
- [Architecture decisions](../09-decisions/adrs.md)
- [Onboarding index](../onboarding/index.md)
- [System overview](../02-architecture/system-overview.md)
- [Harvest and dispatch](../02-architecture/harvest-dispatch.md)
- [Queue protocol](../02-architecture/queue-protocol.md)
- [Repository structure](../02-architecture/repository-structure.md)
- [Testing guide](../07-testing/testing-guide.md)
- [Security](../08-security/security.md)

<h1 align="center"> CDN Auto </h1>

> Edge automation for CDN / Rachel OS (Raspberry Pi): harvest usage logs + OC4D assessments, queue uploads offline-safe, back up local Postgres. **Not for Windows.**

<p align="center">
  <img src="./img/shot.png" alt="Screenshot" width="600">
</p>

## What it is

CDN Auto is the **edge glue** on field Raspberry Pi servers. It:

- Collects access / ModuleGaze logs and processes them into CSV summaries
- Harvests OC4D assessment results (local Postgres first, API fallback) plus marking schemes
- Enqueues artifacts in a durable on-disk queue that survives power loss and offline periods
- Uploads to AWS S3 only when online and inside a configured upload window
- Optionally backs up the local OC4D Docker Postgres on a timer

## Main features

| Feature | Detail |
|---------|--------|
| Harvest / dispatch split | Separate systemd timers; harvest never requires network |
| Durable upload queue | `pending` → `uploading` → `completed` per stage |
| Near-realtime schedules | 15 / 30 / 60 minute cadence |
| OC4D assessments | DB-first sync + S3 delivery |
| Ops repair tooling | Storage blowup repair, service recover, S3 day backfill |
| Database backups | `oc4d-db-backup.timer` (every 6 hours) |

## Technology stack

| Layer | Tech |
|-------|------|
| Orchestration | Bash + systemd |
| Processors | Python 3 (`user-agents` for UA parsing) |
| Storage / transport | On-disk queue, AWS CLI → S3 |
| Local data | Docker Postgres (`oc4d_db`) |
| VPN | ZeroTier |

## Documentation

| Doc | When to open it |
|-----|-----------------|
| **[docs/README.md](docs/README.md)** | **Documentation hub** — wiki, onboarding, codebase snapshots |
| **[docs/wiki/](docs/wiki/index.md)** | Structured technical wiki (architecture, pipeline, ops, ADRs) |
| **[docs/codebase/](docs/codebase/STACK.md)** | Acquire Codebase Knowledge snapshots |
| [docs/DEVELOPER-WIKI.md](docs/DEVELOPER-WIKI.md) | Single-file complete reference (offline / grep) |
| [config/README.md](config/README.md) | Every `automation.conf` key |
| [scripts/data/automation/README.md](scripts/data/automation/README.md) | Day-to-day harvester / dispatcher ops |
| [CHANGELOG.md](CHANGELOG.md) | Release history |

This repo has **no** Dockerfiles, Terraform, or CI workflows. Schema ownership for OC4D Postgres lives in `oc4d-server`; docs describe what cdn-auto **reads and writes**.

---

## Quick start (Pi)

```bash
git clone https://github.com/ComDevNet/cdn-auto.git
cd cdn-auto
chmod +x install.sh
./install.sh

sudo ./scripts/data/automation/install.sh
sudo ./scripts/data/automation/configure.sh
./scripts/data/automation/status.sh

# optional
sudo ./scripts/data/automation/migrate_near_realtime.sh   # 15‑minute cadence
sudo ./scripts/database/install.sh                        # needs Docker oc4d_db
```

Full steps + troubleshooting: [Runbooks](docs/wiki/06-operations/runbooks.md) · [DEVELOPER-WIKI runbooks](docs/DEVELOPER-WIKI.md#17-runbooks).

## Use it

```bash
./main.sh
# after install: cdn-auto
```

| # | Menu | What it covers |
|---|------|----------------|
| 1 | Update | OS / Rachel / this tool |
| 2 | VPN | ZeroTier |
| 3 | Data | Collect, process, upload, automation |
| 4 | System | Network, Wi‑Fi, Pi config |
| 5 | Troubleshoot | Diagnostics |
| 6 | Database | OC4D Postgres backup / restore |
| 7 | Exit | |

## How it works (short)

```text
Harvester (offline OK)                     Dispatcher (needs uplink + window)
  logs → CSV → filter ─┐
  assessments (DB→API)─┴─► 00_UPLOAD_QUEUE/*/pending  ─►  S3
```

| Upload | Goes to |
|--------|---------|
| RACHEL / ModuleGaze CSVs | `S3_BUCKET` |
| Assessment results + marking schemes | `OC4D_BUCKET` (default `oc4d-raw-reports`) — ingested by cloud Lambda when keys match `{org}/Assessments/…` or `{org}/MarkingSchemes/…` |
| Postgres dumps | `/var/backups/oc4d/database` |

Sibling `oc4d` `csv-report-generator-triggered` ingests **RACHEL / ModuleGaze** (and Kolibri elsewhere) plus **Assessments / MarkingSchemes** on the watched bucket (usually `oc4d-raw-reports`). Kolibri is out of scope for cdn-auto. Keys need an org first segment. Details: [Upload and S3](docs/wiki/03-data-pipeline/upload-and-s3.md) · [wiki §14](docs/DEVELOPER-WIKI.md#14-cloud-ingest-verified-against-oc4d).

## More docs

| Path | Topic |
|------|--------|
| [scripts/data/README.md](scripts/data/README.md) | Pipeline overview |
| [scripts/data/collection/README.md](scripts/data/collection/README.md) | Log collection |
| [scripts/data/process/README.md](scripts/data/process/README.md) | Processors / usage CSV columns |
| [scripts/data/upload/README.md](scripts/data/upload/README.md) | Manual upload + OC4D |
| [scripts/database/README.md](scripts/database/README.md) | Backup / restore |
| [scripts/system/README.md](scripts/system/README.md) · [troubleshoot](scripts/troubleshoot/README.md) · [update](scripts/update/README.md) · [vpn](scripts/vpn/README.md) | Other menus |
| [docs/OC4D-ASSESSMENT-INTEGRATION-TEST-HANDOFF.md](docs/OC4D-ASSESSMENT-INTEGRATION-TEST-HANDOFF.md) | Older E2E notes — trust the wiki if they conflict |

## Quick checks (dev laptop)

```bash
python3 -m pip install -r requirements.txt
bash scripts/data/lib/test_queue_states.sh
python3 scripts/data/process/processors/test_assessment.py
python3 scripts/data/automation/test_time_window.py
```

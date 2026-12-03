# Architecture

## Core Sections (Required)

### 1) Architectural Style

- Primary style: **Edge pipeline with durable on-disk queue** (harvest/dispatch split) + interactive ops menus
- Why this classification: `runner.sh` separates offline-capable harvest from windowed S3 dispatch; queue FSM lives under `00_UPLOAD_QUEUE`; systemd timers drive both sides (`install.sh`)
- Primary constraints:
  1. Power-cycle / offline field devices must not lose work (disk queue)
  2. Web services on the Pi take CPU/IO precedence (`Nice=10`, idle IO class, memory gates)
  3. Stage isolation: RACHEL / ModuleGaze / OC4DAssessments never share filenames or sidecars

### 2) System Flow

```text
menus/systemd
  -> runner.sh harvest
      -> collect logs (fs copy)
      -> python processors -> summary.csv
      -> filter_time_based.py (schedule window)
      -> queue_one / queue_oc4d_one -> 00_UPLOAD_QUEUE/*/pending
  -> runner.sh dispatch
      -> upload_window_open + has_internet
      -> flush_all_queues -> AWS S3
      -> pending -> uploading -> completed
```

Steps (evidence-backed):

1. Entry via `runner.sh` mode `harvest|dispatch|all` (`runner.sh` L19–20, L489–504)
2. Harvest gates storage/memory, then RACHEL → ModuleGaze (full tier) → OC4D assessments (`run_harvest` L443–466)
3. Processors write under `00_DATA/00_PROCESSED/`; filters emit windowed CSVs (`filter_time_based.py`)
4. Enqueue uses `s3_helpers.sh` / `oc4d_assessment_helpers.sh` into per-stage `pending/`
5. Dispatch checks window + S3 reachability, then `flush_all_queues`
6. Optional parallel concern: `oc4d-db-backup.timer` dumps Postgres independently (`scripts/database/`)

### 3) Layer/Module Responsibilities

| Layer or module | Owns | Must not own | Evidence |
|-----------------|------|--------------|----------|
| Interactive menus | Operator UX routing | Queue FSM details | `main.sh`, `scripts/*/main.sh` |
| Automation runner | Orchestration, soft-fail per stream | Cloud ingest Lambda | `runner.sh` |
| Processors | Log/assessment → CSV artifacts | systemd install | `scripts/data/process/processors/` |
| Queue helpers | FSM, upload, dedup, windows | Assessment SQL shape | `s3_helpers.sh`, `oc4d_assessment_helpers.sh` |
| Time window | Schedule window math | S3 keys | `time_window.py`, `filter_time_based.py` |
| Database scripts | `pg_dump` / restore | Schema migrations | `scripts/database/` |
| Sibling `oc4d-server` | Prisma schema, app API, Postgres | [external] |
| Sibling `oc4d` | Cloud Lambda / dashboard ingest | [documented in wiki §14; not in this repo] |

### 4) Reused Patterns

| Pattern | Where found | Why it exists |
|---------|-------------|---------------|
| Harvest/dispatch split | `runner.sh`, dual systemd timers | Offline harvest; upload only when online/in window |
| On-disk queue FSM | `pending/uploading/completed/failed` | Survive crashes and power loss |
| Soft-fail per stream | `process_rachel_logs` returns 0 on errors; continues other stages | One bad log source must not block assessments |
| Flock mutual exclusion | Install wrappers around `.automation.lock` | Prevent concurrent queue mutation |
| DB-first + API fallback | `assessment.py` `fetch_assessment_payload` / `resolve_database_url` | Prefer local Postgres; fall back to `oc4d-server` HTTP |
| Sidecar metadata | `.cdnrun`, `.oc4dkey`, OC4D `.s3receipt` | Track processed folder / S3 key / result id / scheme version; receipt preserves OC4D dedup after verified cleanup |
| Idempotent upload state | `uploaded-state.json` after successful flush | Avoid re-uploading assessment result IDs |

### 5) Known Architectural Risks

- Lock path hardcoded to `/home/pi/cdn-auto/...` in install wrappers — nonstandard install paths break locking assumptions (`install.sh`)
- `assessment.py` is a large multi-responsibility module (~75KB) — high churn, harder review (`docs/codebase/.codebase-scan.txt`)
- Cloud ingest requires org-prefixed keys on the watched bucket; misconfigured `S3_SUBFOLDER`/bucket yields silent Lambda skips (see `docs/DEVELOPER-WIKI.md` §14, re-verified 2026-03-03 against sibling `oc4d`)
- Flask listed in `requirements.txt` but unused — dependency drift risk

### 6) Evidence

- `scripts/data/automation/runner.sh`
- `scripts/data/automation/install.sh`
- `scripts/data/lib/s3_helpers.sh`
- `scripts/data/process/processors/assessment.py`
- `docs/DEVELOPER-WIKI.md`

## Extended Sections (Optional)

### Failure-mode posture

| Failure | Behavior |
|---------|----------|
| Offline during dispatch | Leave `pending/`; marker `last_dispatch_offline` |
| Upload window closed | Skip flush; hint via `next_upload_window_hint` |
| Lock busy | Harvest waits up to 900s then skip; dispatch nonblocking skip |
| Low memory | Light harvest (assessments only) or skip; markers written |
| Oversized queue payload | Refuse enqueue (`CDN_AUTO_MAX_QUEUE_FILE_BYTES`, default 100MiB) |

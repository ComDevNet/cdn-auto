---
title: Contributor Guide
description: A progressive guide for engineers changing cdn-auto, the Bash and Python edge automation on Raspberry Pi. Follow one log line from disk to S3, learn the queue, run the tests, and make a first change.
outline: deep
---

# Contributor Guide

**Audience:** engineers comfortable with Bash and Python 3 who have not seen this repository. **Stack:** Bash orchestration, Python processors, systemd, AWS CLI. There is no web server, framework or database of its own in this repository.

**How to use this guide:** read Parts 1-3 first (30 minutes). Parts 4-8 are reference you can return to. Part 9 is a hands-on first change. The glossary is at the end.

> [!WARNING]
> cdn-auto targets Linux on a Raspberry Pi. Windows is **not** a production target. You can run the unit and bash tests on a laptop (Linux, macOS with GNU tools, WSL, Cygwin), nothing more.

---

## Part 1. What you are working on

Field servers (CDN / Rachel OS Pis) serve learning content offline. They write access logs and keep student assessment results in a local PostgreSQL. cdn-auto turns those into CSV files and ships them to S3 so the OC4D cloud can show usage and results. The hard parts are not the CSVs. They are **power cuts, no internet, a 2 GB machine with a small SD card, and nobody on site** ([README.md](https://github.com/ComDevNet/cdn-auto/blob/main/README.md), [DEVELOPER-WIKI.md](https://github.com/ComDevNet/cdn-auto/blob/main/docs/DEVELOPER-WIKI.md)).

Three data streams, called **stages**:

| Stage | Source | S3 destination (under the configured bucket and prefix) |
|-------|--------|-------------------------------------------------------|
| `RACHEL` | Web-server access logs for the selected server version | `RACHEL/<file>.csv` |
| `ModuleGaze` | Module session logs from `/var/log/modulegaze` | `ModuleGaze/<file>.csv` |
| `OC4DAssessments` | Assessment results from local Postgres (API as fallback) | `<org>/Assessments/...` and `<org>/MarkingSchemes/...` |

([s3_helpers.sh:62-90](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L62), [oc4d_assessment_helpers.sh:72-86](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L72))

## Part 2. The core idea: harvest, queue, dispatch

Collecting data and sending it are **separate jobs** connected by a queue of files on disk.

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#1e293b','primaryTextColor':'#e2e8f0','primaryBorderColor':'#475569','lineColor':'#94a3b8','secondaryColor':'#0f172a','tertiaryColor':'#111827','background':'#0b1020','edgeLabelBackground':'#0b1020'}}}%%
flowchart TB
  subgraph TIMERS["systemd timers"]
    TH["v5-log-harvester.timer<br/>boot+2min, then hourly"]
    TD["v5-log-dispatcher.timer<br/>boot+5min, then 60 s after each run"]
  end
  TH --> H["runner.sh harvest"]
  TD --> D["runner.sh dispatch"]
  H --> G1{"disk ok?<br/>memory tier?"}
  G1 -->|"full"| R["RACHEL + ModuleGaze<br/>collect, process, filter"]
  G1 -->|"light"| OA["assessments only"]
  G1 -->|"blocked"| X["marker, retry next tick"]
  R --> OA
  OA --> Q[("00_UPLOAD_QUEUE<br/>stage/{pending, uploading,<br/>completed, failed}")]
  D --> G2{"window open?<br/>online? RAM ok?"}
  G2 -->|"yes"| F["flush_all_queues"]
  G2 -->|"no"| W["wait for next tick"]
  Q --> F
  F --> S3[("S3")]
  style TIMERS fill:#0f172a,stroke:#334155,color:#e2e8f0
  style Q fill:#2a1a0b,stroke:#a16207,color:#fde68a
  style S3 fill:#052e1c,stroke:#16a34a,color:#bbf7d0
  style X fill:#3b1d1d,stroke:#dc2626,color:#fecaca
  style W fill:#1f2937,stroke:#6b7280,color:#e5e7eb
```

Why this shape: if the Pi is off or offline at upload time, data is **queued, not lost**; and a failed upload cannot corrupt collection. The two jobs share one `flock` so they never touch the queue at the same moment ([install.sh:76-111](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L76)). Both run through the same script with a mode argument:

```bash
# scripts/data/automation/runner.sh
RUN_MODE="${1:-${CDN_AUTO_MODE:-harvest}}"   # harvest | dispatch | all
```

([runner.sh:19-20,489-506](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L19))

## Part 3. Set up and run something (15 minutes)

You need Python 3.10+ and GNU bash. No AWS, Pi or OC4D needed.

```bash
git clone https://github.com/ComDevNet/cdn-auto.git
cd cdn-auto
python3 -m pip install -r requirements.txt

bash scripts/data/lib/test_queue_states.sh
bash scripts/data/lib/test_cleanup_routes.sh
bash scripts/data/lib/test_resilience.sh
python3 scripts/data/process/processors/test_assessment.py
python3 scripts/data/automation/test_time_window.py
```

You should see PASS lines and zero failures. Full list and coverage: [Testing guide](../07-testing/testing-guide.md). Installing on a real Pi is a different path: [Local setup](../01-getting-started/local-setup.md).

### Try the time-window code

The filtering logic is plain Python you can call directly:

```python
# run from scripts/data/automation/
from datetime import datetime
from time_window import compute_window

w = compute_window("near_realtime", now=datetime(2026, 9, 14, 14, 22, 30),
                   run_interval_seconds=900)
print(w.file_stamp, w.start, w.end)
# nr_20260914_1415_900s 2026-09-14 00:00:00 2026-09-14 14:22:30

d = compute_window("daily", now=datetime(2026, 9, 14, 14, 22, 30))
print(d.file_stamp, d.label)
# 13_09_2026 2026-09-13 (entire day)
```

(Output above was produced by running this snippet.) Notice that `daily` is **yesterday** and `near_realtime` is **midnight today to now** ([time_window.py:17-31,104-124](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/time_window.py#L17)).

### Try the queue

```bash
source scripts/data/lib/s3_helpers.sh
T=$(mktemp -d); Q=$T/q
prepare_queue_dirs "$Q"
printf 'Access Date,bytes\n2026-09-14,10\n' > $T/demo_nr_20260914_1000_900s_access_logs.csv
queue_one $T/demo_nr_20260914_1000_900s_access_logs.csv "$Q" RACHEL site_logs_2026_09_14
ls $Q/RACHEL/pending
# demo_nr_20260914_1000_900s_access_logs.csv
# demo_nr_20260914_1000_900s_access_logs.csv.cdnrun
```

The `.cdnrun` file is a **sidecar** naming the processed folder to clean up after upload. (This was run on a laptop; the exact log prefix on screen may differ by shell.)

## Part 4. Follow one log line from disk to S3

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#1e293b','primaryTextColor':'#e2e8f0','primaryBorderColor':'#475569','lineColor':'#94a3b8','secondaryColor':'#0f172a','tertiaryColor':'#111827','background':'#0b1020','edgeLabelBackground':'#0b1020'}}}%%
sequenceDiagram
  autonumber
  participant T as harvester timer
  participant R as runner.sh
  participant P as processor (python)
  participant F as filter_time_based.py
  participant Q as queue (pending)
  participant D as dispatcher tick
  participant S as S3
  T->>R: harvest
  R->>R: storage gate, memory tier
  R->>R: copy logs to 00_DATA/site_logs_DATE
  R->>P: python3 logv2.py site_logs_DATE
  P-->>R: 00_PROCESSED/site_logs_DATE/summary.csv
  R->>F: filter to schedule window
  F-->>R: export CSV name
  R->>Q: queue_one (copy, verify, sidecar)
  Note over R,Q: raw + processed folders cleaned
  T-->>D: later, every minute
  D->>D: window open? online? RAM ok?
  D->>Q: move pending to uploading
  D->>S: aws s3 cp
  D->>Q: move to completed
```

1. **Collect.** `process_rachel_logs` picks a source directory from `SERVER_VERSION` (for example `/var/log/oc4d` for v2/v6, `/var/log/apache2` for v1/v4, `/var/log/dhub` for v3) and copies matching logs into `00_DATA/<site>_logs_<date>`. Gzipped files are decompressed ([runner.sh:120-176](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L120)).
2. **Process.** A Python processor, chosen by server version, parses the lines and writes `summary.csv` into `00_DATA/00_PROCESSED/<run>/` ([runner.sh:178-205](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L178), [processors README](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/README.md)).
3. **Filter.** `filter_time_based.py` keeps only rows inside the schedule window computed by `time_window.py` and prints the export file name ([runner.sh:214-224](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L214)).
4. **Enqueue.** `queue_one` refuses oversized files, skips names already completed or uploading, copies atomically with a byte comparison, writes the `.cdnrun` sidecar, then cleans the workspace ([s3_helpers.sh:280-336](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L280)).
5. **Dispatch.** `run_dispatch` checks the upload window and connectivity, then calls `flush_all_queues` ([runner.sh:468-486](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L468)).
6. **Upload.** `flush_queue_dir` moves each file to `uploading/`, uploads it, then moves it to `completed/` or back to `pending/` ([s3_helpers.sh:383-429](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L383)).
7. **Clean up, later.** A separate timer deletes local files only after S3 proves a byte-identical copy ([verify_s3_cleanup.py](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/verify_s3_cleanup.py)).

The harvest body in full is short enough to read in one sitting:

```bash
# scripts/data/automation/runner.sh (run_harvest, abridged)
harvest_storage_ready "$DATA_DIR" "$QUEUE_DIR" || { write_queue_marker ... ; return 0; }
harvest_memory_tier                            || { write_queue_marker ... ; return 0; }
if [[ "$HARVEST_MEMORY_TIER" == full ]]; then
  process_rachel_logs
  [[ -n "$FINAL_CSV" ]] && queue_one "$FINAL_CSV" "$QUEUE_DIR" "RACHEL" "$NEW_FOLDER"
  process_modulegaze_logs
else
  write_queue_marker "$QUEUE_DIR" "last_harvest_light"   # assessments only
fi
process_oc4d_assessments
write_queue_marker "$QUEUE_DIR" "last_harvest_ok"
```

([runner.sh:443-466](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L443))

## Part 5. The queue state machine

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#1e293b','primaryTextColor':'#e2e8f0','primaryBorderColor':'#475569','lineColor':'#94a3b8','secondaryColor':'#0f172a','tertiaryColor':'#111827','background':'#0b1020','edgeLabelBackground':'#0b1020'}}}%%
stateDiagram-v2
  [*] --> pending: queue_one
  pending --> uploading: flush picks file
  uploading --> completed: upload ok
  uploading --> pending: upload failed (retry)
  uploading --> pending: crash recovery on next prepare_queue_dirs
  failed --> pending: legacy items recovered
  completed --> [*]: removed only by S3-verified cleanup
```

Rules worth memorizing:

- State is the **directory** a file sits in. Moves are renames. Sidecars travel with the file (`_queue_move_item`).
- Every run calls `prepare_queue_dirs`, which migrates legacy flat files, deletes orphan `.tmp` files, and returns `uploading/` and `failed/` items to `pending/` unless a same-named file already exists there or in `completed/` ([s3_helpers.sh:132-243](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L132)).
- A failed upload is never "failed": it goes back to `pending/` ([s3_helpers.sh:416-424](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L416)).
- `purge_completed_queue` is a deliberate no-op; deletion belongs to the verifier ([s3_helpers.sh:208-212](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L208)).
- Dedup is by **file name** for RACHEL and ModuleGaze, and by payload plus key plus version for OC4D ([oc4d_assessment_helpers.sh:222-253](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L222)).

Deep dive: [Queue protocol](../02-architecture/queue-protocol.md).

## Part 6. The assessment path (Python)

`assessment.py` is the largest processor (about 2,100 lines). In short:

1. **Source.** Prefer local Postgres: `OC4D_DATABASE_URL`, then URL files, then known `oc4d-server` env files, then `docker exec` into `oc4d_db`. Fall back to the OC4D HTTP API, which needs a password ([assessment.py:1363-1364](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L1363)).
2. **Identity.** Resolve each student and assessment to a cloud ID using cloud roster sources, S3 prefixes and optional CSV maps. Unmatched students go to `unassigned` ([assessment.py:451-484](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L451)).
3. **Artifacts.** Write a result CSV per student/assessment plus marking-scheme CSV and JSON, and a manifest listing queued, skipped and failed items.
4. **Enqueue.** The runner calls `queue_oc4d_one` per artifact, which writes a `.oc4dkey` sidecar (S3 key, optional result ID, optional scheme version) ([runner.sh:314-440](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L314)).
5. **Upload.** `flush_oc4d_queue` sends marking-scheme JSON before the CSV, then records the result ID in `uploaded-state.json` **only after** S3 success ([oc4d_assessment_helpers.sh:294-345](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L294)).

Tests that pin this: [test_assessment.py](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/test_assessment.py) (12 tests) and the marking-scheme section of `test_queue_states.sh`. Contract details: [Assessments](../03-data-pipeline/assessments.md).

## Part 7. Configuration

All device settings live in one generated file, `config/automation.conf`, written by `configure.sh` as `KEY="value"` lines and loaded by `source`. It is gitignored and `chmod 600` ([config/README.md:11-50](https://github.com/ComDevNet/cdn-auto/blob/main/config/README.md#L11), [configure.sh:437-474](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L437)).

| Group | Keys you will meet first |
|-------|--------------------------|
| Identity | `SERVER_VERSION`, `PYTHON_SCRIPT`, `DEVICE_LOCATION` |
| Destination | `S3_BUCKET`, `S3_SUBFOLDER`, `RACHEL_SUBFOLDER`, `OC4D_BUCKET`, `OC4D_PARENT_ORG` |
| Schedule | `SCHEDULE_TYPE`, `RUN_INTERVAL`, `HARVEST_INTERVAL`, `UPLOAD_WINDOW` |
| Assessments | `OC4D_ASSESSMENTS_ENABLED`, `OC4D_DATABASE_URL`, `OC4D_UPLOAD_MODE` |
| Safety tuning (environment) | `CDN_AUTO_HARVEST_FULL_MEM_KB`, `CDN_AUTO_BG_MEM_MIN_KB`, `CDN_AUTO_MIN_FREE_KB`, `CDN_AUTO_MAX_QUEUE_FILE_BYTES` |

Reference: [automation.conf](../04-configuration/automation-conf.md) and [Quick reference](../01-getting-started/quick-reference.md).

## Part 8. Safety rails you must not break

| Rail | Behavior | Where |
|------|----------|-------|
| Shared lock | Harvest waits up to 900 s; dispatch skips if busy | [install.sh:84-111](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L84) |
| Memory tiers | 256 MiB light (assessments only), 512 MiB full, 384 MiB background | [resilience_helpers.sh:20-52](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L20) |
| Disk gate | Pause under 5 GiB free or at 90% used; resume at 8 GiB and 85% | [resilience_helpers.sh:57-82](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L57) |
| Payload cap | Refuse a queue file over 100 MiB | [s3_helpers.sh:292-302](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L292) |
| Upload window | `always` or `HH:MM-HH:MM`; `FORCE_UPLOAD=1` bypasses | [s3_helpers.sh:338-381](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L338) |
| Verified cleanup | Delete locally only after cloud size and SHA-256 match | [verify_s3_cleanup.py:86-150](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/verify_s3_cleanup.py#L86) |
| Keep on failure | If the queue copy fails, processed data is kept | [test_cleanup_routes.sh:138-166](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_cleanup_routes.sh#L138) |

If your change touches any of these, add or update a test.

## Part 9. Your first change

Work through these in order. Each ends with a command that proves it.

**Exercise 1: break and fix a queue test.** In `test_queue_states.sh`, change the expected count at the "pending after first queue" assertion from `3` to `4` ([test_queue_states.sh:73](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_queue_states.sh#L73)), run it, and read the `FAIL:` line and exit code. Revert. You have now seen the harness.

**Exercise 2: add a Python assertion.** In `test_time_window.py`, add a check for the `yearly` schedule (read [time_window.py:74-84](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/time_window.py#L74) first to see what window it returns, then assert its `file_stamp` and `start`). Run `python3 scripts/data/automation/test_time_window.py`.

**Exercise 3: add a queue behavior test.** Write a new section in `test_queue_states.sh` that queues a file larger than a lowered `CDN_AUTO_MAX_QUEUE_FILE_BYTES` and asserts it is refused and not present in `pending/`. Model it on the fault-injection style in [test_cleanup_routes.sh:159-166](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_cleanup_routes.sh#L159).

**Exercise 4: trace a failure.** Read [Troubleshooting](../06-operations/troubleshooting.md), pick the log line `[queue] Skip ... (already completed)`, find it in `s3_helpers.sh`, and explain in two sentences why a re-export under the same file name is not re-uploaded.

When you make a real change:

1. Create a branch; keep changes small.
2. Run all seven suites ([Testing guide](../07-testing/testing-guide.md)).
3. If you changed behavior, update the matching wiki page and the DEVELOPER-WIKI.
4. Note user-visible changes in `CHANGELOG.md` under `[Unreleased]`.
5. Never add secrets, real bucket names or student data to code, tests or docs.

## Part 10. Conventions and gotchas

- **Bash style:** scripts use `set -euo pipefail`, a `log()` that prefixes timestamps, and bracketed tags such as `[queue]`, `[oc4d]`, `[memory]`. Reuse existing tags so [Troubleshooting](../06-operations/troubleshooting.md) stays accurate.
- **Line endings:** `.gitattributes` forces LF for `*.sh` and `*.py`. The runner also rewrites `\r` out of every script at start ([runner.sh:12-13](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L12)).
- **Fixed path:** the lock and verified cleanup assume `/home/pi/cdn-auto` ([install.sh:76](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L76), [verify_s3_cleanup.py:156](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/verify_s3_cleanup.py#L156)).
- **Config is executed:** values are `source`d. Do not echo untrusted input into it ([Security S-3](../08-security/security.md#finding-s-3-the-config-file-is-executed-inferred)).
- **Compiled files are tracked:** several `__pycache__/*.pyc` files are committed. Do not add more; set `PYTHONDONTWRITEBYTECODE=1`.
- **Docs drift:** the DEVELOPER-WIKI differs from the code in a few places; when they disagree, the code wins ([ADR-016](../09-decisions/adrs.md#adr-016-code-is-the-source-of-truth-where-docs-drift)).
- **Destructive tools default to dry-run.** Keep that.
- **No CI:** nothing runs your tests for you.
- **Dependencies:** only `user-agents` is imported by the processors; the Flask pins in `requirements.txt` appear unused.

## Part 11. Debugging cheat sheet

```bash
./scripts/data/automation/status.sh                       # one-screen health check
tail -n 200 /var/log/v5_log_processor/automation.log      # what ran
ls 00_DATA/00_UPLOAD_QUEUE/RACHEL/{pending,uploading,completed,failed}
sudo systemctl list-timers 'v5-log-*'
sudo systemctl start v5-log-harvester                     # run one harvest now
FORCE_UPLOAD=1 ./scripts/data/automation/flush_queue.sh   # upload now, ignoring the window
```

If a Pi is full or misbehaving, go to the [Runbooks](../06-operations/runbooks.md) rather than deleting files by hand.

## Key files

| File | Why it matters |
|------|----------------|
| [scripts/data/automation/runner.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh) | Orchestrates harvest and dispatch (modes) |
| [scripts/data/automation/install.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh) | Writes systemd units, wrappers, lock, logrotate |
| [scripts/data/automation/configure.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh) | Interactive config, S3 pickers, timer drop-ins |
| [scripts/data/automation/time_window.py](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/time_window.py) | Schedule windows and file stamps |
| [scripts/data/automation/filter_time_based.py](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/filter_time_based.py) | Applies the window to `summary.csv` |
| [scripts/data/automation/verify_s3_cleanup.py](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/verify_s3_cleanup.py) | S3-verified local deletion |
| [scripts/data/lib/s3_helpers.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh) | Queue state machine, upload window, flush |
| [scripts/data/lib/resilience_helpers.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh) | Memory and disk gates, background upload |
| [scripts/data/lib/oc4d_assessment_helpers.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh) | OC4D keys, sidecars, receipts, flush |
| [scripts/data/lib/cleanup_helpers.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/cleanup_helpers.sh) | Safe removal of raw and processed run folders |
| [scripts/data/process/processors/assessment.py](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py) | Assessment harvest, mapping, schemes |
| [scripts/data/process/processors/logv2.py](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/logv2.py) | OC4D (v2/v5) log processor; siblings `log.py`, `log-v6.py`, `dhub.py`, `castle.py`, `modulegaze.py` |
| [scripts/data/automation/repair_storage_blowup.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/repair_storage_blowup.sh) | Reclaims disk after the re-import bug |
| [scripts/data/automation/recover_services_after_repair.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/recover_services_after_repair.sh) | Restarts services, optional DB restore |
| [scripts/data/automation/backfill_s3_days.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/backfill_s3_days.sh) | Re-export days missing in S3 |
| [scripts/database/](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/README.md) | Postgres backup and restore |
| [main.sh](https://github.com/ComDevNet/cdn-auto/blob/main/main.sh) | Top menu (Update, VPN, Data, System, Troubleshoot, Database) |
| [config/README.md](https://github.com/ComDevNet/cdn-auto/blob/main/config/README.md) | Every config key |

## Glossary

| # | Term | Meaning |
|---|------|---------|
| 1 | **Edge device** | A Raspberry Pi in the field running the content server and cdn-auto |
| 2 | **CDN** | Community Development Network, the organization behind the tool (also "content delivery" in the wider project name) |
| 3 | **RACHEL** | The offline learning content system whose access logs form the `RACHEL` stage |
| 4 | **OC4D** | The learning platform. `oc4d-server` runs on the Pi; the OC4D cloud receives uploads |
| 5 | **ModuleGaze** | Per-module session logging service, read from `/var/log/modulegaze` |
| 6 | **Stage** | One of RACHEL, ModuleGaze, OC4DAssessments; each has its own queue folder |
| 7 | **Harvest** | Collect, process, filter and enqueue; never uploads |
| 8 | **Harvester** | The `v5-log-harvester` service and timer that runs harvest |
| 9 | **Dispatch** | Upload everything that is pending |
| 10 | **Dispatcher** | The `v5-log-dispatcher` service and timer that runs dispatch |
| 11 | **Runner** | `runner.sh`, the one script both services call, with a mode argument |
| 12 | **Queue** | Directory tree `00_DATA/00_UPLOAD_QUEUE/<stage>/<state>/` holding files awaiting upload |
| 13 | **pending** | Queue state: ready to upload |
| 14 | **uploading** | Queue state: an upload is in progress; recovered to pending after a crash |
| 15 | **completed** | Queue state: uploaded; kept locally until verified cleanup |
| 16 | **failed** | Legacy queue state; items are recovered to pending |
| 17 | **Sidecar** | A small file beside a queued payload carrying metadata |
| 18 | **`.cdnrun`** | Sidecar naming the processed run folder to clean after upload |
| 19 | **`.oc4dkey`** | Sidecar holding the S3 key, optional result ID and scheme version |
| 20 | **`.s3receipt`** | Sidecar proving a delivery: hash, key, version, bucket |
| 21 | **Marker** | A small status file such as `.last_harvest_ok` or `.harvest_storage_paused` |
| 22 | **flock** | The Linux file lock that stops harvest and dispatch overlapping |
| 23 | **Wrapper** | Generated script in `/usr/local/bin` that takes the lock then runs the runner |
| 24 | **Oneshot service** | A systemd service that runs once and exits, fired by a timer |
| 25 | **Timer drop-in** | An override file written by `configure.sh` to change timer intervals |
| 26 | **Schedule type** | `near_realtime`, `daily`, `hourly` (Castle only), `weekly`, `monthly`, `yearly`, `custom` |
| 27 | **Window** | The start and end times a filtered export covers, from `compute_window` |
| 28 | **File stamp** | The date text in an export's name, such as `13_09_2026` or `nr_20260914_1415_900s` |
| 29 | **Near-realtime** | A schedule that exports today from midnight to now, every 15, 30 or 60 minutes |
| 30 | **Upload window** | When the dispatcher may upload: `always` or `HH:MM-HH:MM` |
| 31 | **`FORCE_UPLOAD`** | Environment flag that bypasses the upload window |
| 32 | **Memory tier** | `none`, `light` or `full` harvest depending on available RAM |
| 33 | **Disk gate** | Pause of collection when free space is low, with hysteresis to resume |
| 34 | **Hysteresis** | Different pause and resume thresholds so the system does not flap |
| 35 | **Verified cleanup** | Timer job that deletes local files only after S3 proves an identical copy |
| 36 | **Audit JSONL** | Line-per-file record written by verified cleanup |
| 37 | **Processor** | A Python script that turns raw logs into `summary.csv` |
| 38 | **summary.csv** | The processor's merged output before time filtering |
| 39 | **Server version** | `v1`..`v6`, selects log paths and the processor |
| 40 | **Castle** | The Cape Coast Castle variant of the v5 logs (`PYTHON_SCRIPT=cape_coast_d`) |
| 41 | **DB-first** | Reading assessments from local Postgres before trying the HTTP API |
| 42 | **`oc4d_db`** | The Docker container name of the Pi's Postgres |
| 43 | **Marking scheme** | Answer key uploaded as CSV and subject JSON per assessment |
| 44 | **`unassigned`** | The student ID used when no cloud student can be matched |
| 45 | **`uploaded-state.json`** | Local record of assessment result IDs already delivered |
| 46 | **Storage blowup** | The pre-fix bug where exports re-imported themselves and grew without bound |
| 47 | **Repair** | `repair_storage_blowup.sh`, dry-run by default |
| 48 | **Recover services** | `recover_services_after_repair.sh`, restarts units and optionally restores the DB |
| 49 | **Backfill** | Re-exporting days missing from S3 |
| 50 | **ZeroTier** | The VPN used for remote access, installed by the root installer |

## Related Pages

- [Onboarding hub](./index.md)
- [Staff engineer guide](./staff-engineer-guide.md)
- [Overview](../01-getting-started/overview.md)
- [Local setup](../01-getting-started/local-setup.md)
- [Quick reference](../01-getting-started/quick-reference.md)
- [Testing guide](../07-testing/testing-guide.md)
- [Runbooks](../06-operations/runbooks.md)
- [Architecture decisions](../09-decisions/adrs.md)

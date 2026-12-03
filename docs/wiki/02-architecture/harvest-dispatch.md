---
title: "Harvest and Dispatch"
description: "Gate-by-gate walkthrough of runner.sh's harvest and dispatch modes: storage and memory gates, upload windows, connectivity checks, locking, timers and failure markers."
---

# Harvest and Dispatch

## Why the split exists

Field devices go offline for hours, run out of memory when other apps spike, and lose power without warning. The older design ran *collect → process → upload* as a single job, so a missing network (or a closed upload window) wasted the collection run. The current design runs **harvest** often and cheaply, and **dispatch** opportunistically; the queue in between is the contract ([scripts/data/automation/runner.sh:1](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L1), [scripts/data/automation/install.sh:34-35](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L34-L35)).

Both modes live in one script and are chosen by argument or environment:

```bash
RUN_MODE="${1:-${CDN_AUTO_MODE:-harvest}}"   # runner.sh:20
case "$RUN_MODE" in
  harvest)       run_harvest ;;
  dispatch)      run_dispatch ;;
  all|legacy)    run_harvest; run_dispatch ;;
  *)             exit 2 ;;
esac
```

([scripts/data/automation/runner.sh:20](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L20), [scripts/data/automation/runner.sh:489-505](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L489-L505))

## At a glance

| Aspect | Harvest | Dispatch | Source |
|--------|---------|----------|--------|
| Needs network | No | Yes (`has_internet`) | [scripts/data/automation/runner.sh:110-116](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L110-L116), [scripts/data/automation/runner.sh:475](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L475) |
| Gating | Disk (`harvest_storage_ready`) then memory tier (`harvest_memory_tier`) | Memory (`background_memory_ready`), upload window, connectivity | [scripts/data/automation/runner.sh:445-452](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L445-L452), [scripts/data/automation/runner.sh:470-480](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L470-L480) |
| Writes to queue | `pending/` only | `pending` → `uploading` → `completed` | [scripts/data/lib/s3_helpers.sh:280-335](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L280-L335), [scripts/data/lib/s3_helpers.sh:383-429](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L383-L429) |
| Success marker | `.last_harvest_ok` | `.last_upload_ok` (only when every stage succeeded) | [scripts/data/automation/runner.sh:464](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L464), [scripts/data/lib/s3_helpers.sh:454-456](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L454-L456) |
| Lock wait | `flock -w 900`, then skip with exit 0 | `flock -n`, skip immediately | [scripts/data/automation/install.sh:84-87](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L84-L87), [scripts/data/automation/install.sh:101-104](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L101-L104) |
| systemd memory cap | `MemoryHigh=512M`, `MemoryMax=768M` | `MemoryHigh=192M`, `MemoryMax=384M` | [scripts/data/automation/install.sh:181-182](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L181-L182), [scripts/data/automation/install.sh:225-226](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L225-L226) |

## Harvest

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#2d333b','primaryBorderColor':'#6d5dfc','primaryTextColor':'#e6edf3','lineColor':'#8b949e','secondaryColor':'#161b22','tertiaryColor':'#161b22','clusterBkg':'#161b22','clusterBorder':'#30363d','edgeLabelBackground':'#161b22'}}}%%
flowchart TD
  START(["runner.sh harvest"]) --> SG{"harvest_storage_ready<br>free at least 5 GiB and used under 90 percent?"}
  SG -->|"no"| SB["write .last_harvest_storage_blocked<br>return 0"]
  SG -->|"yes"| MG{"harvest_memory_tier"}
  MG -->|"none: under 256 MiB"| MB["write .last_harvest_memory_blocked<br>return 0"]
  MG -->|"full: 512 MiB or more"| RACH["process_rachel_logs"]
  MG -->|"light: 256 to 512 MiB"| LT["write .last_harvest_light<br>skip RACHEL and ModuleGaze"]
  RACH --> QR{"FINAL_CSV set?"}
  QR -->|"yes"| QO["queue_one RACHEL"]
  QR -->|"no"| MGZ
  QO --> MGZ["process_modulegaze_logs<br>queue_one ModuleGaze"]
  MGZ --> OC
  LT --> OC["process_oc4d_assessments<br>queue_oc4d_one per manifest entry"]
  OC --> OK["write .last_harvest_ok<br>log pending counts"]

  style SB fill:#2d333b,stroke:#6d5dfc,color:#e6edf3
  style MB fill:#2d333b,stroke:#6d5dfc,color:#e6edf3
```

<!-- Sources: scripts/data/automation/runner.sh:443-465, scripts/data/lib/resilience_helpers.sh:35-82 -->

### Gate 1: disk pressure

`harvest_storage_ready` runs `df -Pk` on `00_DATA` and blocks collection when free space is under `CDN_AUTO_MIN_FREE_KB` (default 5 242 880 KB, about 5 GiB) **or** usage is at least 90 % ([scripts/data/lib/resilience_helpers.sh:57-72](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L57-L72)). Once paused it writes `.harvest_storage_paused` and refuses to resume until free space reaches `CDN_AUTO_RESUME_FREE_KB` (default 8 388 608 KB, about 8 GiB) and usage is at most 85 %. This hysteresis prevents flapping ([scripts/data/lib/resilience_helpers.sh:73-81](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L73-L81)). If `df` cannot be parsed, the function **fails closed** and skips collection ([scripts/data/lib/resilience_helpers.sh:64-67](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L64-L67)).

### Gate 2: memory tier

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#2d333b','primaryBorderColor':'#6d5dfc','primaryTextColor':'#e6edf3','lineColor':'#8b949e','secondaryColor':'#161b22','tertiaryColor':'#161b22','noteBkgColor':'#161b22','noteTextColor':'#e6edf3','noteBorderColor':'#30363d'}}}%%
stateDiagram-v2
  [*] --> ReadMem
  ReadMem --> None: MemAvailable unreadable
  ReadMem --> Full: at least 524288 kB
  ReadMem --> Light: 262144 to 524287 kB
  ReadMem --> None: under 262144 kB
  Full --> [*]: RACHEL, ModuleGaze, OC4D assessments
  Light --> [*]: OC4D assessments only
  None --> [*]: deferred, data stays queued
  note right of Light
    Keeps small assessment
    pulls flowing on 2 GB Pis
  end note
```

<!-- Sources: scripts/data/lib/resilience_helpers.sh:7-10, scripts/data/lib/resilience_helpers.sh:35-55, scripts/data/automation/runner.sh:449-462 -->

| Tier | Threshold (`MemAvailable`) | Streams run | Source |
|------|---------------------------|-------------|--------|
| `full` | at least `CDN_AUTO_HARVEST_FULL_MEM_KB` = 524 288 kB (512 MiB) | RACHEL, ModuleGaze, OC4D | [scripts/data/lib/resilience_helpers.sh:8](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L8), [scripts/data/lib/resilience_helpers.sh:43-46](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L43-L46) |
| `light` | at least `CDN_AUTO_HARVEST_LIGHT_MEM_KB` = 262 144 kB (256 MiB) | OC4D only; writes `.last_harvest_light` | [scripts/data/lib/resilience_helpers.sh:7](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L7), [scripts/data/automation/runner.sh:460-462](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L460-L462) |
| `none` | below the light threshold, or unreadable | Nothing; `.last_harvest_memory_blocked` | [scripts/data/lib/resilience_helpers.sh:39-42](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L39-L42), [scripts/data/lib/resilience_helpers.sh:52-53](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L52-L53), [scripts/data/automation/runner.sh:449-452](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L449-L452) |

The tier is communicated through the global `HARVEST_MEMORY_TIER`, **not** stdout, so log lines emitted inside the function are not accidentally captured by command substitution ([scripts/data/lib/resilience_helpers.sh:33-34](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L33-L34)). All thresholds are overridable by environment variable ([scripts/data/lib/resilience_helpers.sh:3-10](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L3-L10)).

### Stream stages

| Stage | Function | What it does | Source |
|-------|----------|--------------|--------|
| RACHEL | `process_rachel_logs` | Copy logs from a `SERVER_VERSION`-specific directory, gunzip `*.gz` in place, run the matching processor, delete the raw run folder, require a non-empty `summary.csv`, time-window filter | [scripts/data/automation/runner.sh:120-240](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L120-L240) |
| ModuleGaze | `process_modulegaze_logs` | Skip if disabled or `/var/log/modulegaze` is absent; copy session logs; run `modulegaze.py`; filter with suffix `modulegaze_logs`; `queue_one` | [scripts/data/automation/runner.sh:242-312](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L242-L312) |
| OC4D assessments | `process_oc4d_assessments` | Run `assessment.py` with config exported as env; read newest `manifest.json`; queue subject JSON, scheme CSV, then result CSVs | [scripts/data/automation/runner.sh:314-441](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L314-L441) |

`SERVER_VERSION` → source directory and processor mapping (code-verified):

| `SERVER_VERSION` | Log directory | Processor | Source |
|------------------|---------------|-----------|--------|
| `v1`, `v4` | `/var/log/apache2` (`access.log*`) | `log.py` | [scripts/data/automation/runner.sh:131-138](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L131-L138), [scripts/data/automation/runner.sh:179-181](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L179-L181) |
| `v2`, `v5` | `/var/log/oc4d` | `logv2.py`, or `castle.py` when `PYTHON_SCRIPT=cape_coast_d` | [scripts/data/automation/runner.sh:139-149](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L139-L149), [scripts/data/automation/runner.sh:182-188](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L182-L188) |
| `v3`, `dhub`, `d-hub` | `/var/log/dhub` (`*.log`) | `dhub.py` | [scripts/data/automation/runner.sh:150-157](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L150-L157), [scripts/data/automation/runner.sh:189-191](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L189-L191) |
| `v6` | `/var/log/oc4d` | `log-v6.py` | [scripts/data/automation/runner.sh:158-165](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L158-L165), [scripts/data/automation/runner.sh:192-194](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L192-L194) |

Per-stage failures are deliberately soft. A missing log directory, a failed processor, or a failed time-window filter logs a `[rachel][warn]` or `[modulegaze][warn]` and `return 0`, so later stages still run ([scripts/data/automation/runner.sh:203-206](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L203-L206), [scripts/data/automation/runner.sh:217-222](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L217-L222)). The time-window logic itself is covered in [Collection and Processing](../03-data-pipeline/collection-and-processing.md).

When no rows match the window, the processed folder is cleaned immediately rather than queued ([scripts/data/automation/runner.sh:233-240](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L233-L240)).

## Dispatch

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#2d333b','primaryBorderColor':'#6d5dfc','primaryTextColor':'#e6edf3','lineColor':'#8b949e','secondaryColor':'#161b22','tertiaryColor':'#161b22','clusterBkg':'#161b22','clusterBorder':'#30363d','edgeLabelBackground':'#161b22'}}}%%
flowchart TD
  D0(["runner.sh dispatch"]) --> M{"background_memory_ready<br>at least 384 MiB?"}
  M -->|"no"| X0["log deferred<br>return 0"]
  M -->|"yes"| W{"upload_window_open?"}
  W -->|"no"| X1["log next_upload_window_hint<br>return 0"]
  W -->|"yes"| N{"has_internet<br>DNS and HTTPS to s3.amazonaws.com"}
  N -->|"no"| X2["write .last_dispatch_offline<br>return 0"]
  N -->|"yes"| A["write .last_dispatch_attempt"]
  A --> F{"flush_all_queues"}
  F -->|"all stages ok"| U["write .last_upload_ok"]
  F -->|"any failure"| E["write .last_dispatch_error<br>return 1"]

  style X0 fill:#2d333b,stroke:#6d5dfc,color:#e6edf3
  style X1 fill:#2d333b,stroke:#6d5dfc,color:#e6edf3
  style X2 fill:#2d333b,stroke:#6d5dfc,color:#e6edf3
  style E fill:#2d333b,stroke:#6d5dfc,color:#e6edf3
```

<!-- Sources: scripts/data/automation/runner.sh:468-487, scripts/data/automation/runner.sh:110-116, scripts/data/lib/s3_helpers.sh:431-458, scripts/data/lib/resilience_helpers.sh:23-33 -->

### Dispatch gates

| Gate | Behaviour | Source |
|------|-----------|--------|
| Background memory | Needs `CDN_AUTO_BG_MEM_MIN_KB` = 393 216 kB (384 MiB) of `MemAvailable`; unreadable value counts as not ready | [scripts/data/lib/resilience_helpers.sh:10](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L10), [scripts/data/lib/resilience_helpers.sh:23-31](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L23-L31) |
| Upload window | `always`, or `HH:MM-HH:MM` in local time; overnight ranges work; an invalid string logs a warning and is treated as `always`; equal start/end means always open | [scripts/data/lib/s3_helpers.sh:338-367](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L338-L367) |
| Force override | `FORCE_UPLOAD=1` returns open immediately; `flush_queue.sh` exports it | [scripts/data/lib/s3_helpers.sh:342](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L342), [scripts/data/automation/flush_queue.sh:40](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/flush_queue.sh#L40) |
| Connectivity | `getent hosts s3.amazonaws.com` (5 s timeout), plus `curl -Is https://s3.amazonaws.com` when curl exists | [scripts/data/automation/runner.sh:110-116](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L110-L116) |

`flush_all_queues` **re-checks the window** a second time ([scripts/data/lib/s3_helpers.sh:439-442](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L439-L442)). That makes the function safe for the other callers (`flush_queue.sh`, manual menus) that do not go through `run_dispatch`.

The default window depends on schedule: empty `UPLOAD_WINDOW` becomes `always` for `near_realtime`/`rolling`, `00:00-01:00` for `daily`, and `always` otherwise ([scripts/data/automation/runner.sh:58-67](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L58-L67)).

### Flush order and upload mechanics

1. `prepare_queue_dirs` and `purge_completed_queue` (the latter is a no-op) ([scripts/data/lib/s3_helpers.sh:436-437](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L436-L437)).
2. `RACHEL/pending`, then `ModuleGaze/pending`, via `flush_queue_dir` ([scripts/data/lib/s3_helpers.sh:444-445](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L444-L445)).
3. `flush_oc4d_queue` (JSON before CSV) ([scripts/data/lib/s3_helpers.sh:451](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L451), [scripts/data/lib/oc4d_assessment_helpers.sh:309](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L309)).
4. `.last_upload_ok` only if `failed == 0` ([scripts/data/lib/s3_helpers.sh:454-456](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L454-L456)).

Every individual S3 copy goes through `background_aws_upload`: a `timeout` of `120 s + bytes/512 KiB` (override: `CDN_AUTO_UPLOAD_TIMEOUT_SECONDS`), `AWS_MAX_ATTEMPTS=3`, standard retry mode, and explicit CLI connect/read timeouts, using the bucket's detected region ([scripts/data/lib/resilience_helpers.sh:84-92](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L84-L92), [scripts/data/lib/s3_helpers.sh:24-52](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L24-L52)). `install-safeguards.sh` additionally caps the AWS profile at `s3.max_bandwidth 1MB/s` and `max_concurrent_requests 2` ([scripts/data/automation/install-safeguards.sh:14-15](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install-safeguards.sh#L14-L15)).

Destination keys for RACHEL and ModuleGaze are built by `upload_one`: `{S3_BUCKET}/{S3_SUBFOLDER}/{stage}[/{subfolder}]/{basename}`. A `RACHEL_SUBFOLDER` is honoured for RACHEL and a `MODULEGAZE_SUBFOLDER` for ModuleGaze ([scripts/data/lib/s3_helpers.sh:62-77](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L62-L77)). `MODULEGAZE_SUBFOLDER` is read here but not set in the runner's defaults; [Unverified] whether `configure.sh` ever writes it.

## Concurrency and scheduling

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#2d333b','primaryBorderColor':'#6d5dfc','primaryTextColor':'#e6edf3','lineColor':'#8b949e','actorBkg':'#2d333b','actorBorder':'#6d5dfc','actorTextColor':'#e6edf3','signalColor':'#8b949e','signalTextColor':'#e6edf3','noteBkgColor':'#161b22','noteBorderColor':'#30363d','noteTextColor':'#e6edf3','sequenceNumberColor':'#e6edf3','labelBoxBkgColor':'#2d333b','labelTextColor':'#e6edf3','loopTextColor':'#e6edf3'}}}%%
sequenceDiagram
  autonumber
  participant H as Harvester wrapper
  participant L as .automation.lock
  participant D as Dispatcher wrapper
  participant C as verify_s3_cleanup.py

  H->>L: flock -w 900
  L-->>H: acquired
  Note over H: runner.sh harvest runs
  D->>L: flock -n
  L-->>D: busy
  D->>D: log skipped, exit 0
  C->>L: flock LOCK_EX or LOCK_NB
  L-->>C: busy
  C->>C: return retained_queue_busy
  H->>L: release on exit
  D->>L: next fire 60s later, flock -n
  L-->>D: acquired
  Note over D: runner.sh dispatch runs
```

<!-- Sources: scripts/data/automation/install.sh:76-111, scripts/data/automation/verify_s3_cleanup.py:117-125, scripts/data/automation/install.sh:241-243 -->

| Participant | Lock call | On contention | Source |
|-------------|-----------|---------------|--------|
| Harvester wrapper | `exec 9>"$LOCK_FILE"; flock -w 900 9` | Logs "skipped (queue lock busy)" and `exit 0` | [scripts/data/automation/install.sh:81-87](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L81-L87) |
| Dispatcher wrapper | `flock -n 9` | Logs skip and `exit 0` | [scripts/data/automation/install.sh:99-104](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L99-L104) |
| Legacy `all` wrapper | `flock -w 900 9` | Logs skip and `exit 0` | [scripts/data/automation/install.sh:118-124](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L118-L124) |
| Verified cleanup | Python `fcntl.flock(LOCK_EX \| LOCK_NB)` per deletion | Returns `retained_queue_busy`; item kept | [scripts/data/automation/verify_s3_cleanup.py:119-125](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/verify_s3_cleanup.py#L119-L125) |

The lock path is hardcoded to `/home/pi/cdn-auto/00_DATA/00_UPLOAD_QUEUE/.automation.lock` in the installer and to `/home/pi/cdn-auto/00_DATA` in the cleanup script, not derived from `$PROJECT_ROOT` ([scripts/data/automation/install.sh:76](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L76), [scripts/data/automation/verify_s3_cleanup.py:156](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/verify_s3_cleanup.py#L156)). A checkout anywhere else would lock a different file than the one the queue lives in. This is a code fact; its operational impact on non-standard layouts is [Unverified].

### Timers

| Unit | Installed schedule | Rewritten by `configure.sh` | Source |
|------|--------------------|-----------------------------|--------|
| `v5-log-harvester.timer` | `OnBootSec=2min`, `OnUnitActiveSec=1h` | `OnUnitActiveSec=${HARVEST_INTERVAL}` | [scripts/data/automation/install.sh:198-199](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L198-L199), [scripts/data/automation/configure.sh:538-547](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L538-L547) |
| `v5-log-dispatcher.timer` | `OnBootSec=5min`, `OnUnitInactiveSec=60s` | `OnBootSec=240` (120 + 120 stagger), `OnUnitInactiveSec=60s` | [scripts/data/automation/install.sh:242-243](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L242-L243), [scripts/data/automation/configure.sh:555-576](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L555-L576) |
| near-realtime migration | Both timers `OnUnitActiveSec=900`; dispatcher `OnBootSec=240` | n/a | [scripts/data/automation/migrate_near_realtime.sh:31-37](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/migrate_near_realtime.sh#L31-L37) |
| `cdn-auto-s3-verified-cleanup.timer` | `OnBootSec=3min`, `OnUnitInactiveSec=6h` | n/a | [scripts/data/automation/install-safeguards.sh:40-48](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install-safeguards.sh#L40-L48) |

Because the dispatcher fires every 60 s after finishing, "window closed" and "offline" are cheap no-ops that simply wait for the next tick; there is no separate retry logic ([scripts/data/automation/runner.sh:471-479](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L471-L479)).

## Markers written by each mode

| Marker (in `00_UPLOAD_QUEUE/`) | Written when | Source |
|--------------------------------|--------------|--------|
| `.last_harvest_ok` | End of a completed harvest (full or light) | [scripts/data/automation/runner.sh:464](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L464) |
| `.last_harvest_light` | Light memory tier chosen | [scripts/data/automation/runner.sh:461](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L461) |
| `.last_harvest_storage_blocked` | Disk gate refused | [scripts/data/automation/runner.sh:446](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L446) |
| `.last_harvest_memory_blocked` | Memory gate refused | [scripts/data/automation/runner.sh:450](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L450) |
| `.last_dispatch_offline` | `has_internet` failed | [scripts/data/automation/runner.sh:476](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L476) |
| `.last_dispatch_attempt` | Just before `flush_all_queues` | [scripts/data/automation/runner.sh:481](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L481) |
| `.last_dispatch_error` | `flush_all_queues` returned non-zero | [scripts/data/automation/runner.sh:483](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L483) |
| `.last_upload_ok` | Flush finished with zero stage failures | [scripts/data/lib/s3_helpers.sh:454-456](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L454-L456) |

Markers are written atomically (`printf` to `*.tmp.$$` then `mv -f`) ([scripts/data/lib/s3_helpers.sh:111-120](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L111-L120)). `status.sh` reads the harvest, upload, memory-blocked, light and dispatch markers ([scripts/data/automation/status.sh:164-176](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/status.sh#L164-L176)).

## Exit semantics

- A gated harvest (`storage` or `memory`) returns 0 after writing its marker, so systemd sees success ([scripts/data/automation/runner.sh:445-452](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L445-L452)).
- `run_dispatch` returns 1 when a flush leaves items pending, and the dispatcher wrapper propagates that as its exit status ([scripts/data/automation/runner.sh:482-486](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L482-L486), [scripts/data/automation/install.sh:107-110](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L107-L110)).
- [Inference] Because the script runs with `set -euo pipefail` ([scripts/data/automation/runner.sh:3](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L3)), a non-zero `run_dispatch` ends the script before the closing `[done]` log line. Not exercised by a test in this repository.
- An unknown mode exits with code 2 ([scripts/data/automation/runner.sh:500-503](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L500-L503)).

## References

- [scripts/data/automation/runner.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh)
- [scripts/data/lib/resilience_helpers.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh)
- [scripts/data/lib/s3_helpers.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh)
- [scripts/data/lib/oc4d_assessment_helpers.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh)
- [scripts/data/automation/install.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh)
- [scripts/data/automation/configure.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh)
- [scripts/data/automation/flush_queue.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/flush_queue.sh)
- [scripts/data/automation/verify_s3_cleanup.py](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/verify_s3_cleanup.py)
- [docs/DEVELOPER-WIKI.md §4 and §9](https://github.com/ComDevNet/cdn-auto/blob/main/docs/DEVELOPER-WIKI.md#L225-L281)

## Related Pages

| Page | Relationship |
|------|-------------|
| [System Overview](system-overview.md) | Where harvest and dispatch sit in the whole system |
| [Queue Protocol](queue-protocol.md) | The state machine harvest writes into and dispatch drains |
| [Repository Structure](repository-structure.md) | Where `runner.sh` and the lib helpers live |
| [Collection and Processing](../03-data-pipeline/collection-and-processing.md) | Processor outputs and time-window semantics used by harvest |
| [OC4D Assessments](../03-data-pipeline/assessments.md) | What `assessment.py` produces before queueing |
| [Systemd and Scheduling](../06-operations/systemd-and-scheduling.md) | Installed units, drop-ins, and resource limits |
| [Upload and S3](../03-data-pipeline/upload-and-s3.md) | Destination keys and the manual flush path |
| [Configuration Reference](../04-configuration/automation-conf.md) | `SCHEDULE_TYPE`, `UPLOAD_WINDOW`, `HARVEST_INTERVAL` |
| [Operations Runbooks](../06-operations/runbooks.md) | Procedures for forcing a flush or recovering services |
| [Troubleshooting](../06-operations/troubleshooting.md) | Using markers and logs to diagnose a stuck pipeline |
| [Contributor Guide](../onboarding/contributor-guide.md) | How to run the smoke tests locally |

---
title: Systemd and Scheduling
description: The timers, services, wrappers, locks, resource limits, and window logic that drive cdn-auto harvest and dispatch on a Pi.
outline: deep
---

# Systemd and Scheduling

cdn-auto runs as **systemd oneshot services fired by timers**, not as a long-running daemon. Four independent timer/service pairs exist: harvest, dispatch, verified cleanup, and database backup. They are coordinated by a shared `flock` file and by gates inside `runner.sh`.

## Units at a glance

| Unit | Installed by | User | Fires | Runs |
|------|--------------|------|-------|------|
| `v5-log-harvester.timer` → `.service` | `scripts/data/automation/install.sh` | `pi` | Boot +2 min, then every `HARVEST_INTERVAL` after the last start | `/usr/local/bin/run_v5_log_harvester.sh` → `runner.sh harvest` |
| `v5-log-dispatcher.timer` → `.service` | same | `pi` | Boot +5 min (drop-in: +240 s), then 60 s after each run finishes | `/usr/local/bin/run_v5_log_dispatcher.sh` → `runner.sh dispatch` |
| `cdn-auto-s3-verified-cleanup.timer` → `.service` | `install-safeguards.sh` (called by install) | `pi` | Boot +3 min, then 6 h after each run finishes | `background-cleanup.sh` → `verify_s3_cleanup.py` |
| `oc4d-db-backup.timer` → `.service` | `scripts/database/install.sh` | root (default) | Boot +15 min, then every 6 h | `/usr/local/bin/run_oc4d_db_backup.sh` → `backup.sh` |
| `v5-log-processor.timer` (legacy) | n/a | n/a | Removed by install, disabled by migrate | Combined wrapper kept for manual use |

Sources: [install.sh:166-249](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L166), [install-safeguards.sh:17-50](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install-safeguards.sh#L17), [scripts/database/install.sh:32-72](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/install.sh#L32), [install.sh:60-70](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L60), [migrate_near_realtime.sh:41-42](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/migrate_near_realtime.sh#L41).

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#1e293b','primaryTextColor':'#e2e8f0','primaryBorderColor':'#475569','lineColor':'#94a3b8','secondaryColor':'#0f172a','tertiaryColor':'#111827','background':'#0b1020','actorBkg':'#1e293b','actorBorder':'#64748b','actorTextColor':'#e2e8f0','signalColor':'#94a3b8','signalTextColor':'#e2e8f0','noteBkgColor':'#3b2f0b','noteTextColor':'#fde68a','noteBorderColor':'#a16207'}}}%%
sequenceDiagram
  autonumber
  participant HT as harvester.timer
  participant DT as dispatcher.timer
  participant L as .automation.lock
  participant R as runner.sh
  participant Q as 00_UPLOAD_QUEUE
  participant S3 as AWS S3
  HT->>L: flock -w 900 (wait up to 15 min)
  L-->>HT: acquired
  HT->>R: harvest
  R->>Q: write pending/ files
  DT->>L: flock -n (non-blocking)
  L-->>DT: busy
  Note over DT: skip, exit 0, retry 60s later
  R-->>L: release
  DT->>L: flock -n
  L-->>DT: acquired
  DT->>R: dispatch (gates: memory, window, online)
  R->>S3: aws s3 cp pending files
  R->>Q: move to completed/
```

## Wrappers and the shared lock

`install.sh` generates three wrappers. Each opens `/home/pi/cdn-auto/00_DATA/00_UPLOAD_QUEUE/.automation.lock` on fd 9 and takes `flock`:

| Wrapper | Lock call | On contention |
|---------|-----------|---------------|
| `run_v5_log_harvester.sh` | `flock -w 900` | Wait up to 15 min, then log "skipped" and exit 0 ([install.sh:78-93](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L78)) |
| `run_v5_log_dispatcher.sh` | `flock -n` | Skip immediately, exit 0; the 60 s timer retries ([install.sh:95-111](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L95)) |
| `run_v5_log_processor.sh` (legacy, runs `all`) | `flock -w 900` | Wait, then skip ([install.sh:114-129](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L114)) |

The verified-cleanup verifier takes the same lock non-blocking only for the moment of deleting a file ([verify_s3_cleanup.py:118-125](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/verify_s3_cleanup.py#L118)).

Every wrapper also runs `sed -i 's/\r$//'` over `scripts/**/*.sh` before executing, so Windows-edited files do not break Bash ([install.sh:89](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L89)). Output is appended to `/var/log/v5_log_processor/automation.log`.

::: warning Two wrapper generators
`update_service_logging.sh` can regenerate the wrappers with a *different* shape (tee to file and journal, `flock -w 900` for the dispatcher too) and restarts both timers ([update_service_logging.sh:25,46-48](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/update_service_logging.sh#L25)). No menu calls it. Re-running `install.sh` restores the `install.sh` shape.
:::

::: warning Hard-coded path
Both the lock path and the cleanup verifier root are `/home/pi/cdn-auto/...` and ignore `$PROJECT_ROOT` ([install.sh:76](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L76), [verify_s3_cleanup.py:156](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/verify_s3_cleanup.py#L156)). Install the repo at that path.
:::

## Service resource limits

Harvest and dispatch are deliberately low priority so the OC4D web server wins on a 2 GB Pi.

| Setting | Harvester | Dispatcher | Cleanup |
|---------|-----------|------------|---------|
| `Nice` | 10 | 10 | 15 |
| `IOSchedulingClass` | idle | idle | idle |
| `CPUWeight` / `IOWeight` | 10 / 10 | 10 / 10 | 10 / 10 |
| `CPUQuota` | 50% | 50% | 20% |
| `MemoryHigh` / `MemoryMax` | 512M / 768M | 192M / 384M | n/a / 256M |
| `OOMScoreAdjust` | 500 | 500 | 500 |
| `OOMPolicy` | kill | kill | n/a |
| `TimeoutStartSec` | infinity | infinity | infinity |

Sources: [install.sh:171-186](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L171), [install.sh:215-230](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L215), [install-safeguards.sh:22-38](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install-safeguards.sh#L22).

`install-safeguards.sh` also persists an AWS CLI background limit for the configured profile: `s3.max_bandwidth 1MB/s` and `s3.max_concurrent_requests 2`, after backing up `~/.aws/config` ([install-safeguards.sh:10-16](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install-safeguards.sh#L10)).

## Timer drop-ins written by `configure.sh`

Configure owns the cadence. After saving `automation.conf` it writes drop-ins and restarts both timers:

| Timer | Drop-in directives | Effect |
|-------|--------------------|--------|
| Harvester | clear `OnCalendar`, clear then set `OnUnitActiveSec=${HARVEST_INTERVAL}`, `Persistent=true` | Harvest every N seconds ([configure.sh:538-550](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L538)) |
| Dispatcher | clear `OnCalendar`/`OnUnitActiveSec`/`OnBootSec`/`OnUnitInactiveSec`; `OnBootSec=240`, `OnUnitInactiveSec=60s`, `AccuracySec=5s`, `Persistent=true` | Start ~2 min after the harvester; retry every 60 s after each run ([configure.sh:556-581](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L556)) |

The 240 s boot value is `120 + 120` stagger ([configure.sh:561-562](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L561)). Hand-editing the drop-ins is discouraged; the configure menu is the supported path ([config/README.md](https://github.com/ComDevNet/cdn-auto/blob/main/config/README.md)).

`migrate_near_realtime.sh` writes equivalent drop-ins non-interactively with a fixed 900 s harvest interval ([migrate_near_realtime.sh:31-37](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/migrate_near_realtime.sh#L31)).

## What happens inside one dispatch tick

The timer fires every minute or so, but most ticks do nothing. `run_dispatch` applies four gates in order:

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#1e293b','primaryTextColor':'#e2e8f0','primaryBorderColor':'#475569','lineColor':'#94a3b8','secondaryColor':'#0f172a','tertiaryColor':'#111827','background':'#0b1020','edgeLabelBackground':'#0b1020'}}}%%
flowchart TD
  T["dispatcher tick"] --> G0{"flock -n<br/>acquired?"}
  G0 -->|no| X0["exit 0 (skipped)"]
  G0 -->|yes| G1{"MemAvailable<br/>>= 384 MiB?"}
  G1 -->|no| X1["defer; data stays queued"]
  G1 -->|yes| G2{"upload window<br/>open?"}
  G2 -->|no| X2["log next window; exit 0"]
  G2 -->|yes| G3{"DNS + HTTPS to<br/>s3.amazonaws.com?"}
  G3 -->|no| X3["marker last_dispatch_offline"]
  G3 -->|yes| F["marker last_dispatch_attempt<br/>flush_all_queues"]
  F -->|all ok| OK["marker last_upload_ok"]
  F -->|any failure| ERR["marker last_dispatch_error<br/>exit 1; items stay pending"]
  style X0 fill:#1f2937,stroke:#6b7280,color:#e5e7eb
  style X1 fill:#3b2f0b,stroke:#a16207,color:#fde68a
  style X2 fill:#1f2937,stroke:#6b7280,color:#e5e7eb
  style X3 fill:#3b1d1d,stroke:#dc2626,color:#fecaca
  style OK fill:#14532d,stroke:#4ade80,color:#dcfce7
  style ERR fill:#3b1d1d,stroke:#dc2626,color:#fecaca
```

Sources: [runner.sh:468-487](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L468), [runner.sh:110-116](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L110), [resilience_helpers.sh:23-31](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L23), [s3_helpers.sh:431-458](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L431).

`flush_all_queues` order is RACHEL, then ModuleGaze, then OC4D (JSON before CSV so subject metadata arrives before the marking-scheme CSV) ([s3_helpers.sh:444-452](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L444), [oc4d_assessment_helpers.sh:305-309](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L305)).

Each upload attempt is bounded: `timeout` of `120 s + bytes/512 KiB`, AWS CLI connect timeout 10 s, read timeout 30 s, `AWS_MAX_ATTEMPTS=3`, no progress output ([resilience_helpers.sh:84-93](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L84)).

## What happens inside one harvest tick

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#1e293b','primaryTextColor':'#e2e8f0','primaryBorderColor':'#475569','lineColor':'#94a3b8','secondaryColor':'#0f172a','tertiaryColor':'#111827','background':'#0b1020','edgeLabelBackground':'#0b1020'}}}%%
flowchart TD
  H["harvester tick"] --> S{"disk gate<br/>free >= 5 GiB<br/>and used < 90%?"}
  S -->|no| P["marker harvest_storage_paused<br/>sources + queue preserved"]
  S -->|yes| M{"MemAvailable tier"}
  M -->|"< 256 MiB"| D["marker harvest_memory_blocked<br/>defer all"]
  M -->|"256-512 MiB"| LI["light: assessments only<br/>marker last_harvest_light"]
  M -->|">= 512 MiB"| FU["full: RACHEL + ModuleGaze + assessments"]
  LI --> A["process_oc4d_assessments"]
  FU --> A
  A --> OKH["marker last_harvest_ok"]
  style P fill:#3b1d1d,stroke:#dc2626,color:#fecaca
  style D fill:#3b2f0b,stroke:#a16207,color:#fde68a
  style LI fill:#1e3a5f,stroke:#60a5fa,color:#e2e8f0
  style FU fill:#14532d,stroke:#4ade80,color:#dcfce7
  style OKH fill:#14532d,stroke:#4ade80,color:#dcfce7
```

Sources: [runner.sh:443-466](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L443), [resilience_helpers.sh:35-82](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L35).

The disk gate has hysteresis: once paused it only resumes at ≥ 8 GiB free **and** ≤ 85% used, which prevents flapping ([resilience_helpers.sh:73-80](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L73)). Run order in a full harvest is RACHEL, ModuleGaze, OC4D, and each stage is soft-fail ([runner.sh:453-464](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L453)).

The comments in the resilience helpers record the motivation: a previous fixed 768 MiB gate "blocked all afternoon on 2GB devices with oc4d + other Next apps" ([resilience_helpers.sh:3-6](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L3)).

## Schedule types and filter windows

`SCHEDULE_TYPE` decides **which slice of processed rows** each harvest exports; it does not by itself control timer cadence (that is `HARVEST_INTERVAL`).

| `SCHEDULE_TYPE` | Window | Filename stamp |
|-----------------|--------|----------------|
| `hourly` (Castle only) | Prior completed clock hour | `HH_dd_mm_YYYY` |
| `daily` | **Yesterday** 00:00:00-23:59:59 | `dd_mm_YYYY` |
| `weekly` | Previous Mon-Sun week | `%W_%m_%Y` |
| `monthly` | Previous calendar month | `mm_YYYY` |
| `yearly` | Previous calendar year | `YYYY` |
| `custom` | Last completed `RUN_INTERVAL` seconds | `custom_{start}_{N}s` |
| `near_realtime` / `rolling` | **Today 00:00:00 → now** | `nr_{bucketStart}_{interval}s` |

Source: [time_window.py:24-127](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/time_window.py#L24).

Near-realtime deliberately re-exports the whole day so far on each run. The code comment explains why: ModuleGaze ingest "SETs day maps from each CSV", so a partial slice would erase earlier hours ([time_window.py:104-107](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/time_window.py#L104)). The file stamp still rotates every interval (minimum 60 s, else 900) so each bucket gets a distinct filename; the unit test pins this behavior ([test_time_window.py:25-42](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/test_time_window.py#L25)). The trade-off is that the CSV grows through the day.

## Upload window

`UPLOAD_WINDOW` gates only the dispatcher:

| Value | Behavior |
|-------|----------|
| `always` or empty | Always open |
| `HH:MM-HH:MM` | Local time; `start < end` is same-day, `start > end` wraps midnight (e.g. `22:00-06:00`); `start == end` is open |
| Invalid | Warn, treat as open |
| `FORCE_UPLOAD=1` | Always open (set by `flush_queue.sh`) |

Source: [s3_helpers.sh:336-367](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L336). If the conf value is empty, the runner derives `always` for near-realtime and other types, and `00:00-01:00` for `daily` ([runner.sh:57-67](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L57)). Near-realtime presets in configure force `always` ([configure.sh:364-366](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L364)).

## Verified cleanup timer

The cleanup job is the only thing that frees queue payloads. It is separate from upload on purpose: a successful upload alone does not delete local data.

1. `background-cleanup.sh` exits quietly if memory is below the background gate, loads `automation.conf`, then runs `verify_s3_cleanup.py` ([background-cleanup.sh:8-15](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/background-cleanup.sh#L8)).
2. For each candidate (queue files in `completed`, `pending`, `failed`, plus `00_PROCESSED/*/*_access_logs.csv`) it `head-object`s the S3 key, compares size, streams the cloud object at ≤ 256 KiB/s and hashes it, hashes the local file, and re-checks the file fingerprint ([verify_s3_cleanup.py:86-115](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/verify_s3_cleanup.py#L86)).
3. Only a `verified` result is passed to `remove_verified`, which takes the queue lock non-blocking and retains the file if the queue is busy, the path is a symlink or outside the root, the fingerprint changed, the file is in `uploading/`, or the sidecar key differs ([verify_s3_cleanup.py:118-152](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/verify_s3_cleanup.py#L118)).
4. Assessment files leave an `.s3receipt` (sha256, key, scheme version, bucket) so dedup survives deletion ([verify_s3_cleanup.py:134-142](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/verify_s3_cleanup.py#L134), [oc4d_assessment_helpers.sh:226-238](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L226)).
5. Every decision is appended and fsynced to `/home/pi/cdn-auto-backups/s3-verified-cleanup-<UTC>.jsonl` before deletion ([verify_s3_cleanup.py:156-158,206](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/verify_s3_cleanup.py#L156)).

## Logs and rotation

| Log | Rotation |
|-----|----------|
| `/var/log/v5_log_processor/automation.log` and `/home/pi/cdn-auto-backups/s3-cleanup-job.log` | Daily, `maxsize 25M`, 4 compressed rotations, `copytruncate` ([install.sh:148-160](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L148)) |
| `/var/log/oc4d-db-backup/backup.log` | No logrotate config in this repo |

Install truncates an `automation.log` over 50 MiB before enabling timers ([install.sh:140-147](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L140)). The system `logrotate` schedule must itself be enabled ([scripts/data/automation/README.md:33](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/README.md#L33)).

## Database backup timer

`oc4d-db-backup.service` requires `docker.service`; the timer uses `OnBootSec=15min`, `OnUnitActiveSec=6h`, `AccuracySec=5min`, `Persistent=true`. See [Database backup](./database-backup.md) ([scripts/database/install.sh:40-68](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/install.sh#L40)).

## Inspecting timers

```bash
systemctl list-timers 'v5-log-*' 'cdn-auto-*' 'oc4d-db-*'
systemctl cat v5-log-dispatcher.timer         # shows base unit + override.conf
systemctl status v5-log-harvester.service
sudo journalctl -u v5-log-dispatcher -n 100
./scripts/data/automation/status.sh           # last/next run, queue counts, markers
```

`status.sh` reads `LastTriggerUSec` and `NextElapseUSec*` from systemd ([status.sh:73-84](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/status.sh#L73)).

## Known inconsistencies

- `repair_storage_blowup.sh` defaults its cleanup timer name to `cdn-auto-s3-cleanup.timer`, but the installer creates `cdn-auto-s3-verified-cleanup.timer` ([repair_storage_blowup.sh:65](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/repair_storage_blowup.sh#L65) vs [install-safeguards.sh:40-50](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install-safeguards.sh#L40)). The stop command ignores failures (`|| true`), so the real cleanup timer may keep running during a repair unless you set `CDN_AUTO_CLEANUP_TIMER` or stop it yourself. Treat this as an observation from reading the scripts, not something tested on hardware.
- A comment above the configure drop-in code still says the dispatcher "checks hourly" ([configure.sh:527](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L527)); the code beneath uses 60 s.
- `docs/DEVELOPER-WIKI.md` §16.2 and §16.3 describe `OnCalendar=hourly` for the dispatcher ([DEVELOPER-WIKI.md:1068](https://github.com/ComDevNet/cdn-auto/blob/main/docs/DEVELOPER-WIKI.md#L1068)); the installer does not.

## Related Pages

- [Runbooks](./runbooks.md)
- [Troubleshooting](./troubleshooting.md)
- [Database backup](./database-backup.md)
- [Quick reference](../01-getting-started/quick-reference.md)
- [Harvest and dispatch architecture](../02-architecture/harvest-dispatch.md)
- [Queue protocol](../02-architecture/queue-protocol.md)
- [Architecture decisions](../09-decisions/adrs.md)

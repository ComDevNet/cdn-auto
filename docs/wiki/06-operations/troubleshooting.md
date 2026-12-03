---
title: Troubleshooting
description: Symptom-to-fix guide for cdn-auto harvest, dispatch, queue, OC4D assessment, S3, and database problems, keyed to the exact log lines the scripts emit.
outline: deep
---

# Troubleshooting

Start with the evidence the system already collects, then match the symptom.

```bash
./scripts/data/automation/status.sh                  # config, timers, queue counts, markers, DNS/HTTPS, AWS identity, journal
tail -n 200 /var/log/v5_log_processor/automation.log
sudo journalctl -u v5-log-harvester -u v5-log-dispatcher -n 100
```

`status.sh` reports per-stage `pending/uploading/completed/failed` counts, `Last harvest OK`, `Last upload OK`, `Last dispatch attempt/error`, the storage-pause and memory-block markers, and a live S3 DNS/HTTPS check ([status.sh:151-211](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/status.sh#L151)).

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#1e293b','primaryTextColor':'#e2e8f0','primaryBorderColor':'#475569','lineColor':'#94a3b8','secondaryColor':'#0f172a','tertiaryColor':'#111827','background':'#0b1020','edgeLabelBackground':'#0b1020'}}}%%
flowchart TD
  S["Data not in S3"] --> Q{"files in<br/>pending/ ?"}
  Q -->|no| H["Harvest problem"]
  H --> H1{"log has<br/>'[storage] Collection paused'<br/>or '[memory] ... deferred'?"}
  H1 -->|yes| HG["Gate: free disk / RAM"]
  H1 -->|no| H2{"'No new data' or<br/>'No entries matched'?"}
  H2 -->|yes| HW["Empty window or no logs"]
  H2 -->|no| HP["Processor/stage warning<br/>read [rachel][warn] lines"]
  Q -->|yes| D["Dispatch problem"]
  D --> D1{"status: window<br/>open?"}
  D1 -->|no| DW["UPLOAD_WINDOW closed"]
  D1 -->|yes| D2{"HTTPS to S3 OK?"}
  D2 -->|no| DO["Offline / DNS / proxy"]
  D2 -->|yes| D3{"'queue lock busy'<br/>or memory deferred?"}
  D3 -->|yes| DL["Lock / RAM gate"]
  D3 -->|no| DA["AWS creds, bucket, timeout:<br/>read '[error] Upload failed'"]
  style HG fill:#3b2f0b,stroke:#a16207,color:#fde68a
  style HW fill:#1f2937,stroke:#6b7280,color:#e5e7eb
  style HP fill:#3b1d1d,stroke:#dc2626,color:#fecaca
  style DW fill:#1f2937,stroke:#6b7280,color:#e5e7eb
  style DO fill:#3b1d1d,stroke:#dc2626,color:#fecaca
  style DL fill:#3b2f0b,stroke:#a16207,color:#fde68a
  style DA fill:#3b1d1d,stroke:#dc2626,color:#fecaca
```

## Scheduling and locks

| Symptom / log line | Cause | Fix |
|--------------------|-------|-----|
| `--- V5 Dispatcher skipped ... (queue lock busy) ---` | Dispatcher uses non-blocking `flock -n`; harvest or verified cleanup holds the lock | Normal and self-healing; the timer retries about 60 s later. If it persists, find the long holder: `systemctl status v5-log-harvester` ([install.sh:95-111](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L95)) |
| `--- V5 Harvester skipped ... (queue lock busy) ---` | Harvester waited 900 s for the lock and gave up | Look for a hung dispatcher or a manual run holding fd 9 ([install.sh:84-87](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L84)) |
| Lock or cleanup path wrong on a non-standard clone | `/home/pi/cdn-auto/...` is hard-coded in wrappers and the verifier | Install at `/home/pi/cdn-auto` ([install.sh:76](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L76), [verify_s3_cleanup.py:156](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/verify_s3_cleanup.py#L156)) |
| `status.sh` shows `Legacy: v5-log-processor.timer ... reinstall to migrate` | Old combined timer still present | Re-run `sudo .../install.sh` or `migrate_near_realtime.sh` ([status.sh:142-145](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/status.sh#L142)) |
| Timers show `<unknown>` next run | Unit not installed or inactive | Install; `systemctl enable --now v5-log-harvester.timer v5-log-dispatcher.timer` |
| `[error] Cannot read config: .../automation.conf` | File missing or unreadable (it is `chmod 600` owned by `pi`) | Run configure; the runner tries direct read then `sudo cat` ([runner.sh:22-43](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L22)) |

## Harvest produces nothing

| Symptom / log line | Cause | Fix |
|--------------------|-------|-----|
| `[storage] Collection paused: free=...KB, used=...%` | Free space under 5 GiB or used ≥ 90%; resumes only at ≥ 8 GiB free and ≤ 85% used | Free space; see [Runbook 5](./runbooks.md#_5-repair-a-storage-blowup). Marker `.harvest_storage_paused` ([resilience_helpers.sh:57-82](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L57)) |
| `[memory] Harvest deferred until at least 256MiB is available` | MemAvailable below the light floor | Free RAM or lower `CDN_AUTO_HARVEST_LIGHT_MEM_KB`; data stays queued ([resilience_helpers.sh:52](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L52)) |
| `[memory] Light harvest only ... Skipping RACHEL/ModuleGaze; running OC4D assessments` | 256-512 MiB available | Expected on a busy 2 GB Pi. RACHEL/ModuleGaze resume when ≥ 512 MiB ([resilience_helpers.sh:47-50](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L47)) |
| `[rachel][warn] /var/log/... not found. Skipping RACHEL.` | Wrong `SERVER_VERSION` for this server, or log dir absent | Re-run configure with the right version ([runner.sh:130-170](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L130)) |
| `[rachel][warn] RACHEL processor failed. Continuing...` | Processor crash, often a missing Python package for user `pi` | Run the processor by hand as `pi`; `pip install -r requirements.txt` for that user. The backfill script notes processors need packages installed for the service user, not root ([backfill_s3_days.sh:22-24](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/backfill_s3_days.sh#L22)) |
| `[info] No new data in summary.csv. Skipping RACHEL enqueue` | Nothing parsed from this pass | Check log dir contents and dates ([runner.sh:209-213](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L209)) |
| `[modulegaze] No entries matched the time period` | Filter window has no rows | See the window table in [Systemd and scheduling](./systemd-and-scheduling.md#schedule-types-and-filter-windows) ([runner.sh:304-308](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L304)) |
| `Daily data is one day behind` | `daily` exports **yesterday** | Use near-realtime if same-day visibility is needed ([time_window.py:35-44](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/time_window.py#L35)) |
| `[queue] Skip X for RACHEL (already completed)` | A same-named file is already `completed/` | Normal dedup; a re-export under the same stamp is not re-queued ([s3_helpers.sh:304-313](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L304)) |
| `[error] Refusing to queue X (N bytes > max ...). Dropping oversized export.` | Payload over 100 MiB (`CDN_AUTO_MAX_QUEUE_FILE_BYTES`); likely a processor bug | Treat as an incident; see [Runbook 5](./runbooks.md#_5-repair-a-storage-blowup) ([s3_helpers.sh:292-302](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L292)) |
| `[error] Could not copy X into the queue; keeping processed data.` | Copy failed or `cmp` mismatch (disk full, I/O error) | Free disk; processed folder is deliberately kept ([s3_helpers.sh:319-323](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L319)) |

## Pending files never upload

| Symptom / log line | Cause | Fix |
|--------------------|-------|-----|
| `[dispatch] closed; opens at HH:MM ...; not uploading.` | `UPLOAD_WINDOW` closed (daily default `00:00-01:00`) | Wait, widen the window in configure, or `flush_queue.sh` ([runner.sh:471-474](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L471), [s3_helpers.sh:369-381](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L369)) |
| `[dispatch] Offline; leaving pending items queued for automatic retry.` | DNS or HTTPS to `s3.amazonaws.com` failed within 5 s each | Fix uplink; the dispatcher retries on its own. Marker `.last_dispatch_offline` ([runner.sh:110-116,475-479](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L110)) |
| `[memory] Background work deferred until at least 384MiB is available` | Dispatch and verified cleanup need more headroom than light harvest | Free RAM or lower `CDN_AUTO_BG_MEM_MIN_KB` ([resilience_helpers.sh:23-31](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L23)) |
| `[error] Upload failed for X: ...` then `Leaving pending: X` | AWS error, timeout, bad credentials, wrong region/bucket | Read the AWS text after the colon. Item returns to `pending/` and is retried ([s3_helpers.sh:88](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L88), [s3_helpers.sh:416-424](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L416)) |
| Large file never finishes | Per-attempt deadline is `120 s + size/512 KiB`; background bandwidth cap is 1 MB/s | Raise `CDN_AUTO_UPLOAD_TIMEOUT_SECONDS`, or adjust `s3.max_bandwidth` ([resilience_helpers.sh:84-93](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L84), [install-safeguards.sh:14-15](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install-safeguards.sh#L14)) |
| `.last_upload_ok` never updates though some files upload | The marker is written only when **every** stage flushed with zero failures | Find the failing file in the log ([s3_helpers.sh:454-456](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L454)) |
| Files sit in `uploading/` | Crash or kill mid-upload | Self-heals: every `prepare_queue_dirs` moves `uploading/` and `failed/` items back to `pending/` unless a same-named item already exists in `pending/` or `completed/` (then it logs `Preserving conflicting ...`) ([s3_helpers.sh:183-206](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L183)) |
| `[oc4d][warn] Missing sidecar for queued file X; leaving in queue.` | An OC4D payload lost its `.oc4dkey` | The file cannot be uploaded without its S3 key. Remove the orphan and let the next harvest re-queue it ([oc4d_assessment_helpers.sh:316-322](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L316)) |
| `[oc4d][error] Invalid key for X: ...` | S3 key fails the allowed patterns | Keys must match `{org}/Assessments/{student}/{assessment}/{base}__{ts}.csv` or `{org}/MarkingSchemes/{id}/{file}.csv|json` ([oc4d_assessment_helpers.sh:88-124,187](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L88)) |
| Uploads go to the wrong bucket | RACHEL/ModuleGaze use `S3_BUCKET`; assessments use `OC4D_BUCKET` | Check both in `status.sh` ([status.sh:119-130](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/status.sh#L119)) |

## Disk and storage

| Symptom | Cause | Fix |
|---------|-------|-----|
| Disk nearly full; multi-GiB `*_access_logs.csv` in the queue | Pre-fix near-realtime re-import bug | [Runbook 5](./runbooks.md#_5-repair-a-storage-blowup) |
| Past days missing in S3 after repair or near-realtime | NR exports only today→now | [Runbook 7](./runbooks.md#_7-backfill-missing-s3-days) |
| Local files never freed after successful upload | By design: `purge_completed_queue` is a no-op; only the verified-cleanup timer deletes, and only byte-identical cloud copies | Inspect `/home/pi/cdn-auto-backups/s3-verified-cleanup-*.jsonl` for `retained_*` statuses ([s3_helpers.sh:208-212](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L208)) |
| Cleanup audit says `retained_hash_mismatch` / `retained_size_mismatch` | The S3 object differs from local (for example, near-realtime file overwritten later in the day) | Expected for changing files; they are kept ([verify_s3_cleanup.py:86-115](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/verify_s3_cleanup.py#L86)) |
| `retained_queue_busy` / `retained_active_upload` | Cleanup yielded to an uploader | Normal; retried 6 h later ([verify_s3_cleanup.py:118-132](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/verify_s3_cleanup.py#L118)) |
| `retained_verification_error` | `head-object`/`get-object` failed (permissions, network) | The cleanup role needs read access to uploaded keys, not just write (derived from the AWS calls used) |
| `automation.log` huge | Pre-rotation growth | Install truncates >50 MiB and installs logrotate; repair also truncates ([install.sh:140-160](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L140)) |

## OC4D assessments

| Symptom / log line | Cause | Fix |
|--------------------|-------|-----|
| `[oc4d] Disabled in config. Skipping.` | `OC4D_ASSESSMENTS_ENABLED` not 1 | Configure; the prompt only appears for `SERVER_VERSION` v2 or v6 ([runner.sh:315-318](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L315), [configure.sh:296](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L296)) |
| `[oc4d][warn] Assessment processor failed and no manifest was produced.` | DB and API both failed | Check `docker ps` for `oc4d_db`, `OC4D_DATABASE_URL`, then OC4D at `127.0.0.1:3000` ([runner.sh:357-365](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L357)) |
| DB path fails, falls back to HTTP | Container down, no resolvable URL, or `psql` missing | URL precedence: `OC4D_DATABASE_URL`, the URL file, `config/oc4d/database.url`, `.database.url`, then known `oc4d-server` env files, then `docker exec` into `oc4d_db` ([assessment.py:1014-1058](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L1014), [docs/DEVELOPER-WIKI.md:333](https://github.com/ComDevNet/cdn-auto/blob/main/docs/DEVELOPER-WIKI.md#L333)) |
| API 401 / 403 | Bad token or password; `scope=all` needs super-admin | Prefer the DB path, or fix `config/oc4d/api-credentials` ([assessment.py:947](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L947)) |
| Everything uploads under `unassigned` | No roster, map, or S3-prefix match for students | Fill cloud roster sources or `student-map.csv`; check `OC4D_STUDENT_PREFIX_SYNC` ([assessment.py:451-484](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L451)) |
| `OC4D_SOURCE_DIR` rows all `failed` | The source-dir path has no `unassigned` fallback | Map every student and assessment ([assessment.py:424-450,485-527](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L424)) |
| Same result uploaded twice | `uploaded-state.json` not written (read-only dir, missing sidecar line 2) | IDs are recorded only after S3 success by `flush_oc4d_queue`; check the file is writable by `pi` ([oc4d_assessment_helpers.sh:144-179,334-335](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L144)) |
| Updated marking scheme not re-sent | Dedup by payload, key and scheme version | Change content or raise `OC4D_SCHEME_DELIVERY_VERSION` ([oc4d_assessment_helpers.sh:10-14,222-253](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L10)) |
| `[oc4d][report] queued=N skipped=M failed=K` with K>0 | Validation failures in the manifest; harvest still succeeds | Read `00_DATA/00_OC4D_ASSESSMENTS/staging_*/manifest.json` `failed[]` reasons ([runner.sh:436-439](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L436)) |
| Results truncated on huge DBs | `OC4D_API_MAX_RESULTS` (default 100000) cap; payload marks `truncated: true` | Raise the cap ([docs/DEVELOPER-WIKI.md:631](https://github.com/ComDevNet/cdn-auto/blob/main/docs/DEVELOPER-WIKI.md#L631)) |

## Cloud-side expectations

| Symptom | Reality |
|---------|---------|
| Usage / assessments not appearing in cloud | Confirm watched bucket (`oc4d-raw-reports`), org first segment (`S3_SUBFOLDER` / `OC4D_PARENT_ORG`), and key shape (`RACHEL` / `ModuleGaze` / `Assessments` / `MarkingSchemes`). See [DEVELOPER-WIKI §14](../../DEVELOPER-WIKI.md#14-cloud-ingest-verified-against-oc4d) |
| Assessments in S3 but no grades | The same page states the cloud Lambda skips `Assessments`/`MarkingSchemes`/`ModuleGaze` today; that is a cloud gap, not a cdn-auto failure |

## Configure, install and scripts

| Symptom | Cause | Fix |
|---------|-------|-----|
| Configure test upload fails 3 times | IAM, SSE policy, or network | Configure retries with SSE-S3 and offers `aws configure` as `pi` ([configure.sh:485-524](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L485)) |
| `bash: $'\r': command not found` | Windows line endings | Wrappers and runner strip CR on every run; otherwise `sed -i 's/\r$//' file` ([runner.sh:12-13](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L12)) |
| Permission denied running a script | Missing exec bit after clone/update | `chmod_cdn_auto_scripts` runs at root install ([scripts/lib/permissions.sh:15-35](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/lib/permissions.sh#L15)) |
| `This script must be run with root privileges` | Ran installer without `sudo` | `sudo ./scripts/data/automation/install.sh` ([install.sh:4-7](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L4)) |
| migrate: `missing config/automation.conf — run configure interactively once` | No prior config | Run configure first ([migrate_near_realtime.sh:14-15](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/migrate_near_realtime.sh#L14)) |
| Recover refuses to start harvest timers | Post-fix size safeguard missing from `s3_helpers.sh` | Update the tool, then run Automation Install ([recover_services_after_repair.sh:97-101,360-361](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/recover_services_after_repair.sh#L97)) |

## Database

| Symptom | Cause | Fix |
|---------|-------|-----|
| `ERROR: Container 'oc4d_db' is not running.` | Container stopped or renamed | `docker ps`; set `OC4D_DB_CONTAINER` ([scripts/database/lib.sh:31-41](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/lib.sh#L31)) |
| `ERROR: pg_dump failed.` | Credentials or container health | Temp file is removed; no partial backup is kept ([backup.sh:22-31](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/backup.sh#L22)) |
| Restore failed midway | `ON_ERROR_STOP` aborted the apply | `pre-restore-*.sql.gz` is kept and the web service is restarted if it was stopped ([restore.sh:110-118](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/restore.sh#L110)) |
| Restore replaced live data unexpectedly | Restore is destructive by design | Use `--list`, confirm, and rely on the pre-restore snapshot ([restore.sh:72-81](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/restore.sh#L72)) |
| No backups appear | Timer not installed or Docker not ready at boot | `./scripts/database/status.sh`; `sudo ./scripts/database/install.sh` ([status.sh:12-21](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/status.sh#L12)) |

## Log tag cheat sheet

| Prefix | Emitted by |
|--------|-----------|
| `[collect]`, `[process]`, `[filter]`, `[enqueue]` | RACHEL harvest in `runner.sh` |
| `[modulegaze]...` | ModuleGaze harvest |
| `[oc4d]...`, `[oc4d][queue]`, `[oc4d][upload]`, `[oc4d][report]` | Assessment harvest and flush |
| `[queue]` | Queue state moves, dedup, recovery |
| `[upload]`, `[done]`, `[error]`, `[warn]` | Upload attempts |
| `[dispatch]`, `[mode]`, `[harvest]` | Run mode summaries |
| `[memory]`, `[storage]` | Resilience gates |
| `[repair]`, `[recover]` | Repair and recovery scripts |

## Related Pages

- [Runbooks](./runbooks.md)
- [Systemd and scheduling](./systemd-and-scheduling.md)
- [Database backup](./database-backup.md)
- [Testing guide](../07-testing/testing-guide.md)
- [Quick reference](../01-getting-started/quick-reference.md)

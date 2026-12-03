---
title: Operations Runbooks
description: Step-by-step procedures for install, configure, near-realtime migration, queue flush, storage blowup repair, service recovery, and S3 backfill on a cdn-auto Pi.
outline: deep
---

# Operations Runbooks

All commands run on the Pi as user `pi` (with `sudo` where shown) from `/home/pi/cdn-auto`. Destructive procedures here are **dry-run by default**; read the dry-run before applying.

| # | Runbook | Use when |
|---|---------|----------|
| 1 | [Install](#_1-install-a-new-pi) | Fresh device or reinstall |
| 2 | [Configure](#_2-configure) | First setup, changing bucket/schedule/streams |
| 3 | [Near-realtime migrate](#_3-near-realtime-migration) | Upgrade a daily device to a 15-minute cadence |
| 4 | [Flush the queue](#_4-flush-the-upload-queue) | Items pending and you want them out now |
| 5 | [Repair storage blowup](#_5-repair-a-storage-blowup) | Disk nearly full, multi-GiB CSVs in the queue |
| 6 | [Recover services](#_6-recover-services-after-disk-pressure) | Services down or DB empty after an incident |
| 7 | [Backfill missing S3 days](#_7-backfill-missing-s3-days) | Past days missing in S3 after near-realtime or repair |
| 8 | [Day-2 checks](#_8-day-2-checks) | Routine health look |

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#1e293b','primaryTextColor':'#e2e8f0','primaryBorderColor':'#475569','lineColor':'#94a3b8','secondaryColor':'#0f172a','tertiaryColor':'#111827','background':'#0b1020','edgeLabelBackground':'#0b1020'}}}%%
flowchart TD
  A["Symptom"] --> B{"Disk almost full or<br/>huge *_access_logs.csv<br/>in queue?"}
  B -->|yes| R5["Runbook 5: Repair blowup<br/>dry-run, then --apply"]
  R5 --> R6["Runbook 6: Recover services"]
  R6 --> U["git pull / Update menu<br/>+ re-run automation install.sh"]
  U --> R7["Runbook 7: Backfill past days"]
  B -->|no| C{"Pending files<br/>not draining?"}
  C -->|yes| D["status.sh: window? online? lock?"]
  D --> R4["Runbook 4: Flush queue"]
  C -->|no| E{"Services or DB<br/>down?"}
  E -->|yes| R6
  E -->|no| R8["Runbook 8: Day-2 checks"]
  style R5 fill:#3b1d1d,stroke:#dc2626,color:#fecaca
  style R6 fill:#3b2f0b,stroke:#a16207,color:#fde68a
  style R7 fill:#1e3a5f,stroke:#60a5fa,color:#e2e8f0
  style R4 fill:#14532d,stroke:#4ade80,color:#dcfce7
  style R8 fill:#1f2937,stroke:#6b7280,color:#e5e7eb
```

## 1. Install a new Pi

**Prerequisites:** repo at `/home/pi/cdn-auto`, user `pi`, internet, an AWS key that can write to the target buckets, OC4D and `oc4d_db` running if assessments or backups are wanted. See [Local setup](../01-getting-started/local-setup.md).

```bash
cd /home/pi
git clone https://github.com/ComDevNet/cdn-auto.git
cd cdn-auto
chmod +x install.sh
./install.sh                                  # host bootstrap, then opens the menu

sudo ./scripts/data/automation/install.sh     # units, wrappers, safeguards
sudo ./scripts/data/automation/configure.sh   # see runbook 2
./scripts/data/automation/status.sh

sudo ./scripts/database/install.sh            # optional; needs Docker oc4d_db
```

Source: [README.md:22-37](https://github.com/ComDevNet/cdn-auto/blob/main/README.md#L22).

What the automation install does:

1. Requires root ([install.sh:4-7](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L4)).
2. Stops, disables and deletes any previous harvester/dispatcher/legacy units and wrappers ([install.sh:60-70](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L60)).
3. Writes the three wrappers and the shared lock path ([install.sh:73-133](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L73)).
4. Creates `/var/log/v5_log_processor/automation.log`, truncates it if over 50 MiB, installs logrotate ([install.sh:135-161](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L135)).
5. Writes harvester and dispatcher `.service`/`.timer` units ([install.sh:164-249](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L164)).
6. If interactive, runs `repair_storage_blowup.sh --detect`. On symptoms it **asks** whether to open the interactive repair; it never deletes queue files on its own ([install.sh:254-282](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L254)).
7. `daemon-reload`, enable and start both timers, then runs `install-safeguards.sh` (AWS bandwidth cap, verified-cleanup timer) ([install.sh:284-290](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L284)).
8. With `NONINTERACTIVE=1` or no TTY it exits instead of returning to the menu ([install.sh:323-326](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L323)).

**Verify:** `systemctl status v5-log-harvester.timer v5-log-dispatcher.timer cdn-auto-s3-verified-cleanup.timer` all active; `status.sh` shows queue dirs.

**Rollback:** re-run install (it is idempotent); to remove, `systemctl disable --now` the three timers and delete `/etc/systemd/system/v5-log-*` and `cdn-auto-s3-verified-cleanup.*`. No uninstall script exists in the repo.

## 2. Configure

```bash
sudo ./scripts/data/automation/configure.sh
# or: cdn-auto → 3 Data → 5 Automation → 3 Configure
```

You are prompted for (in this order of intent): server version, ModuleGaze on/off, OC4D assessments on/off (only for `v2` and `v6`), device location, S3 bucket and prefixes (with an S3 picker), schedule preset, harvest interval and upload window where applicable ([configure.sh:216-381](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L216)). Existing values are used as defaults.

What it does after you answer:

1. Writes `config/automation.conf` to a `.tmp` file, `mv`s it into place, `chown`s to the service user, `chmod 600` ([configure.sh:438-474](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L438)).
2. If assessments are enabled, creates local student/assessment map files from examples **only if missing** ([configure.sh:477-479](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L477)).
3. Runs a live `s3api put-object` of `_config_test_<timestamp>.txt` under `RACHEL/`, retries with SSE-S3 (`AES256`), up to 3 attempts, offering `aws configure` between attempts ([configure.sh:485-524](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L485)).
4. Writes timer drop-ins and restarts the timers ([configure.sh:528-583](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L528)).

Rules that surprise people:

- Choosing a non-Castle server while `SCHEDULE_TYPE=hourly` silently downgrades to `daily` ([configure.sh:274-276](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L274)).
- Enabling assessments forces `OC4D_API_BASE_URL=http://127.0.0.1:3000`, clears `OC4D_API_TOKEN` and `OC4D_SOURCE_DIR`, and sets `OC4D_UPLOAD_MODE=direct_s3`, so the DB path is the default ([configure.sh:296-312](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L296)).
- RACHEL/ModuleGaze go to `S3_BUCKET`; assessments go to `OC4D_BUCKET`. Wrong-bucket uploads are a configuration, not a code, problem.

**Verify:** `status.sh`; trigger one cycle with `sudo /usr/local/bin/run_v5_log_harvester.sh` then `sudo /usr/local/bin/run_v5_log_dispatcher.sh`.

**Rollback:** re-run configure with the previous answers. `automation.conf` is not versioned (gitignored: [.gitignore:2](https://github.com/ComDevNet/cdn-auto/blob/main/.gitignore#L2)); copy it aside first if you want an undo.

## 3. Near-realtime migration

For an installed device with an existing `config/automation.conf` that should move to a 15-minute cadence.

```bash
cd /home/pi/cdn-auto
git pull
sudo ./scripts/data/automation/migrate_near_realtime.sh
./scripts/data/automation/status.sh
```

The script, non-interactively ([migrate_near_realtime.sh:7-42](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/migrate_near_realtime.sh#L7)):

1. Requires root; re-runs `install.sh` with `NONINTERACTIVE=1`.
2. **Fails** if `config/automation.conf` is missing ("run configure interactively once").
3. Sets `SCHEDULE_TYPE=near_realtime`, `RUN_INTERVAL=900`, `HARVEST_INTERVAL=900`, `UPLOAD_WINDOW=always` (via `sed` in place, or appends).
4. Writes timer drop-ins for both timers and enables them.
5. Stops and disables the legacy `v5-log-processor.timer`.

**Expect:** with an uplink, RACHEL / ModuleGaze CSVs under `{org}/…` on the watched bucket refresh roughly every 15–30 minutes; Assessments / MarkingSchemes are ingested when key shapes match ([DEVELOPER-WIKI §14](../../DEVELOPER-WIKI.md#14-cloud-ingest-verified-against-oc4d)).

**Consequence to plan for:** each near-realtime CSV covers *today so far*, so files grow through the day ([time_window.py:104-127](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/time_window.py#L104)). Past days are not re-exported; use [Backfill](#_7-backfill-missing-s3-days) for gaps.

**Rollback:** `sudo ./scripts/data/automation/configure.sh` and pick the previous schedule.

**Laptop check of the logic:** `bash scripts/data/automation/validate_near_realtime.sh` ([validate_near_realtime.sh:1-3](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/validate_near_realtime.sh#L1)).

## 4. Flush the upload queue

```bash
./scripts/data/automation/flush_queue.sh
# or: cdn-auto → Data → Automation → 4 Flush Upload Queue
```

`flush_queue.sh` sources `automation.conf`, calls `prepare_queue_dirs` (which recovers `uploading/` and `failed/` items to `pending/`), counts pending items across the three stages, exits 0 if none, sets `FORCE_UPLOAD=1`, and runs `flush_all_queues` ([flush_queue.sh:40-60](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/flush_queue.sh#L40)). It bypasses `UPLOAD_WINDOW` but **not** connectivity or the AWS credentials, and it does not take the automation lock, so avoid running it while the dispatcher is mid-upload (the next prepare would re-queue the in-flight file).

Exit codes: `0` all uploaded or queue empty, `1` some failures (items remain `pending`).

**Verify:** `status.sh` shows pending counts dropping and `Last upload OK` updating ([status.sh:164-178](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/status.sh#L164)).

**If nothing drains:** check, in order, lock held (`journalctl -u v5-log-dispatcher`), memory gate below 384 MiB, window closed, S3 unreachable, expired AWS keys. See [Troubleshooting](./troubleshooting.md).

## 5. Repair a storage blowup

**Symptoms:** disk nearly full; multi-GiB `*_access_logs.csv` in `RACHEL/pending|uploading`; oversized `automation.log`. **Cause:** a pre-fix near-realtime bug re-imported previous exports on every harvest, roughly doubling the CSV each time ([repair_storage_blowup.sh:5-9](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/repair_storage_blowup.sh#L5)). The processors now only combine CSVs generated from source logs in the current pass, and a regression test covers it ([test_processor_logging.py:16](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/test_processor_logging.py#L16)).

### Preferred: from the menu

1. **Troubleshoot → Storage → Repair storage blowup**, or **Data → Automation → Repair Storage Blowup**.
2. Read the dry-run report.
3. Answer `y` to apply. You are then asked whether to purge **all** near-realtime queue CSVs (default yes) and whether to vacuum the journal.
4. Accept **Recover services** when offered ([Runbook 6](#_6-recover-services-after-disk-pressure)).
5. Accept **Backfill missing S3 days** when offered ([Runbook 7](#_7-backfill-missing-s3-days)).
6. Update the Pi if it is on pre-fix code, then re-run **Data → Automation → Install** so the fixed processors and logrotate are live ([scripts/data/automation/README.md:85-94](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/README.md#L85)).

Menu flow: [repair_storage_blowup_menu.sh:46-95](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/repair_storage_blowup_menu.sh#L46).

### CLI

```bash
./scripts/data/automation/repair_storage_blowup.sh                 # dry-run
sudo ./scripts/data/automation/repair_storage_blowup.sh --apply --purge-all-nr-exports --vacuum-journal
./scripts/data/automation/repair_storage_blowup.sh --detect        # exit 0 = symptoms, 1 = clean
```

| Flag | Meaning | Default |
|------|---------|---------|
| `--apply` | Actually delete (otherwise "WOULD DELETE") | off |
| `--max-mb N` | Size threshold for "oversized" | 100 (`CDN_AUTO_REPAIR_MAX_MB`) |
| `--purge-all-nr-exports` | Remove every `*_nr_*` RACHEL/ModuleGaze queue CSV of any size | off |
| `--truncate-log-mb N` | Truncate `automation.log` if bigger | 50 |
| `--vacuum-journal` | `journalctl --vacuum-size=100M` | off |
| `--no-stop-timers` | Do not stop timers/uploads first | stops them |
| `--detect` | Report symptoms only | off |

Source: [repair_storage_blowup.sh:21-65](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/repair_storage_blowup.sh#L21).

With `--apply` it, in order ([repair_storage_blowup.sh:186-322](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/repair_storage_blowup.sh#L186)):

1. Stops the harvester/dispatcher/cleanup timers and services and `pkill`s in-flight `aws s3 cp ... 00_UPLOAD_QUEUE` transfers.
2. Deletes orphan `.*.tmp.*` enqueue files.
3. Deletes RACHEL/ModuleGaze queue CSVs over the threshold (and all NR exports if requested), with their `.cdnrun`, `.oc4dkey`, `.s3receipt` sidecars.
4. Deletes `00_PROCESSED` run folders over the threshold and leftover filtered exports.
5. Deletes stale raw collect folders (`*_logs_*` directly under `00_DATA`) over the threshold.
6. Truncates an oversized `automation.log`.
7. Keeps only the newest 5 `s3-verified-cleanup-*.jsonl` audit files.
8. Optionally vacuums the journal.

**It leaves the timers stopped on purpose**: "After git pull + install.sh: `sudo systemctl start v5-log-harvester.timer v5-log-dispatcher.timer`" ([repair_storage_blowup.sh:318-321](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/repair_storage_blowup.sh#L318)).

Source logs in `/var/log/oc4d` etc. are not touched, so harvest can rebuild correct CSVs ([repair_storage_blowup.sh:314](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/repair_storage_blowup.sh#L314)). Assessment queue payloads are not targeted.

::: warning Irreversible
Deletes are `rm -f`/`rm -rf` with no trash. Run the dry-run, check `df -h`, and apply only after reading the list. See also the [timer-name inconsistency](./systemd-and-scheduling.md#known-inconsistencies): the verified-cleanup timer may not be stopped by this script.
:::

## 6. Recover services after disk pressure

Use after Runbook 5, or standalone when OC4D, Docker, the DB or timers are down.

```bash
./scripts/data/automation/recover_services_after_repair.sh            # dry-run
sudo ./scripts/data/automation/recover_services_after_repair.sh --apply
# DB volume wiped or empty:
sudo ./scripts/data/automation/recover_services_after_repair.sh --apply --restore-db --yes
```

Menu: **Troubleshoot → Storage → Recover services** or **Data → Automation → Recover Services**. The menu runs a dry-run, asks to apply, and asks a **second** confirmation before restoring the database ([recover_services_menu.sh:71-102](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/recover_services_menu.sh#L71)).

Behavior ([recover_services_after_repair.sh:329-364](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/recover_services_after_repair.sh#L329)):

1. Enable/start `docker.service` (and `containerd` if present); start `oc4d_db` via `docker start` or compose ([recover_services_after_repair.sh:139-196](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/recover_services_after_repair.sh#L139)).
2. Enable/start, only if the unit exists: `oc4d-db-monitor`, `oc4d`, `hostapd`, `dnsmasq`, `zerotier-one`, `start_hostapd`, `cdnmodulegaze`, `modulegaze`, `cdnsurvey`, `modulefetch`, `service-monitor`. Missing units are skipped with a log line ([recover_services_after_repair.sh:62-95,331-352](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/recover_services_after_repair.sh#L62)).
3. Start `v5-log-harvester.timer`, `v5-log-dispatcher.timer`, `cdn-auto-s3-verified-cleanup.timer`, `oc4d-db-backup.timer` **only if** `s3_helpers.sh` contains the `CDN_AUTO_MAX_QUEUE_FILE_BYTES` safeguard, i.e. the tree is post-fix ([recover_services_after_repair.sh:97-101,353-361](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/recover_services_after_repair.sh#L97)).
4. Database restore is considered when the public-table count is below 5 (or unreadable); the newest backup that is ≥ 20 KiB, not a near-empty gzip, and contains `CREATE TABLE`/`COPY public.`/`INSERT INTO` is chosen ([recover_services_after_repair.sh:200-276](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/recover_services_after_repair.sh#L200)). Applying a restore requires `--restore-db` **and** `--yes` ([recover_services_after_repair.sh:278-327](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/recover_services_after_repair.sh#L278)); it delegates to `restore.sh --file ... --yes`.
5. Prints a status summary and checks `http://127.0.0.1:3000/api/system/info` for HTTP 200 ([recover_services_after_repair.sh:368-396](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/recover_services_after_repair.sh#L368)).

**Rollback for a restore:** `restore.sh` writes `pre-restore-*.sql.gz` first; see [Database backup](./database-backup.md).

## 7. Backfill missing S3 days

Near-realtime only exports today→now. After a repair deleted bloated CSVs, earlier days that still exist as source logs are **not** re-exported automatically ([scripts/data/automation/README.md:115-119](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/README.md#L115)).

```bash
./scripts/data/automation/backfill_s3_days.sh                 # dry-run gap report
sudo ./scripts/data/automation/backfill_s3_days.sh --apply --flush
./scripts/data/automation/backfill_s3_days.sh --apply --days 2026-10-09,2026-10-10
```

| Flag | Meaning | Default |
|------|---------|---------|
| `--apply` | Build day CSVs and enqueue | dry-run |
| `--flush` | Then run the upload flush | off (files stay pending) |
| `--days a,b` | Limit to listed days | all gaps |
| `--max-mb N` | Per-CSV hard cap; larger files are aborted, not queued | 50 |
| `--sane-mb N` | S3 objects at or below this size count as "covered" | 50 |
| `--include-today` | Include today | off |
| `--streams` | `RACHEL,ModuleGaze` | both |
| `--skip-s3` | Treat all local days as gaps | off |

Source: [backfill_s3_days.sh:39-79](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/backfill_s3_days.sh#L39).

Mechanics: if run as root it re-executes as `pi` so processors and AWS credentials resolve ([backfill_s3_days.sh:25-31](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/backfill_s3_days.sh#L25)); lists S3 into a temp file (the script explicitly warns never to pipe `aws` into Python with a heredoc) ([backfill_s3_days.sh:216-218](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/backfill_s3_days.sh#L216)); compares local dated source logs with sane S3 objects; builds a CSV per gap day; sets `CDN_AUTO_MAX_QUEUE_FILE_BYTES` to the cap so oversize output is refused ([backfill_s3_days.sh:132](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/backfill_s3_days.sh#L132), [backfill_s3_days.sh:408-409](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/backfill_s3_days.sh#L408)).

Only RACHEL and ModuleGaze are backfilled; assessments are DB-driven and are re-harvested from the database by the normal harvest.

**Verify:** re-run the dry-run; the gap list should be empty.

## 8. Day-2 checks

```bash
./scripts/data/automation/status.sh
tail -f /var/log/v5_log_processor/automation.log
systemctl list-timers 'v5-log-*' 'cdn-auto-*' 'oc4d-db-*'
./scripts/database/status.sh
df -h / ; du -sh 00_DATA/00_UPLOAD_QUEUE/*
```

Healthy signs: `Last harvest OK` within about one `HARVEST_INTERVAL`, `Last upload OK` recent, pending counts near zero, no `.harvest_storage_paused`, no `last_dispatch_error` ([status.sh:164-178](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/status.sh#L164)).

Sustained upload failure is not auto-cleaned: pending items are never deleted to enforce a quota, so a broken uplink or credentials eventually fills the disk until the disk gate pauses collection ([scripts/data/automation/README.md:33](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/README.md#L33)).

## Related Pages

- [Systemd and scheduling](./systemd-and-scheduling.md)
- [Troubleshooting](./troubleshooting.md)
- [Database backup](./database-backup.md)
- [Quick reference](../01-getting-started/quick-reference.md)
- [Security](../08-security/security.md)
- [Contributor guide](../onboarding/contributor-guide.md)

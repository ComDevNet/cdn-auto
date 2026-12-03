---
title: Database Backup and Restore
description: How cdn-auto backs up and restores the local OC4D PostgreSQL database on the Raspberry Pi, including the 6-hour timer, rotation, pre-restore snapshots, and the recovery integration.
outline: deep
---

# Database Backup and Restore

The Pi runs `oc4d-server` with a PostgreSQL container named `oc4d_db`. cdn-auto ships a small, self-contained toolset that takes compressed logical backups on a timer and restores them on demand. It is separate from the S3 data pipeline: backups stay on the Pi's own disk and are **never uploaded** by this code.

> [!NOTE]
> This toolset covers the **OC4D database only**. RACHEL/ModuleGaze logs are protected by the S3 queue, not by these backups.

## Defaults

| Setting | Default | Override | Source |
|---------|---------|----------|--------|
| Container | `oc4d_db` | `OC4D_DB_CONTAINER` | [lib.sh:5](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/lib.sh#L5) |
| Database | `oc4d` | `OC4D_DB_NAME` | [lib.sh:6](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/lib.sh#L6) |
| User | `postgres` | `OC4D_DB_USER` | [lib.sh:7](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/lib.sh#L7) |
| Backup directory | `/var/backups/oc4d/database` | `OC4D_DB_BACKUP_DIR` | [lib.sh:8](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/lib.sh#L8) |
| Retention | 10 files | `OC4D_DB_BACKUP_MAX` | [lib.sh:9](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/lib.sh#L9) |
| Web service stopped during restore | `oc4d.service` | `OC4D_WEB_SERVICE` | [lib.sh:10](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/lib.sh#L10) |
| Log | `/var/log/oc4d-db-backup/backup.log` | none | [lib.sh:11-12](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/lib.sh#L11) |
| Backup file name | `oc4d-backup-YYYY-MM-DD_HH-MM-SS.sql.gz` | none | [lib.sh:43-49](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/lib.sh#L43) |

Directory setup is shared with the rest of the repo: `/var/backups/oc4d` and `.../database` are created, owned by the invoking user, and set to mode `700`; the log directory is `750` and the log file `640` ([scripts/lib/permissions.sh:4-13](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/lib/permissions.sh#L4)).

## Files

| File | Role |
|------|------|
| `main.sh` | Menu (main menu option 6): install, back up now, restore, status ([main.sh:29-70](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/main.sh#L29)) |
| `lib.sh` | Shared settings, `log`, `ensure_container`, `list_backups`, `rotate_backups`, label formatting |
| `backup.sh` | One backup plus rotation |
| `restore.sh` | Interactive or scripted restore with pre-restore snapshot |
| `install.sh` | Writes wrapper, service, timer |
| `status.sh` | Timer state, stored backups, last 10 log lines |

## Backup flow

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#1e293b','primaryTextColor':'#e2e8f0','primaryBorderColor':'#475569','lineColor':'#94a3b8','secondaryColor':'#0f172a','tertiaryColor':'#111827','background':'#0b1020','edgeLabelBackground':'#0b1020'}}}%%
flowchart TD
  T["oc4d-db-backup.timer<br/>boot+15min, then every 6h"] --> W["run_oc4d_db_backup.sh"]
  M["Menu: Run backup now"] --> B
  W --> B["backup.sh (re-exec under sudo if needed)"]
  B --> P["ensure backup dirs"]
  P --> C{"oc4d_db<br/>running?"}
  C -->|no| E1["log ERROR, exit 1"]
  C -->|yes| D["docker exec pg_dump --clean --if-exists<br/>| gzip -> hidden .tmp file"]
  D --> OK{"pipeline ok?"}
  OK -->|no| E2["remove tmp, log ERROR, exit 1"]
  OK -->|yes| R["mv tmp -> final, chmod 600"]
  R --> RO["rotate: delete oldest beyond 10"]
  style E1 fill:#3b1d1d,stroke:#dc2626,color:#fecaca
  style E2 fill:#3b1d1d,stroke:#dc2626,color:#fecaca
  style R fill:#052e1c,stroke:#16a34a,color:#bbf7d0
```

Key properties of [backup.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/backup.sh):

- **Atomic publish.** The dump streams into `.oc4d-backup-<ts>.sql.gz.tmp`, and only a successful pipeline is renamed into place ([backup.sh:17-34](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/backup.sh#L17)). A partial dump is deleted, not kept ([backup.sh:27-30](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/backup.sh#L27)).
- **Self-contained dumps.** `--clean --if-exists` makes the dump drop and recreate objects, so restore overwrites rather than merges ([backup.sh:22-26](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/backup.sh#L22)).
- **Private.** Files are `chmod 600` ([backup.sh:34](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/backup.sh#L34)).
- **Rotation.** After a successful backup, files beyond `OC4D_DB_BACKUP_MAX` (newest first by mtime) are deleted ([lib.sh:91-103](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/lib.sh#L91)).
- **Which names count.** `list_backups` matches `oc4d-backup-*.sql.gz` and the legacy `oc4d-????????_*.sql.gz` only ([lib.sh:82-89](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/lib.sh#L82)). Legacy-style names are still recognized in the menu labels ([lib.sh:52-80](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/lib.sh#L52)).

> [!WARNING]
> `pre-restore-*.sql.gz` snapshots do **not** match the `list_backups` patterns, so they are never rotated and never appear in `--list`, the interactive picker, or `status.sh`. They accumulate until someone deletes them. Check the backup directory by hand after restores. This is a direct reading of the glob patterns, not a runtime-tested result.

## The 6-hour timer

`install.sh` must run as root. It rebuilds three artifacts and starts the timer ([install.sh:30-77](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/install.sh#L30)):

| Artifact | Detail |
|----------|--------|
| `/usr/local/bin/run_oc4d_db_backup.sh` | Prints a trigger line then `exec`s `backup.sh`, appending to `backup.log` ([install.sh:32-38](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/install.sh#L32)) |
| `oc4d-db-backup.service` | `Type=oneshot`; `After=docker.service network-online.target`; `Requires=docker.service` ([install.sh:40-53](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/install.sh#L40)) |
| `oc4d-db-backup.timer` | `OnBootSec=15min`, `OnUnitActiveSec=6h`, `AccuracySec=5min`, `Persistent=true` ([install.sh:55-68](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/install.sh#L55)) |

The install is idempotent: it stops and disables any existing timer first, rewrites the units, runs `daemon-reload`, then enables and starts the timer ([install.sh:29-31,70-72](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/install.sh#L29)). It records the owner as `SUDO_USER`, else `OC4D_BACKUP_OWNER`, else `pi` ([install.sh:20](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/install.sh#L20)).

Retention math: 6 hours × 10 copies is roughly **2.5 days** of history (plus any `pre-restore-*` files, which are not counted).

## Restore flow

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#1e293b','primaryTextColor':'#e2e8f0','primaryBorderColor':'#475569','lineColor':'#94a3b8','secondaryColor':'#0f172a','tertiaryColor':'#111827','background':'#0b1020','edgeLabelBackground':'#0b1020'}}}%%
sequenceDiagram
  participant Op as Operator or recover script
  participant R as restore.sh
  participant D as oc4d_db container
  participant S as oc4d.service
  Op->>R: --file X (or menu pick)
  R->>Op: confirm (skipped with --yes)
  R->>D: pg_dump -> pre-restore-TS.sql.gz
  alt web service active
    R->>S: systemctl stop
  end
  R->>D: gunzip | psql -v ON_ERROR_STOP=1
  alt apply failed
    R->>Op: ERROR, snapshot kept
    R->>S: systemctl start (best effort)
  else apply ok
    R->>S: systemctl start
    R->>Op: Restore complete + snapshot path
  end
```

Details from [restore.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/restore.sh):

- **Options:** `--list`, `--file PATH`, `--yes`/`-y`, `-h` ([restore.sh:9-18,133-160](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/restore.sh#L9)). A bare file name is resolved inside the backup directory ([restore.sh:20-34](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/restore.sh#L20)). Carriage returns and whitespace are stripped from the path.
- **Picker:** uses `whiptail` when installed, else a numbered prompt ([restore.sh:36-70](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/restore.sh#L36)).
- **Confirmation:** names the file and says it "replaces the current database"; the text prompt defaults to No ([restore.sh:72-81](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/restore.sh#L72)).
- **Safety net:** a `pre-restore-<ts>.sql.gz` snapshot (mode 600) is written first ([restore.sh:93-101](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/restore.sh#L93)). With `set -o pipefail`, a failed snapshot aborts the script before anything is stopped or changed.
- **Quiesce the app:** if `oc4d.service` is active it is stopped, and restarted afterwards, including after a failed apply ([restore.sh:103-123](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/restore.sh#L103)).
- **Apply:** `gunzip -c | docker exec -i oc4d_db psql -U … -d … -v ON_ERROR_STOP=1`, with stdout discarded ([restore.sh:110-118](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/restore.sh#L110)).
- **Menu use:** the menu runs restore with `</dev/tty >/dev/tty` so prompts work ([main.sh:51](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/main.sh#L51)).

> [!CAUTION]
> `ON_ERROR_STOP` stops at the first error, but psql without `--single-transaction` has already applied earlier statements. A failed restore can leave the database partially replaced. The retained pre-restore snapshot is the way back. This is an inference from the command line used, not a tested failure.

### Commands

```bash
sudo ./scripts/database/install.sh          # install / enable the 6-hour timer
sudo ./scripts/database/backup.sh           # backup now
sudo ./scripts/database/restore.sh --list   # list backups, newest first
sudo ./scripts/database/restore.sh          # interactive restore
sudo ./scripts/database/restore.sh --file oc4d-backup-2026-01-01_00-00-00.sql.gz
./scripts/database/status.sh                # timer state + backups + recent log
```

`status.sh` ends with a "Press Enter to continue" prompt, so it is meant for interactive use ([status.sh:41](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/status.sh#L41)). Use `systemctl status oc4d-db-backup.timer` in scripts.

## Integration with service recovery

`recover_services_after_repair.sh --restore-db` can restore the DB automatically after a storage incident. It does **not** use the 10-file list blindly:

1. It counts public tables in the container. Under `CDN_AUTO_MIN_DB_TABLES` (default 5) or an unreachable container means "needs restore" ([recover_services_after_repair.sh:23,200-225](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/recover_services_after_repair.sh#L200)).
2. It walks backups newest-first and **skips unusable ones**: smaller than `CDN_AUTO_MIN_DB_BACKUP_BYTES` (default 20 KiB), uncompressed under 512 bytes, or with no `CREATE TABLE`/`COPY public.`/`INSERT INTO` in the first 200 KB ([recover_services_after_repair.sh:227-276](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/recover_services_after_repair.sh#L227)).
3. With `--apply`, restore needs `--yes` and then calls `restore.sh --file <backup> --yes` ([recover_services_after_repair.sh:296-319](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/recover_services_after_repair.sh#L296)).
4. It re-counts tables and warns if the DB still looks empty ([recover_services_after_repair.sh:321-325](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/recover_services_after_repair.sh#L321)).

The empty-backup guard exists because a storage-full backup run could produce a near-empty gzip that would otherwise be "newest". See [Runbook 6](./runbooks.md#_6-recover-services-after-disk-pressure).

## Operating guidance

| Task | How |
|------|-----|
| Verify backups are happening | `status.sh`; the newest file should be under 6 hours old |
| Take a manual backup before risky work | `sudo ./scripts/database/backup.sh` |
| Copy backups off the Pi | Not automated. Files are mode `600` and owned by whoever ran the backup (root under systemd or `sudo`), so copy them with `sudo` |
| Test a backup | The code never test-restores. Restore to a lab instance, or at least `gunzip -c file | head` to confirm `CREATE TABLE`/`COPY` content |
| Free disk | Lower `OC4D_DB_BACKUP_MAX`, and prune old `pre-restore-*` files by hand |
| Change container/db names | Export `OC4D_DB_*` in the unit environment; install writes none, so edit the service or wrapper |

> [!NOTE]
> Env overrides like `OC4D_DB_CONTAINER` apply to interactive runs. The generated timer service sets no `Environment=` lines ([install.sh:40-53](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/install.sh#L40)), so a non-default container needs a drop-in or edits to the wrapper.

## Limitations

- Backups live on the same SD card or disk as the database. A dead disk loses both.
- No encryption beyond file mode `600`; no off-box copy; no integrity verification beyond `pg_dump` exit status.
- `pg_dump` runs inside the container, so the client version always matches the server.
- The Pi must have Docker running; the service has `Requires=docker.service`.

## Related Pages

- [Runbooks](./runbooks.md)
- [Troubleshooting: Database](./troubleshooting.md#database)
- [Systemd and scheduling](./systemd-and-scheduling.md)
- [Security](../08-security/security.md)
- [DEVELOPER-WIKI §15](https://github.com/ComDevNet/cdn-auto/blob/main/docs/DEVELOPER-WIKI.md#15-database-backup-and-restore)
- [scripts/database/README.md](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/README.md)

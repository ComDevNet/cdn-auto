---
title: "Collection and Processing"
description: "How cdn-auto copies raw server logs, runs the six usage-log processors, and shapes the per-file and summary CSVs"
---

# Collection and Processing

This page covers the **usage-log half** of the data pipeline: copying raw logs off the Pi, parsing them with one of six Python processors (`log.py`, `logv2.py`, `log-v6.py`, `dhub.py`, `castle.py`, `modulegaze.py`), and producing the CSVs that later get filtered, queued, and uploaded. OC4D assessment export is a separate processor and is documented in [Assessments](./assessments.md).

Two things drive everything below:

- Which **server flavor** the device runs (`SERVER_VERSION` in automation, or the menu choice when run by hand).
- Whether the run is **manual** (menus under `scripts/data/`) or **automated** (`runner.sh harvest`). Both end up calling the same processors with the same argument: a folder name under `00_DATA/`.

## Where each server flavor writes its logs

| Flavor (menu label) | `SERVER_VERSION` in conf | Source directory | Files copied | Processor |
|---|---|---|---|---|
| Server v4 (Apache) | `v1` (also `v4`) | `/var/log/apache2` | `access.log*` | `log.py` |
| Server v5 (OC4D) | `v2` (also `v5`) with `PYTHON_SCRIPT=oc4d` | `/var/log/oc4d` | `oc4d-*.log`, `capecoastcastle-*.log`, `*.gz` (exception logs excluded) | `logv2.py` |
| Server v5 (Cape Coast Castle) | `v2` with `PYTHON_SCRIPT=cape_coast_d` | `/var/log/oc4d` | same as above | `castle.py` |
| Server v6 (OC4D with module paths) | `v6` | `/var/log/oc4d` | `oc4d-*.log`, `oc4d-*.log.gz` (exceptions excluded) | `log-v6.py` |
| D-Hub | `v3` (also `dhub`, `d-hub`) | `/var/log/dhub` | `*.log` | `dhub.py` |
| ModuleGaze | n/a (separate stream, `MODULEGAZE_ENABLED`) | `/var/log/modulegaze` | `modulegaze-sessions.log`, `modulegaze-sessions-*.log.zip` | `modulegaze.py` |

The automated mapping lives in the `case "$SERVER_VERSION"` blocks of `process_rachel_logs`: collection at [scripts/data/automation/runner.sh:130-170](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L130-L170) and processor selection at [scripts/data/automation/runner.sh:178-195](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L178-L195). The configure menu translates the human label to the internal code, so "Server v4" is stored as `v1` and "Server v5" as `v2` ([scripts/data/automation/configure.sh:256-261](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L256-L261)). `PYTHON_SCRIPT` only matters when `SERVER_VERSION` is `v2`; any other value for it falls back to `logv2.py` ([scripts/data/automation/runner.sh:182-187](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L182-L187)).

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#2d333b','primaryTextColor':'#e6edf3','primaryBorderColor':'#6d5dfc','lineColor':'#8b949e','secondaryColor':'#161b22','tertiaryColor':'#161b22','background':'#161b22','mainBkg':'#2d333b','nodeBorder':'#6d5dfc','clusterBkg':'#161b22','clusterBorder':'#30363d','titleColor':'#e6edf3','edgeLabelBackground':'#161b22'}}}%%
flowchart LR
  sv["SERVER_VERSION"]
  v1["v1 or v4"]
  v2["v2 or v5"]
  v3["v3 / dhub"]
  v6["v6"]
  apache["/var/log/apache2"]
  oc4d["/var/log/oc4d"]
  dhubdir["/var/log/dhub"]
  mgdir["/var/log/modulegaze"]
  logpy["log.py"]
  logv2["logv2.py"]
  castle["castle.py"]
  dhubpy["dhub.py"]
  logv6["log-v6.py"]
  mgpy["modulegaze.py"]
  sv --> v1 --> apache --> logpy
  sv --> v2 --> oc4d
  oc4d -->|"PYTHON_SCRIPT=oc4d or other"| logv2
  oc4d -->|"PYTHON_SCRIPT=cape_coast_d"| castle
  sv --> v3 --> dhubdir --> dhubpy
  sv --> v6 --> oc4d
  oc4d --> logv6
  mgdir -->|"MODULEGAZE_ENABLED=1"| mgpy
  classDef n fill:#2d333b,stroke:#6d5dfc,color:#e6edf3
  classDef d fill:#161b22,stroke:#30363d,color:#8b949e
  class sv,v1,v2,v3,v6,logpy,logv2,castle,dhubpy,logv6,mgpy n
  class apache,oc4d,dhubdir,mgdir d
```
<!-- Sources: scripts/data/automation/runner.sh:130-195, scripts/data/automation/runner.sh:242-312, scripts/data/automation/configure.sh:256-270 -->

## Manual path: menus under `scripts/data/`

There are two manual entry points and they overlap:

1. **`scripts/data/collection/all.sh`** (menu "Collection → Start"). It asks which log type, creates `{location}_logs_YYYY_MM_DD`, copies the matching files, runs `gzip -d` on any `*.gz`, moves the folder into `00_DATA/`, and then offers to run the matching processing script ([scripts/data/collection/all.sh:16-41](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/collection/all.sh#L16-L41), [scripts/data/collection/all.sh:52](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/collection/all.sh#L52), [scripts/data/collection/all.sh:60-96](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/collection/all.sh#L60-L96), [scripts/data/collection/all.sh:132-138](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/collection/all.sh#L132-L138)).
2. **`scripts/data/all.sh`** (menu "Collect and process", labelled V1 to V5). Each option `exec`s a per-version `all/vN/collection.sh` that does the same thing for a single flavor ([scripts/data/all.sh:28-44](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/all.sh#L28-L44)).

Processing is started from `scripts/data/process/main.sh` → `scripts/data/process/logs.sh`, which `exec`s `all/v1` to `all/v5/process/logs.sh`. For v6 and D-Hub the script itself lists `00_DATA/*logs*/`, runs the processor, then calls `cleanup_raw_run_folder` on success ([scripts/data/process/logs.sh:67](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/logs.sh#L67), [scripts/data/process/logs.sh:108](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/logs.sh#L108)). The v1 and v2 scripts do the same and then ask whether to upload via `scripts/data/upload/upload.sh` ([scripts/data/all/v1/process/logs.sh:41-58](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/all/v1/process/logs.sh#L41-L58), [scripts/data/all/v2/process/logs.sh:25-29](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/all/v2/process/logs.sh#L25-L29)). The v2 script is where a human picks `logv2.py` ("For OC4D Logs") or `castle.py` ("For Cape Coast Castle Logs").

> **Observed mismatch (ModuleGaze, manual path).** The menu-driven `collection/all.sh` option 5 names the folder `{location}_logs_YYYY_MM_DD` ([scripts/data/collection/all.sh:52](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/collection/all.sh#L52)), but the ModuleGaze processing script only lists folders matching `*modulegaze*logs*` ([scripts/data/all/v5/process/logs.sh:7](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/all/v5/process/logs.sh#L7)). The dedicated `all/v5/collection.sh` uses `{location}_modulegaze_logs_YYYY_MM_DD` ([scripts/data/all/v5/collection.sh:9](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/all/v5/collection.sh#L9)) and matches. Automation also uses the `_modulegaze_logs_` form, so only the `collection/all.sh` option 5 hand-off is affected.

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#2d333b','primaryTextColor':'#e6edf3','primaryBorderColor':'#6d5dfc','lineColor':'#8b949e','secondaryColor':'#161b22','tertiaryColor':'#161b22','background':'#161b22','mainBkg':'#2d333b','nodeBorder':'#6d5dfc','actorBkg':'#2d333b','actorBorder':'#6d5dfc','actorTextColor':'#e6edf3','actorLineColor':'#8b949e','signalColor':'#8b949e','signalTextColor':'#e6edf3','noteBkgColor':'#2d333b','noteTextColor':'#e6edf3','noteBorderColor':'#30363d','activationBkgColor':'#30363d','sequenceNumberColor':'#e6edf3'}}}%%
sequenceDiagram
  autonumber
  participant T as systemd harvest timer
  participant R as runner.sh harvest
  participant L as /var/log source
  participant P as Python processor
  participant F as filter_time_based.py
  participant Q as upload queue
  T->>R: run_harvest
  R->>R: harvest_storage_ready and harvest_memory_tier
  R->>L: find and cp into 00_DATA/LOCATION_logs_DATE
  R->>R: gzip -cd *.gz to *_archived.log
  R->>P: python3 processor FOLDER
  P-->>R: 00_PROCESSED/FOLDER/summary.csv
  R->>R: cleanup_raw_run_folder
  R->>F: folder, location, SCHEDULE_TYPE, RUN_INTERVAL
  F-->>R: LOCATION_STAMP_access_logs.csv or empty
  R->>Q: queue_one into RACHEL/pending
```
<!-- Sources: scripts/data/automation/runner.sh:118-240, scripts/data/automation/runner.sh:443-466, scripts/data/automation/filter_time_based.py:19-90 -->

## Automated path: `process_rachel_logs`

The harvest run is the same pipeline with no prompts. In order ([scripts/data/automation/runner.sh:120-240](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L120-L240)):

1. **Collect** into `00_DATA/{DEVICE_LOCATION}_logs_{YYYY_MM_DD}`. A missing source directory logs a warning and skips the whole RACHEL stream (it does not fail the harvest).
2. **Decompress** every `*.gz` to `{name}_archived.log` and delete the original. Note the v6 collection pattern also matches `oc4d-*.log.gz` ([scripts/data/automation/runner.sh:172-176](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L172-L176)).
3. **Process** with the selected processor. A non-zero exit logs a warning and returns; the run continues to ModuleGaze and assessments.
4. **Clean up the raw folder** (`cleanup_raw_run_folder`) once the processor succeeds.
5. **Skip if empty.** If `summary.csv` is empty, the processed folder is deleted and nothing is queued ([scripts/data/automation/runner.sh:209-213](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L209-L213)).
6. **Filter** `summary.csv` to the schedule window (details below) and name the result.
7. **Queue** the filtered CSV into `00_UPLOAD_QUEUE/RACHEL/pending` ([scripts/data/automation/runner.sh:454-457](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L454-L457)).

Harvest only does the full RACHEL and ModuleGaze work when `HARVEST_MEMORY_TIER` is `full`; in the `light` tier only assessments run ([scripts/data/automation/runner.sh:453-463](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L453-L463)). Tier thresholds are covered in [automation.conf](../04-configuration/automation-conf.md).

### Folder lifecycle

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#2d333b','primaryTextColor':'#e6edf3','primaryBorderColor':'#6d5dfc','lineColor':'#8b949e','secondaryColor':'#161b22','tertiaryColor':'#161b22','background':'#161b22','mainBkg':'#2d333b','nodeBorder':'#6d5dfc','labelColor':'#e6edf3','transitionColor':'#8b949e','stateLabelColor':'#e6edf3','stateBkg':'#2d333b','compositeBackground':'#161b22','altBackground':'#161b22','noteBkgColor':'#2d333b','noteTextColor':'#e6edf3'}}}%%
stateDiagram-v2
  [*] --> Raw: collect into 00_DATA
  Raw --> Processed: processor exit 0
  Raw --> Raw: processor failed so keep raw
  Processed --> Empty: summary.csv empty
  Empty --> [*]: delete processed folder
  Processed --> Filtered: filter_time_based matched rows
  Processed --> Empty: no rows in window
  Filtered --> Queued: queue_one verified copy
  Queued --> [*]: processed folder removed after copy verified
  Filtered --> Filtered: enqueue failed so keep processed data
```
<!-- Sources: scripts/data/automation/runner.sh:203-240, scripts/data/lib/s3_helpers.sh:280-334, scripts/data/lib/cleanup_helpers.sh:106-148 -->

Raw and processed folder names must match `^[A-Za-z0-9_-]+_(modulegaze_)?logs_YYYY_MM_DD$`; anything else is refused by the cleanup helpers, and reserved names (`00_PROCESSED`, `00_UPLOAD_QUEUE`, `00_OC4D_ASSESSMENTS`) can never be deleted ([scripts/data/lib/cleanup_helpers.sh:4-34](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/cleanup_helpers.sh#L4-L34)). This is why `DEVICE_LOCATION` is validated to `[A-Za-z0-9_-]{2,64}` in configure.

## Schedule filtering

`filter_time_based.py` reads `summary.csv`, keeps rows whose `Access Date` (plus `Access Time` when that column exists) falls inside the window from `time_window.compute_window`, writes `temp_filtered.csv`, and renames it to `{location}_{file_stamp}_{suffix}.csv` only when at least one row matched ([scripts/data/automation/filter_time_based.py:56-90](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/filter_time_based.py#L56-L90), [scripts/data/automation/time_window.py:132-142](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/time_window.py#L132-L142)). The suffix is `access_logs` for RACHEL and `modulegaze_logs` for ModuleGaze ([scripts/data/automation/runner.sh:296](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L296)). Rows are matched by column name, so `log.py`-style files (no `Access Time`) filter by date only, while `log-v6.py` and `castle.py` outputs use full timestamps.

| `SCHEDULE_TYPE` | Window | `file_stamp` example | Source |
|---|---|---|---|
| `hourly` | previous full hour | `%H_%d_%m_%Y` | [time_window.py:24-33](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/time_window.py#L24-L33) |
| `daily` | previous full day | `%d_%m_%Y` | [time_window.py:35-44](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/time_window.py#L35-L44) |
| `weekly` | previous Monday-to-Sunday week | `%W_%m_%Y` | [time_window.py:46-61](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/time_window.py#L46-L61) |
| `monthly` | previous calendar month | `%m_%Y` | [time_window.py:63-72](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/time_window.py#L63-L72) |
| `yearly` | previous calendar year | `YYYY` | [time_window.py:74-83](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/time_window.py#L74-L83) |
| `custom` | last completed `RUN_INTERVAL`-second boundary | `custom_YYYYmmdd_HHMMSS_{n}s` | [time_window.py:85-102](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/time_window.py#L85-L102) |
| `near_realtime` / `rolling` | **today 00:00 through now** (includes the open bucket) | `nr_YYYYmmdd_HHMM_{interval}s` | [time_window.py:104-127](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/time_window.py#L104-L127) |

The near-realtime window deliberately covers the whole day so far, not just the latest bucket. The code comment explains why: ModuleGaze ingest overwrites day maps from each CSV, so each file must carry the complete day-to-now picture ([scripts/data/automation/time_window.py:104-107](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/time_window.py#L104-L107)). The interval defaults to 900 s if `RUN_INTERVAL` is under 60 ([scripts/data/automation/time_window.py:109](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/time_window.py#L109)). Because the file stamp only rotates per bucket, repeated harvests inside one bucket produce the **same filename** and `queue_one` replaces the pending copy atomically.

## Processors

All six read the folder name from `sys.argv[1]`, resolve it as `00_DATA/{folder}` relative to the working directory (runner `cd`s to the project root), write per-file CSVs plus `summary.csv` into `00_DATA/00_PROCESSED/{folder}/`, and exit 1 if the input folder is missing. They stream line by line, so memory stays flat.

| Processor | Input format | Per-file CSV when empty | Bad-line handling |
|---|---|---|---|
| `log.py` | Apache combined text | always written (header only) | non-matching lines silently dropped |
| `logv2.py` | JSON lines, `message` holds an access line | **not written** | counts skipped and malformed, prints to stderr |
| `log-v6.py` | JSON lines, optional `user=` segment | **not written** | same as `logv2.py` |
| `dhub.py` | JSON lines, D-Hub paths | **always written** (header only) | same as `logv2.py` |
| `castle.py` | JSON lines, strict `...Z` timestamp | always written | appends to `error_log.txt` |
| `modulegaze.py` | tab-separated session lines (`.log` or `.zip`) | always written | counts skipped, prints first three errors |

Sources: [log.py:11-41](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/log.py#L11-L41), [logv2.py:9-87](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/logv2.py#L9-L87), [log-v6.py:9-105](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/log-v6.py#L9-L105), [dhub.py:9-103](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/dhub.py#L9-L103), [castle.py:30-108](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/castle.py#L30-L108), [modulegaze.py:241-263](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/modulegaze.py#L241-L263).

### `log.py` (Server v4, Apache)

Matches one Apache combined line with a single regex, `^(.*?) - - \[(.*?)\] "(.*?)" (\d+) (\d+) "(.*?)" "(.*?)"$` ([log.py:18](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/log.py#L18)). Dates are converted from `%d/%b/%Y:%H:%M:%S %z` to `YYYY-MM-DD`; **time of day is discarded** ([log.py:23](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/log.py#L23)). The module is the first path segment after `/modules/` of the URL-decoded request, else `none` ([log.py:26-29](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/log.py#L26-L29)). Bytes become gigabytes with 5 decimals ([log.py:37](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/log.py#L37)). It uses the `user_agents` package for device and browser, where "Device Used" is actually the **OS family** ([log.py:33-35](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/log.py#L33-L35)).

### `logv2.py` (Server v5, OC4D)

Each input line is JSON; the `message` field is matched against a named-group regex that tolerates an optional second `- ` and accepts only `GET`/`POST` over `HTTP/1.1` ([logv2.py:16-25](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/logv2.py#L16-L25)). IPv4-mapped IPv6 (`::ffff:`) is stripped ([logv2.py:41-43](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/logv2.py#L41-L43)). Timestamps can be ISO-`Z` or space-separated with milliseconds ([logv2.py:46-53](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/logv2.py#L46-L53)). The module is the first segment after `/modules/` ([logv2.py:57-60](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/logv2.py#L57-L60)); size is gigabytes with 10 decimals ([logv2.py:69](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/logv2.py#L69)). Only files that produced rows are written ([logv2.py:97](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/logv2.py#L97)).

### `log-v6.py` (Server v6)

Same structure as `logv2.py` with three differences ([log-v6.py:15-25](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/log-v6.py#L15-L25)):

- Optional `user=<name>` token after the IP, defaulting to `anonymous` ([log-v6.py:56-57](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/log-v6.py#L56-L57)).
- NUL bytes are removed from each line before JSON parsing ([log-v6.py:30](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/log-v6.py#L30)).
- Module extraction understands the v6 URL layouts (see below), and the row also carries `Access Time` and `User`.

### `dhub.py` (D-Hub)

Regex and timestamp handling match `logv2.py`. The module logic is the v6 layout, and unlike `logv2.py` the per-file CSV is **always** written, even with zero rows ([dhub.py:113-127](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/dhub.py#L113-L127)). The output schema is the 7-column usage schema; D-Hub does not record user or time.

### Module name extraction

| Processor | Rule | Evidence |
|---|---|---|
| `log.py`, `logv2.py` | first segment after `/modules/` | [log.py:28](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/log.py#L28), [logv2.py:57-60](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/logv2.py#L57-L60) |
| `log-v6.py`, `dhub.py` | `/uploads/modules/{id}/{name}` → `{name}`; else `/modules/{id}/{name}` → `{name}`; else `/uploads/other-modules/{name}` → `{name}`; otherwise `none`. A `/modules/` path with only one segment yields `none` | [log-v6.py:63-77](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/log-v6.py#L63-L77), [dhub.py:59-71](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/dhub.py#L59-L71) |
| `castle.py` | `/modules/{name}/...` → module; the file stem at `/modules/{name}/{file}.{ext}` → `Location Viewed` (`index` becomes `Home Page`; `card` becomes `none`); `/interactive-map/{n}-{slug}` → module `interactive-map` and location `{n}-{slug}` | [castle.py:23-25](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/castle.py#L23-L25), [castle.py:76-87](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/castle.py#L76-L87) |

### `castle.py` (Cape Coast Castle)

Uses a stricter positional regex (`LOG_MESSAGE_PATTERN`, [castle.py:12-19](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/castle.py#L12-L19)) and a single ISO format `%Y-%m-%dT%H:%M:%S.%fZ`; anything else is logged to `00_PROCESSED/{folder}/error_log.txt` as `[JSON Error]`, `[Regex Mismatch]`, or `[Timestamp Error]` with the line number ([castle.py:47-66](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/castle.py#L47-L66), [castle.py:123](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/castle.py#L123)). It writes each row to both the per-file CSV and `summary.csv` in one pass and lower-cases the OS family ([castle.py:95-105](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/castle.py#L95-L105)). If there are no `.log` files it prints a message and returns without creating a summary ([castle.py:137-140](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/castle.py#L137-L140)), which the runner then treats as "no new data".

### `modulegaze.py` (ModuleGaze sessions)

This one parses **tab-separated session lines**, not HTTP logs. A line is `timestamp<TAB>key=value<TAB>...` with at least four tab fields. The processor extracts `userId` (optionally `name|ip`), `moduleName`/`moduleId` style keys, and `durationSeconds` ([modulegaze.py:210-238](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/modulegaze.py#L210-L238)). Notable behaviours:

- Accepts `modulegaze-sessions.log` and any `modulegaze-sessions-*` file ending `.log`, `.log.zip`, or `.zip`; zip members ending `.log` are read in memory ([modulegaze.py:195-207](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/modulegaze.py#L195-L207), [modulegaze.py:304-312](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/modulegaze.py#L304-L312)).
- Wipes any existing `.csv` under the processed folder before processing, so `summary.csv` is built only from this pass ([modulegaze.py:266-272](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/modulegaze.py#L266-L272), [modulegaze.py:330](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/modulegaze.py#L330)).
- Module display names come from `GET {MODULEGAZE_API_BASE_URL}/api/modules` (5 s timeout; failure just prints a message), then **overlaid** by the CSV map file at `MODULEGAZE_MODULE_MAP_FILE` ([modulegaze.py:107-153](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/modulegaze.py#L107-L153)). Aliases include the module id, name, `indexHtmlUrl`, and a stable slug derived from that URL; segments matching `\d{10,}_...` are treated as dynamic and skipped when picking the slug ([modulegaze.py:28](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/modulegaze.py#L28), [modulegaze.py:43-74](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/modulegaze.py#L43-L74)).
- Name keys are tried first (`moduleName`, `moduleTitle`, `moduleDisplayName`, `name`, `title`), then id keys (`moduleId`, `moduleSlug`, `module`); the result is mapped through the alias index or kept raw ([modulegaze.py:26-27](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/modulegaze.py#L26-L27), [modulegaze.py:181-192](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/modulegaze.py#L181-L192)).
- Missing `userId` becomes `Guest`; timestamps are parsed in six formats and made timezone-naive ([modulegaze.py:156-172](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/modulegaze.py#L156-L172), [modulegaze.py:226-229](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/modulegaze.py#L226-L229)).

## CSV schemas

All files are UTF-8 with a header row. `summary.csv` repeats the same header and concatenates the rows of the per-file CSVs from the current pass.

| Processor | Columns (in order) |
|---|---|
| `log.py`, `logv2.py`, `dhub.py` | `IP Address`, `Access Date`, `Module Viewed`, `Status Code`, `Data Saved (GB)`, `Device Used`, `Browser Used` |
| `log-v6.py` | `IP Address`, `Access Date`, `Access Time`, `User`, `Module Viewed`, `Status Code`, `Data Saved (GB)`, `Device Used`, `Browser Used` |
| `castle.py` | `IP Address`, `Access Date`, `Access Time`, `Module Viewed`, `Location Viewed`, `Status Code`, `Data Saved (GB)`, `Device Used`, `Browser Used` |
| `modulegaze.py` | `User`, `Access Time`, `IP Address`, `Access Date`, `Module Viewed`, `Duration Seconds` |

Headers are defined at [log.py:53](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/log.py#L53), [logv2.py:101-107](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/logv2.py#L101-L107), [dhub.py:117-123](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/dhub.py#L117-L123), [log-v6.py:119-127](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/log-v6.py#L119-L127), [castle.py:145-149](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/castle.py#L145-L149), and [modulegaze.py:15-22](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/modulegaze.py#L15-L22).

> **Doc drift to be aware of.** `docs/DEVELOPER-WIKI.md` §11.7 and `scripts/data/process/README.md` list `log-v6.py` with the same seven columns as `logv2.py`. The code writes nine, including `Access Time` and `User`. This page follows the code.

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#2d333b','primaryTextColor':'#e6edf3','primaryBorderColor':'#6d5dfc','lineColor':'#8b949e','secondaryColor':'#161b22','tertiaryColor':'#161b22','background':'#161b22','mainBkg':'#2d333b','nodeBorder':'#6d5dfc','attributeBackgroundColorOdd':'#2d333b','attributeBackgroundColorEven':'#161b22','titleColor':'#e6edf3'}}}%%
erDiagram
  SOURCE_LOG ||--o{ PER_FILE_CSV : "one per .log"
  PER_FILE_CSV }o--|| SUMMARY_CSV : "rows concatenated"
  SUMMARY_CSV ||--o| FILTERED_CSV : "schedule window"
  FILTERED_CSV ||--|| QUEUE_ITEM : "queue_one"
  SUMMARY_CSV {
    string ip_address
    string access_date
    string access_time_optional
    string user_optional
    string module_viewed
    string location_viewed_optional
    string status_code
    string data_saved_gb
    string device_used
    string browser_used
  }
  FILTERED_CSV {
    string file_name "LOCATION_STAMP_access_logs.csv"
  }
```
<!-- Sources: scripts/data/process/processors/log-v6.py:119-127, scripts/data/process/processors/castle.py:145-149, scripts/data/automation/filter_time_based.py:84-90, scripts/data/lib/s3_helpers.sh:280-334 -->

Format details that matter to downstream consumers:

- `Data Saved (GB)` is bytes divided by 1,073,741,824. It has 5 decimals in `log.py` and `castle.py`, and 10 decimals in `logv2.py`, `log-v6.py`, and `dhub.py`. Non-numeric sizes (`-`) become 0.
- `Access Date` is always `YYYY-MM-DD`; `Access Time` is `HH:MM:SS` (24-hour, timezone-naive).
- `castle.py` lower-cases `Device Used`; the others keep the `user_agents` OS family as is.
- ModuleGaze `Duration Seconds` is passed through as the raw string, and may be empty.

## Failure and cleanup behaviour

| Situation | Behaviour | Evidence |
|---|---|---|
| Source dir missing | Warn and skip the stream | [runner.sh:133](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L133), [runner.sh:248-253](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L248-L253) |
| Processor exits non-zero | Warn, keep the raw folder, continue | [runner.sh:203-206](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L203-L206) |
| Unknown `SERVER_VERSION` | Warn and skip RACHEL | [runner.sh:166-169](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L166-L169) |
| Unknown `SCHEDULE_TYPE` | Warn and skip enqueue | [runner.sh:226-229](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L226-L229) |
| No rows in the window | Remove the processed folder, enqueue nothing | [runner.sh:231-239](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L231-L239) |
| ModuleGaze already-collected files | Old `modulegaze-access*` and `modulegaze-sessions*` in the run folder are deleted before re-copy | [runner.sh:262-266](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L262-L266) |
| Disk or RAM pressure | Whole harvest paused or reduced before collection | [resilience_helpers.sh:35-82](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L35-L82) |

## Tests

Processor logging behaviour is covered by `test_processor_logging.py` and the near-realtime window math by `test_time_window.py`; there is no automated test of the Apache or JSON regexes against real log fixtures. See [Testing guide](../07-testing/testing-guide.md).

## Related Pages

- [Assessments](./assessments.md): the DB-first `assessment.py` processor and marking schemes
- [Upload and S3](./upload-and-s3.md): what happens to the filtered CSV after it is queued
- [automation.conf reference](../04-configuration/automation-conf.md): `SERVER_VERSION`, `PYTHON_SCRIPT`, `SCHEDULE_TYPE`, `RUN_INTERVAL`
- [External systems](../05-integrations/external-systems.md): ModuleGaze API and module map
- [System overview](../02-architecture/system-overview.md)
- [Testing guide](../07-testing/testing-guide.md)

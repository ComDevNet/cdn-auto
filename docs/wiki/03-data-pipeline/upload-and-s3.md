---
title: "Upload and S3"
description: "Manual upload scripts, the dispatcher and flush path, S3 key contracts for each stream, verified local cleanup, and what the cloud actually ingests"
---

# Upload and S3

Everything cdn-auto sends to the cloud is a **CSV or JSON file copied with `aws s3 cp`**. There are two ways to get a file there:

- **Automatic:** `runner.sh harvest` queues files; `runner.sh dispatch` uploads them (see [Harvest and dispatch](../02-architecture/harvest-dispatch.md)).
- **Manual:** menu scripts under `scripts/data/upload/`, or `flush_queue.sh` to force the automatic path now.

This page covers the upload side: what the dispatcher does, the key each stream is written to, the manual scripts and their differences, how local copies get deleted safely, and what the cloud really does with the objects.

## Dispatch and flush

`run_dispatch` runs on a systemd timer and gates in this order ([scripts/data/automation/runner.sh:468-487](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L468-L487)):

1. `background_memory_ready`: at least `CDN_AUTO_BG_MEM_MIN_KB` of `MemAvailable` (default 384 MiB), else wait ([scripts/data/lib/resilience_helpers.sh:23-31](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L23-L31)).
2. `upload_window_open`: `UPLOAD_WINDOW` is `always`, empty, or `HH:MM-HH:MM` (overnight windows allowed). An invalid value logs a warning and counts as open. `FORCE_UPLOAD=1` bypasses it ([scripts/data/lib/s3_helpers.sh:336-367](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L336-L367)).
3. `has_internet`: DNS for `s3.amazonaws.com` and a 5 s `curl -I`. Offline writes `.last_dispatch_offline` and leaves everything queued ([scripts/data/automation/runner.sh:110-116](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L110-L116)).
4. `flush_all_queues`: RACHEL, then ModuleGaze, then OC4D assessments ([scripts/data/lib/s3_helpers.sh:431-458](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L431-L458)).

The timer fires 5 minutes after boot (`configure.sh` overrides this to 240 s) and then 60 seconds after each run finishes (`OnUnitInactiveSec=60s`), so "retry" is simply the next tick ([scripts/data/automation/install.sh:236-249](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L236-L249)). The wrapper takes a non-blocking `flock` on `00_UPLOAD_QUEUE/.automation.lock`; if the harvester holds it the dispatcher exits quietly ([scripts/data/automation/install.sh:95-111](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L95-L111)).

Markers written to the queue root: `.last_dispatch_attempt`, `.last_dispatch_offline`, `.last_dispatch_error`, `.last_upload_ok` ([scripts/data/automation/runner.sh:476-485](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L476-L485), [scripts/data/lib/s3_helpers.sh:454-457](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L454-L457)). `status.sh` prints them ([scripts/data/automation/status.sh:164-176](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/status.sh#L164-L176)).

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#2d333b','primaryTextColor':'#e6edf3','primaryBorderColor':'#6d5dfc','lineColor':'#8b949e','secondaryColor':'#161b22','tertiaryColor':'#161b22','background':'#161b22','mainBkg':'#2d333b','nodeBorder':'#6d5dfc','clusterBkg':'#161b22','clusterBorder':'#30363d','titleColor':'#e6edf3','edgeLabelBackground':'#161b22','labelColor':'#e6edf3','transitionColor':'#8b949e','stateLabelColor':'#e6edf3','stateBkg':'#2d333b','compositeBackground':'#161b22','altBackground':'#161b22','noteBkgColor':'#2d333b','noteTextColor':'#e6edf3','attributeBackgroundColorOdd':'#2d333b','attributeBackgroundColorEven':'#161b22'}}}%%
flowchart TB
  tick["dispatcher timer tick"]
  lock{"flock -n queue lock"}
  mem{"MemAvailable >= 384 MiB"}
  win{"upload_window_open"}
  net{"has_internet"}
  flush["flush_all_queues"]
  r["flush_queue_dir RACHEL"]
  m["flush_queue_dir ModuleGaze"]
  o["flush_oc4d_queue"]
  ok["write .last_upload_ok"]
  err["write .last_dispatch_error, exit 1"]
  wait["exit 0, items stay pending"]
  tick --> lock
  lock -->|"busy"| wait
  lock -->|"acquired"| mem
  mem -->|"no"| wait
  mem -->|"yes"| win
  win -->|"closed"| wait
  win -->|"open"| net
  net -->|"offline"| wait
  net -->|"online"| flush
  flush --> r --> m --> o
  o -->|"all ok"| ok
  o -->|"any failed"| err
  classDef n fill:#2d333b,stroke:#6d5dfc,color:#e6edf3
  classDef d fill:#161b22,stroke:#30363d,color:#8b949e
  class tick,flush,r,m,o,ok n
  class lock,mem,win,net,err,wait d
```
<!-- Sources: scripts/data/automation/runner.sh:468-487, scripts/data/lib/s3_helpers.sh:431-458, scripts/data/automation/install.sh:95-111 -->

### Flushing one stage

`flush_queue_dir` handles RACHEL and ModuleGaze `*.csv` files one at a time ([scripts/data/lib/s3_helpers.sh:383-429](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L383-L429)):

1. Move the file (and its `.cdnrun` / `.oc4dkey` sidecars) from `pending/` to `uploading/` with `mv` ([scripts/data/lib/s3_helpers.sh:132-148](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L132-L148)).
2. `upload_one`: resolve the key, then `aws_cp_region`.
3. On success: remove the matching processed run folder through the `.cdnrun` sidecar, then move to `completed/`.
4. On failure: move back to `pending/` and mark the stage failed.

`aws_cp_region` looks up the bucket's region (`get-bucket-location`, falling back to `us-east-1`, with `EU` mapped to `eu-west-1`) and calls `background_aws_upload` ([scripts/data/lib/s3_helpers.sh:24-52](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L24-L52)). That wrapper applies a timeout of `120 s + bytes/512 KiB` (override: `CDN_AUTO_UPLOAD_TIMEOUT_SECONDS`), standard retry mode with 3 attempts, and `--cli-connect-timeout 10 --cli-read-timeout 30` ([scripts/data/lib/resilience_helpers.sh:84-93](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L84-L93)).

Crash recovery happens whenever `prepare_queue_dirs` runs: temp files `.*.tmp.*` are deleted, and anything stranded in `uploading/` or `failed/` returns to `pending/` unless a same-named file already exists in `pending/` or `completed/`, in which case it is preserved untouched ([scripts/data/lib/s3_helpers.sh:182-240](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L182-L240)).

> **Retention is not implemented.** `QUEUE_COMPLETED_RETENTION_DAYS` is defined with a default of 7 ([scripts/data/lib/s3_helpers.sh:10-11](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L10-L11)), but `purge_completed_queue` is `return 0`; its comment says completed files are removed only by the independent S3 verifier ([scripts/data/lib/s3_helpers.sh:208-212](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L208-L212)).

### Queue sizes

`queue_one` refuses to enqueue any file larger than `CDN_AUTO_MAX_QUEUE_FILE_BYTES` (default 100 MiB), deletes it, and cleans up its processed folder. The comment attributes this to an earlier "exponential re-import" blowup ([scripts/data/lib/s3_helpers.sh:292-302](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L292-L302)). It also skips a file whose name is already in `completed/` or `uploading/`, and replaces a pending copy of the same name atomically after a `cmp` check ([scripts/data/lib/s3_helpers.sh:304-327](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L304-L327)).

## S3 key contracts

Two buckets and two key families are in play. The first two rows use `S3_BUCKET`, the last three use `OC4D_BUCKET`.

| Stream | Bucket | Key | Source |
|---|---|---|---|
| RACHEL usage | `S3_BUCKET` | `{S3_SUBFOLDER}/RACHEL/{RACHEL_SUBFOLDER}/{file}.csv` | [s3_helpers.sh:54-77](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L54-L77) |
| ModuleGaze | `S3_BUCKET` | `{S3_SUBFOLDER}/ModuleGaze/{MODULEGAZE_SUBFOLDER}/{file}.csv` | [s3_helpers.sh:54-77](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L54-L77) |
| Assessment result | `OC4D_BUCKET` | `{parentOrg}/Assessments/{studentId}/{assessmentId}/{base}__{isoTs}.csv` | [oc4d_assessment_helpers.sh:72-86](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L72-L86) |
| Marking scheme | `OC4D_BUCKET` | `{parentOrg}/MarkingSchemes/{assessmentId}/pi-sync-marking-scheme.csv` | [assessment.py:1924-1928](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L1924-L1928) |
| Subject metadata | `OC4D_BUCKET` | `{parentOrg}/MarkingSchemes/{assessmentId}/pi-sync-subject.json` | [assessment.py:1924-1929](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L1924-L1929) |

Rules for the first two rows:

- **Order is `{S3_SUBFOLDER}/RACHEL/{RACHEL_SUBFOLDER}/file`**, i.e. the optional per-device subfolder comes **after** the stream name. `docs/codebase/INTEGRATIONS.md` shows it the other way round; the code is authoritative ([scripts/data/lib/s3_helpers.sh:71-72](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L71-L72)).
- `S3_SUBFOLDER` is prefixed to **every** key in `S3_BUCKET` via `remote_base_path` ([scripts/data/lib/s3_helpers.sh:54-60](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L54-L60)). In the cloud it is the organisation name.
- `MODULEGAZE_SUBFOLDER` is honoured by the uploader, the verifier, and the backfill script, but `configure.sh` neither prompts for nor writes it, and `config/README.md` does not list it. It only takes effect if set (and visible to the process) by hand ([scripts/data/automation/backfill_s3_days.sh:126](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/backfill_s3_days.sh#L126)).
- The file name is the schedule-filter output, for example `site_nr_20260101_1415_900s_access_logs.csv` (see [Collection and Processing](./collection-and-processing.md#schedule-filtering)). Same schedule bucket means same key, so repeated uploads overwrite.

Assessment and scheme keys are described in [Assessments](./assessments.md#s3-key-contract).

### Queue layout and sidecars

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#2d333b','primaryTextColor':'#e6edf3','primaryBorderColor':'#6d5dfc','lineColor':'#8b949e','secondaryColor':'#161b22','tertiaryColor':'#161b22','background':'#161b22','mainBkg':'#2d333b','nodeBorder':'#6d5dfc','clusterBkg':'#161b22','clusterBorder':'#30363d','titleColor':'#e6edf3','edgeLabelBackground':'#161b22','labelColor':'#e6edf3','transitionColor':'#8b949e','stateLabelColor':'#e6edf3','stateBkg':'#2d333b','compositeBackground':'#161b22','altBackground':'#161b22','noteBkgColor':'#2d333b','noteTextColor':'#e6edf3','attributeBackgroundColorOdd':'#2d333b','attributeBackgroundColorEven':'#161b22'}}}%%
erDiagram
  QUEUE_ROOT ||--|{ STAGE : contains
  STAGE ||--|{ STATE_DIR : has
  STATE_DIR ||--o{ PAYLOAD : holds
  PAYLOAD ||--o| CDNRUN : "RACHEL and ModuleGaze"
  PAYLOAD ||--o| OC4DKEY : "OC4DAssessments"
  PAYLOAD ||--o| S3RECEIPT : "completed only"
  QUEUE_ROOT {
    string path "00_DATA/00_UPLOAD_QUEUE"
    string lock ".automation.lock"
    string markers ".last_harvest_ok .last_upload_ok"
  }
  STAGE {
    string name "RACHEL ModuleGaze OC4DAssessments"
  }
  STATE_DIR {
    string name "pending uploading completed failed"
  }
  CDNRUN {
    string line1 "processed run folder name"
  }
  OC4DKEY {
    string line1 "S3 key"
    string line2 "result id or empty"
    string line3 "scheme delivery version"
  }
  S3RECEIPT {
    string line1 "sha256"
    string line2 "S3 key"
    string line3 "version"
    string line4 "bucket"
  }
```
<!-- Sources: scripts/data/lib/s3_helpers.sh:8-9, scripts/data/lib/s3_helpers.sh:132-148, scripts/data/lib/cleanup_helpers.sh:45-56, scripts/data/lib/oc4d_assessment_helpers.sh:276-289, scripts/data/automation/verify_s3_cleanup.py:131-143 -->

`.cdnrun` holds the name of the processed folder to delete after upload. It is written only if the name passes the strict run-folder regex ([scripts/data/lib/cleanup_helpers.sh:45-56](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/cleanup_helpers.sh#L45-L56)). `.s3receipt` is written by the verifier, not by the uploader (below).

## Manual upload menu

`scripts/data/upload/main.sh` offers eight options ([scripts/data/upload/main.sh:21-66](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/upload/main.sh#L21-L66)):

| Option | Script | Behaviour |
|---|---|---|
| 1 | `upload.sh` | Pick a processed folder, enter location and month, upload one RACHEL CSV |
| 2 | `modulegaze.sh` | Same flow for ModuleGaze |
| 3 | `oc4d_assessments.sh` | Run the assessment processor and upload ([Assessments](./assessments.md#manual-runs)) |
| 4 | `automation/flush_queue.sh` | Force-flush every queue now |
| 5 | `configure.sh` | `aws configure` |
| 6 | `s3_bucket.sh` | Change the bucket hard-coded in `upload.sh` |
| 7, 8 | `data/main.sh`, `exit.sh` | Go back, exit |

### `upload.sh` and `modulegaze.sh`

Flow ([scripts/data/upload/upload.sh:19-94](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/upload/upload.sh#L19-L94)):

1. List `00_DATA/00_PROCESSED/*log*`, prompt for a folder, device location, and a month 1 to 12.
2. Copy `summary.csv` to `summary_copy.csv` and run `process_csv.py`, which keeps rows whose `Access Date` month matches, writes `{location}_{MM}_{year}_{suffix}.csv`, and prints the latest year ([scripts/data/upload/process_csv.py:16-86](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/upload/process_csv.py#L16-L86)).
3. Prompt for an S3 subfolder discovered with `aws s3 ls` (`pick_s3_subfolder_select`).
4. `aws s3 cp` to `{bucket}/{subfolder}/RACHEL/{location}_{MM}_{year}_access_logs.csv`. On success the processed folder is removed.

Differences from the automatic path that are easy to trip over:

| Aspect | Automatic | Manual `upload.sh` | Manual `modulegaze.sh` |
|---|---|---|---|
| Bucket | `S3_BUCKET` from `automation.conf` | **hard-coded** `s3://rachel-upload-test` ([upload.sh:10](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/upload/upload.sh#L10)), editable via menu option 6 | `S3_BUCKET` from conf, falling back to the same test bucket ([modulegaze.sh:11-15](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/upload/modulegaze.sh#L11-L15)) |
| Subfolder | `S3_SUBFOLDER` | chosen interactively | chosen interactively |
| Per-device subfolder | `RACHEL_SUBFOLDER` / `MODULEGAZE_SUBFOLDER` | none | none |
| Time window | schedule filter | one calendar month | one calendar month |
| File name | `{location}_{stamp}_{suffix}.csv` | `{location}_{MM}_{year}_access_logs.csv` | `{location}_{MM}_{year}_modulegaze_logs.csv` |
| Retry | queue and timer | none | none |
| AWS timeouts | `background_aws_upload` | plain `aws s3 cp` | plain `aws s3 cp` |

If the selected prefix is empty the key is `{bucket}/ModuleGaze/{file}` ([scripts/data/upload/modulegaze.sh:87-91](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/upload/modulegaze.sh#L87-L91)).

`s3_bucket.sh` edits `s3_bucket=` in `upload.sh` itself with `sudo sed -i`, so the "setting" lives in a tracked source file ([scripts/data/upload/s3_bucket.sh:11-24](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/upload/s3_bucket.sh#L11-L24)).

### `flush_queue.sh`

Sources `automation.conf`, exports `FORCE_UPLOAD=1` and `CDN_AUTO_PROCESSED_ROOT`, counts pending items across the three stages, and calls the same `flush_all_queues` as the dispatcher, ignoring the upload window ([scripts/data/automation/flush_queue.sh:37-60](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/flush_queue.sh#L37-L60)). It does not check internet or memory itself; failures just leave items pending and exit 1.

## OC4D queue specifics

Assessment files use `flush_oc4d_queue` rather than `flush_queue_dir` ([scripts/data/lib/oc4d_assessment_helpers.sh:294-351](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L294-L351)):

- Files are `*.json` then `*.csv` in `pending/`, so subject JSON goes before the scheme CSV.
- A file with no `.oc4dkey` sidecar is left in place and counted as failure.
- The key is read from sidecar line 1 and `validate_oc4d_upload_key` must accept it.
- The destination is `s3://{oc4d_bucket_name}/{key}`, where `oc4d_bucket_name` strips `s3://` and any path from `OC4D_BUCKET` ([scripts/data/lib/oc4d_assessment_helpers.sh:24-29](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L24-L29)).
- On success it records the result id in `uploaded-state.json`, then moves the item to `completed/`.

## Verified local cleanup

Disk on a Pi is small, so a separate job deletes local files only when S3 holds a byte-identical copy. It is installed by `install-safeguards.sh` as `cdn-auto-s3-verified-cleanup.timer` (3 minutes after boot, then 6 hours after each run) with `Nice=15`, `CPUQuota=20%` and `MemoryMax=256M`. The same script limits the AWS CLI profile to `s3.max_bandwidth=1MB/s` and `s3.max_concurrent_requests=2` ([scripts/data/automation/install-safeguards.sh:14-48](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install-safeguards.sh#L14-L48)). `background-cleanup.sh` exits quietly if background memory headroom is missing, then sources the conf with `set -a` so the Python sees `S3_BUCKET` and friends, then runs `verify_s3_cleanup.py` ([scripts/data/automation/background-cleanup.sh:1-15](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/background-cleanup.sh#L1-L15)).

`verify_s3_cleanup.py` ([scripts/data/automation/verify_s3_cleanup.py:155-216](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/verify_s3_cleanup.py#L155-L216)):

1. Candidates: every `.csv` / `.json` in `completed`, `pending` and `failed` of all three stages, plus `*_access_logs.csv` and `*_modulegaze_logs.csv` directly under `00_PROCESSED/*/`.
2. For each, rebuild the S3 key the uploader would have used (including `RACHEL_SUBFOLDER` / `MODULEGAZE_SUBFOLDER`; for OC4D, the sidecar's first line and `OC4D_BUCKET`).
3. `head-object`: sizes must match; `get-object --if-match ETag` is streamed through SHA-256 at 256 KiB/s; the local file is hashed and compared ([scripts/data/automation/verify_s3_cleanup.py:86-115](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/verify_s3_cleanup.py#L86-L115)).
4. On a match, write a `delete_authorized` audit line, then delete under a non-blocking `flock` on `.automation.lock`, re-checking the file fingerprint (device, inode, size, mtime) first ([scripts/data/automation/verify_s3_cleanup.py:118-152](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/verify_s3_cleanup.py#L118-L152)).
5. For an OC4D payload, write `completed/{name}.s3receipt` (hash, key, version, bucket) **before** unlinking, so `queue_oc4d_one` can recognise the same payload on a later harvest.

Audit lines go to `/home/pi/cdn-auto-backups/s3-verified-cleanup-{stamp}.jsonl`. The script is written for the `pi` user: the data root and audit path are the literals `/home/pi/cdn-auto/00_DATA` and `/home/pi/cdn-auto-backups` ([scripts/data/automation/verify_s3_cleanup.py:156-158](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/verify_s3_cleanup.py#L156-L158)).

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#2d333b','primaryTextColor':'#e6edf3','primaryBorderColor':'#6d5dfc','lineColor':'#8b949e','secondaryColor':'#161b22','tertiaryColor':'#161b22','background':'#161b22','mainBkg':'#2d333b','nodeBorder':'#6d5dfc','actorBkg':'#2d333b','actorBorder':'#6d5dfc','actorTextColor':'#e6edf3','actorLineColor':'#8b949e','signalColor':'#8b949e','signalTextColor':'#e6edf3','noteBkgColor':'#2d333b','noteTextColor':'#e6edf3','noteBorderColor':'#30363d','activationBkgColor':'#30363d','sequenceNumberColor':'#e6edf3','loopTextColor':'#e6edf3','labelBoxBkgColor':'#2d333b','labelBoxBorderColor':'#30363d','labelTextColor':'#e6edf3'}}}%%
sequenceDiagram
  autonumber
  participant T as cleanup timer
  participant V as verify_s3_cleanup.py
  participant A as audit jsonl
  participant S as S3
  participant L as queue lock
  participant F as local file
  T->>V: background-cleanup.sh
  V->>S: head-object key
  S-->>V: size and ETag
  V->>S: get-object If-Match ETag, throttled
  S-->>V: bytes for sha256
  V->>F: sha256 of local file
  V->>A: delete_authorized
  V->>L: flock non-blocking
  L-->>V: acquired
  V->>F: write s3receipt for OC4D, unlink, drop sidecars
  V->>A: deleted_verified
```
<!-- Sources: scripts/data/automation/verify_s3_cleanup.py:86-216, scripts/data/automation/install-safeguards.sh:17-50, scripts/data/automation/background-cleanup.sh:1-15 -->

## Cloud ingest reality

cdn-auto only writes objects; it never confirms that the cloud processed them. What happens next is defined in the sibling `oc4d` repository. The following was verified against a local checkout at `C:\Users\llewe\Documents\00-CODES\oc4d` (HEAD `8482daae`, 2026-12-03), and may drift:

| Key shape | Handled by | Result |
|---|---|---|
| `{org}/MarkingSchemes/{assessmentId}/...` (4+ segments) | `ingestMarkingSchemeObject` | Reads `pi-sync-subject.json` and the CSV; `.csv` and `pi-sync-subject.json` both trigger scheme ingest |
| `{org}/Assessments/{studentId}/{assessmentId}/{file}.csv` (4+ segments) | `ingestStudentAssessmentCsv` | Student files table; `unassigned` rows are redirected to a matched student via a copy and delete |
| `{org}/StudentReports/...` (4+ segments) | `ingestStudentReportFile` | Student report files |
| `{org}/RACHEL/...` | usage summariser | Streamed aggregate per day; a student subfolder (`parts.length >= 4`) becomes a synthetic user |
| `{org}/ModuleGaze/...` | `summarizeModuleGazeFromS3` | Per-day maps saved to DynamoDB; a leaf named `summary.csv` is skipped |
| fewer than 3 path segments | handler | warned and skipped |
| unknown second segment | handler | warned and skipped |

Evidence (sibling checkout, `oc4d/workspaces/infra/lib/lambda/csv-report-generator-triggered.ts`): segment routing at lines 1322-1345, report-type normalisation at 971-981, scheme ingest at 420-445 and 560-570, assessment ingest at 688-730, ModuleGaze at 1417-1450, RACHEL student subfolder at 1485-1490. The bucket trigger is `OBJECT_CREATED` on `oc4d-csv-report-generator-triggered-lambda` (`oc4d/workspaces/infra/lib/oc4d-stack.ts` around lines 677-690).

Consequences for the Pi:

- An **empty `S3_SUBFOLDER`** produces keys like `RACHEL/file.csv` or `ModuleGaze/file.csv`, which have only two segments and are skipped by the cloud handler. For cloud dashboards, `S3_SUBFOLDER` must be the organisation name.
- ModuleGaze rows are saved per day and overwritten by each file, which is why the near-realtime window always starts at midnight (see [Collection and Processing](./collection-and-processing.md#schedule-filtering)).
- Assessments, schemes and student reports **are** ingested by this Lambda today, but only when they land in the bucket the Lambda watches. `OC4D_BUCKET` defaults to `oc4d-raw-reports`; for RACHEL usage data to appear the objects must land in the bucket the Lambda is wired to; `docs/DEVELOPER-WIKI.md` §14 says that is `oc4d-raw-reports`, so `S3_BUCKET` must point there.

> **Canonical summary:** [DEVELOPER-WIKI §14](../../DEVELOPER-WIKI.md#14-cloud-ingest-verified-against-oc4d) was updated 2026-03-03 to match this sibling `oc4d` checkout (ModuleGaze + Assessments + MarkingSchemes ingest).

## Troubleshooting pointers

| Symptom | First thing to check |
|---|---|
| Pending files never leave | `.last_dispatch_*` markers; `UPLOAD_WINDOW`; MemAvailable under 384 MiB; `has_internet` |
| `[queue] Refusing to queue ...` | file over `CDN_AUTO_MAX_QUEUE_FILE_BYTES`; look for a corrupt summary |
| Same file keeps reappearing | key is stable per schedule bucket; `completed/` contains it, queue skips it |
| Upload OK but nothing in dashboard | key has fewer than 3 segments (empty `S3_SUBFOLDER`), or wrong bucket |
| Manual upload landed in a test bucket | `upload.sh` hard-codes `rachel-upload-test`; use option 6 or the automatic path |

More in [Troubleshooting](../06-operations/troubleshooting.md).

## Related Pages

- [Collection and Processing](./collection-and-processing.md): where the queued CSV comes from
- [Assessments](./assessments.md): the OC4D stage and its keys
- [automation.conf reference](../04-configuration/automation-conf.md): `S3_*`, `UPLOAD_WINDOW`, `OC4D_BUCKET`
- [External Systems](../05-integrations/external-systems.md): S3, Lambda, sibling repos
- [Queue protocol](../02-architecture/queue-protocol.md)
- [Harvest and dispatch](../02-architecture/harvest-dispatch.md)
- [Systemd and scheduling](../06-operations/systemd-and-scheduling.md)
- [Troubleshooting](../06-operations/troubleshooting.md)

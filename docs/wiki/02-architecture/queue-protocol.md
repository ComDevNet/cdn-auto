---
title: "Queue Protocol"
description: "The on-disk upload queue that decouples harvest from dispatch: directory layout, state machine, sidecar files, deduplication, crash recovery and S3 receipts."
---

# Queue Protocol

## Why a file-based queue

The Pi can lose power at any instant, so any in-memory hand-off between "I produced a CSV" and "S3 has the CSV" is unsafe. `cdn-auto` instead treats **directories as states** and **`mv` as the transition**. Because `mv` within one filesystem is an atomic rename, an interrupted run leaves every file in exactly one state folder, and the next run can recover deterministically ([scripts/data/lib/s3_helpers.sh:131-148](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L131-L148), [scripts/data/lib/s3_helpers.sh:182-206](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L182-L206)).

The queue is implemented in two bash libraries that are sourced into `runner.sh`:

| Library | Owns | Source |
|---------|------|--------|
| `s3_helpers.sh` | Layout, FSM, markers, RACHEL and ModuleGaze enqueue/flush, upload window | [scripts/data/lib/s3_helpers.sh:8-458](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L8-L458) |
| `oc4d_assessment_helpers.sh` | OC4D key builder and validator, enqueue with `.oc4dkey` sidecar, flush, uploaded-id state | [scripts/data/lib/oc4d_assessment_helpers.sh:72-351](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L72-L351) |
| `cleanup_helpers.sh` | `.cdnrun` sidecar and processed-folder cleanup | [scripts/data/lib/cleanup_helpers.sh:45-70](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/cleanup_helpers.sh#L45-L70) |
| `resilience_helpers.sh` | Time-bounded `aws s3 cp` used by both flush paths | [scripts/data/lib/resilience_helpers.sh:84-92](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L84-L92) |

## Layout

```text
00_DATA/00_UPLOAD_QUEUE/
├── .automation.lock                 flock target (wrappers + verified cleanup)
├── .last_harvest_ok  .last_upload_ok  .last_dispatch_*  .last_harvest_*   markers
├── RACHEL/{pending,uploading,completed,failed}/
├── ModuleGaze/{pending,uploading,completed,failed}/
└── OC4DAssessments/{pending,uploading,completed,failed}/
```

The stage and state names are two bash arrays ([scripts/data/lib/s3_helpers.sh:8-9](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L8-L9)); path helpers compose them as `{root}/{stage}/{state}` ([scripts/data/lib/s3_helpers.sh:98-103](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L98-L103)). The runner places the queue at `$PROJECT_ROOT/00_DATA/00_UPLOAD_QUEUE` ([scripts/data/automation/runner.sh:98-102](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L98-L102)); `00_DATA` is gitignored ([.gitignore:1](https://github.com/ComDevNet/cdn-auto/blob/main/.gitignore#L1)).

## State machine

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#2d333b','primaryBorderColor':'#6d5dfc','primaryTextColor':'#e6edf3','lineColor':'#8b949e','secondaryColor':'#161b22','tertiaryColor':'#161b22','noteBkgColor':'#161b22','noteTextColor':'#e6edf3','noteBorderColor':'#30363d'}}}%%
stateDiagram-v2
  [*] --> pending: queue_one / queue_oc4d_one
  pending --> uploading: _queue_move_item at flush start
  uploading --> completed: upload ok
  uploading --> pending: upload failed
  uploading --> pending: crash recovery in prepare_queue_dirs
  failed --> pending: crash recovery in prepare_queue_dirs
  pending --> pending: newer payload replaces older twin
  completed --> [*]: deleted only by verified S3 cleanup
  note right of failed
    No code path in the lib helpers
    writes here. It is only drained.
  end note
```

<!-- Sources: scripts/data/lib/s3_helpers.sh:131-148, scripts/data/lib/s3_helpers.sh:183-206, scripts/data/lib/s3_helpers.sh:383-429, scripts/data/lib/oc4d_assessment_helpers.sh:294-351, scripts/data/automation/verify_s3_cleanup.py:117-150 -->

| Transition | Trigger | Implementation | Source |
|------------|---------|----------------|--------|
| → `pending` | Harvest finishes a CSV/JSON | `queue_one` (RACHEL, ModuleGaze), `queue_oc4d_one` (OC4D) | [scripts/data/lib/s3_helpers.sh:280-335](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L280-L335), [scripts/data/lib/oc4d_assessment_helpers.sh:204-292](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L204-L292) |
| `pending` → `uploading` | Flush picks the file | `_queue_move_item` | [scripts/data/lib/s3_helpers.sh:411-414](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L411-L414), [scripts/data/lib/oc4d_assessment_helpers.sh:323-329](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L323-L329) |
| `uploading` → `completed` | `aws s3 cp` exits 0 | After optional processed-folder cleanup (RACHEL/ModuleGaze) or `record_oc4d_uploaded_id` (OC4D) | [scripts/data/lib/s3_helpers.sh:415-420](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L415-L420), [scripts/data/lib/oc4d_assessment_helpers.sh:334-340](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L334-L340) |
| `uploading` → `pending` | Upload failed | Move back, set `failed=1` | [scripts/data/lib/s3_helpers.sh:421-424](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L421-L424), [scripts/data/lib/oc4d_assessment_helpers.sh:341-347](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L341-L347) |
| `uploading`/`failed` → `pending` | Any call to `prepare_queue_dirs` | `_recover_uploading_queue` | [scripts/data/lib/s3_helpers.sh:183-206](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L183-L206) |
| `completed` → deleted | Independent timer, after byte-identical S3 check | `verify_s3_cleanup.py` | [scripts/data/automation/verify_s3_cleanup.py:117-150](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/verify_s3_cleanup.py#L117-L150) |

> **Divergence from the repo wiki.** `docs/DEVELOPER-WIKI.md` describes `failed/` as "reserved" and recovery as `uploading/*` → `pending/` only ([docs/DEVELOPER-WIKI.md:506-519](https://github.com/ComDevNet/cdn-auto/blob/main/docs/DEVELOPER-WIKI.md#L506-L519)). The code also drains `failed/` into `pending/` ([scripts/data/lib/s3_helpers.sh:190](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L190)), and a test seeds `RACHEL/failed/legacy.csv` to prove it ([scripts/data/lib/test_resilience.sh:33-37](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_resilience.sh#L33-L37)). In the files read for this page, no code writes into `failed/`; writers elsewhere in the repo are [Unverified].

## Crash recovery and housekeeping

`prepare_queue_dirs` is the single entry point for self-healing and is called from `runner.sh` at startup, from `queue_one`, `queue_oc4d_one`, `flush_all_queues` and `flush_queue.sh` ([scripts/data/automation/runner.sh:102](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L102), [scripts/data/lib/s3_helpers.sh:287](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L287), [scripts/data/lib/s3_helpers.sh:436](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L436), [scripts/data/automation/flush_queue.sh:38](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/flush_queue.sh#L38)). In order it:

1. Creates every `{stage}/{state}` directory.
2. Migrates legacy layouts: root-level `*.csv` → `RACHEL/pending`, and flat `*.csv`/`*.json` inside a stage folder → that stage's `pending` ([scripts/data/lib/s3_helpers.sh:150-181](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L150-L181)).
3. Deletes interrupted copy temp files named `.*.tmp.*` ([scripts/data/lib/s3_helpers.sh:215-225](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L215-L225)).
4. Moves everything in `uploading/` and `failed/` back to `pending/`, **unless** a same-named file already exists in `pending/` or `completed/`, in which case it is left in place with a `[queue][warn]` and never overwritten ([scripts/data/lib/s3_helpers.sh:193-204](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L193-L204)).

The ordering matters: temp cleanup runs *before* recovery so a half-written temp is never promoted.

## Enqueue paths

### RACHEL and ModuleGaze: `queue_one`

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#2d333b','primaryBorderColor':'#6d5dfc','primaryTextColor':'#e6edf3','lineColor':'#8b949e','secondaryColor':'#161b22','tertiaryColor':'#161b22','clusterBkg':'#161b22','clusterBorder':'#30363d','edgeLabelBackground':'#161b22'}}}%%
flowchart TD
  S(["queue_one file stage run_name"]) --> P["prepare_queue_dirs"]
  P --> Z{"size over CDN_AUTO_MAX_QUEUE_FILE_BYTES<br>default 100 MiB?"}
  Z -->|"yes"| ZD["log error, delete source,<br>cleanup processed folder, return 1"]
  Z -->|"no"| C{"same basename in completed?"}
  C -->|"yes"| CS["skip, cleanup processed folder, return 0"]
  C -->|"no"| U{"same basename in uploading?"}
  U -->|"yes"| US["skip, cleanup processed folder, return 0"]
  U -->|"no"| F["remove failed twin and its .cdnrun"]
  F --> CP["cp to .base.tmp.PID, then cmp -s verify"]
  CP -->|"mismatch"| CE["remove temp, keep processed data, return 1"]
  CP -->|"ok"| MV["mv -f temp over pending/base"]
  MV --> SC{"stage is RACHEL or ModuleGaze<br>and run_name given?"}
  SC -->|"yes"| W["write .cdnrun sidecar<br>then cleanup processed folder"]
  SC -->|"no"| L["log queued"]
  W --> L

  style ZD fill:#2d333b,stroke:#6d5dfc,color:#e6edf3
  style CE fill:#2d333b,stroke:#6d5dfc,color:#e6edf3
```

<!-- Sources: scripts/data/lib/s3_helpers.sh:280-335, scripts/data/lib/cleanup_helpers.sh:49-56 -->

Notable behaviours, all in [scripts/data/lib/s3_helpers.sh:280-335](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L280-L335):

- **Oversize guard**: payloads above `CDN_AUTO_MAX_QUEUE_FILE_BYTES` (default 104 857 600) are deleted instead of queued. The comment cites an "exponential re-import blowup" and treats multi-GiB CSVs as corrupt (lines 292-302).
- **Dedup is by basename only** for these two stages: a completed or uploading file with the same name blocks re-enqueue (lines 304-313). The filename already encodes the window stamp, so a changed payload within the same window is silently skipped once it completes. That interaction is an inference from the code; [Unverified] against production behaviour.
- **Verified copy**: the temp copy must `cmp` equal to the source before the atomic `mv` (lines 318-326).
- The processed run folder is removed only once the queue copy is verified, because the queue copy then survives offline periods (lines 327-332).

### OC4D assessments: `queue_oc4d_one`

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#2d333b','primaryBorderColor':'#6d5dfc','primaryTextColor':'#e6edf3','lineColor':'#8b949e','secondaryColor':'#161b22','tertiaryColor':'#161b22','clusterBkg':'#161b22','clusterBorder':'#30363d','edgeLabelBackground':'#161b22'}}}%%
flowchart TD
  S(["queue_oc4d_one file key result_id"]) --> V{"key contains /MarkingSchemes/ ?"}
  V -->|"yes"| RV["required_version = OC4D_SCHEME_DELIVERY_VERSION"]
  V -->|"no"| RN["required_version empty"]
  RV --> R
  RN --> R{".s3receipt in completed matches<br>sha256, key, bucket, version?"}
  R -->|"yes"| SK1["skip: S3-verified receipt"]
  R -->|"no"| E{"uploading or completed copy<br>identical bytes, same key,<br>same version?"}
  E -->|"yes"| SK2["skip: already delivered"]
  E -->|"no"| PD{"pending copy identical<br>bytes, key, version?"}
  PD -->|"yes"| RF["refresh result_id in sidecar if given<br>skip"]
  PD -->|"no"| WR["cp via temp, mv into pending<br>write .oc4dkey sidecar"]

  style SK1 fill:#2d333b,stroke:#6d5dfc,color:#e6edf3
  style SK2 fill:#2d333b,stroke:#6d5dfc,color:#e6edf3
  style RF fill:#2d333b,stroke:#6d5dfc,color:#e6edf3
```

<!-- Sources: scripts/data/lib/oc4d_assessment_helpers.sh:204-292, scripts/data/automation/verify_s3_cleanup.py:136-143 -->

The OC4D path is stricter than `queue_one` because the same filename can legitimately carry new content (a marking scheme grows richer; a result CSV is rewritten). It compares **bytes** (`cmp -s`), the **S3 key** (sidecar line 1) and, for schemes, the **delivery version** (sidecar line 3) ([scripts/data/lib/oc4d_assessment_helpers.sh:243-253](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L243-L253)). Bumping `OC4D_SCHEME_DELIVERY_VERSION` (default `2`) therefore forces already-completed schemes to be re-queued exactly once ([scripts/data/lib/oc4d_assessment_helpers.sh:7-14](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L7-L14), [scripts/data/lib/test_queue_states.sh:130-142](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_queue_states.sh#L130-L142)).

## Sidecar files

Sidecars travel with their payload: `_queue_move_item` renames `{file}`, `{file}.cdnrun` and `{file}.oc4dkey` together ([scripts/data/lib/s3_helpers.sh:143-146](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L143-L146)). `.s3receipt` is **not** in that list.

| Sidecar | Stage | Content | Written by | Read by | Source |
|---------|-------|---------|-----------|---------|--------|
| `{csv}.cdnrun` | RACHEL, ModuleGaze | One line: normalized processed-run folder name, e.g. `site_logs_2026_10_21`. Must match `^[A-Za-z0-9_-]+_(modulegaze_)?logs_YYYY_MM_DD$` and not be a reserved folder | `write_queue_run_sidecar` in `queue_one` | `cleanup_processed_for_uploaded_csv` after upload | [scripts/data/lib/cleanup_helpers.sh:3-8](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/cleanup_helpers.sh#L3-L8), [scripts/data/lib/cleanup_helpers.sh:18-35](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/cleanup_helpers.sh#L18-L35), [scripts/data/lib/cleanup_helpers.sh:49-56](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/cleanup_helpers.sh#L49-L56) |
| `{file}.oc4dkey` | OC4DAssessments | Line 1 S3 key; line 2 optional `result_id`; line 3 optional scheme delivery version (a blank line 2 is inserted when only line 3 exists) | `queue_oc4d_one` | `flush_oc4d_queue`, dedup checks, verified cleanup | [scripts/data/lib/oc4d_assessment_helpers.sh:280-289](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L280-L289), [scripts/data/lib/oc4d_assessment_helpers.sh:331-333](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L331-L333) |
| `{file}.s3receipt` | OC4DAssessments (in `completed/`) | Four lines: sha256, S3 key, scheme version, bucket | `verify_s3_cleanup.py` just before deleting a verified payload | `queue_oc4d_one` | [scripts/data/automation/verify_s3_cleanup.py:136-143](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/verify_s3_cleanup.py#L136-L143), [scripts/data/lib/oc4d_assessment_helpers.sh:226-238](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L226-L238) |

The receipt closes a loop. Once the cleanup job deletes a completed payload, there is no local copy for dedup to compare against; without the receipt, the next harvest would re-queue and re-upload the same assessment. The receipt lets `queue_oc4d_one` skip it only when hash, key, bucket and (for schemes) version all still match ([scripts/data/lib/oc4d_assessment_helpers.sh:226-238](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L226-L238)).

### Entity relationships

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#2d333b','primaryBorderColor':'#6d5dfc','primaryTextColor':'#e6edf3','lineColor':'#8b949e','secondaryColor':'#161b22','tertiaryColor':'#161b22','attributeBackgroundColorOdd':'#2d333b','attributeBackgroundColorEven':'#161b22'}}}%%
erDiagram
  STAGE ||--|{ STATE_DIR : "has four"
  STATE_DIR ||--o{ QUEUE_ITEM : "holds"
  QUEUE_ITEM ||--o| CDNRUN : "RACHEL and ModuleGaze"
  QUEUE_ITEM ||--o| OC4DKEY : "OC4DAssessments"
  QUEUE_ITEM ||--o| S3RECEIPT : "completed OC4D after cleanup"
  OC4DKEY }o--o| UPLOADED_STATE : "result_id recorded on success"
  QUEUE_ROOT ||--o{ MARKER : "dot files"
  QUEUE_ROOT ||--|{ STAGE : "contains"

  STAGE {
    string name "RACHEL, ModuleGaze, OC4DAssessments"
  }
  STATE_DIR {
    string name "pending, uploading, completed, failed"
  }
  QUEUE_ITEM {
    string basename
    string extension "csv or json"
  }
  CDNRUN {
    string run_folder "one line"
  }
  OC4DKEY {
    string s3_key "line 1"
    string result_id "line 2 optional"
    string scheme_version "line 3 optional"
  }
  S3RECEIPT {
    string sha256
    string s3_key
    string version
    string bucket
  }
  UPLOADED_STATE {
    int formatVersion "2"
    string uploadedIds "sorted array"
  }
  MARKER {
    string name "last_upload_ok and others"
  }
```

<!-- Sources: scripts/data/lib/s3_helpers.sh:8-9, scripts/data/lib/s3_helpers.sh:105-129, scripts/data/lib/cleanup_helpers.sh:45-70, scripts/data/lib/oc4d_assessment_helpers.sh:145-179, scripts/data/lib/oc4d_assessment_helpers.sh:280-289, scripts/data/automation/verify_s3_cleanup.py:136-143 -->

## Flush paths

### RACHEL and ModuleGaze: `flush_queue_dir`

- Accepts either a `pending` directory or a legacy stage directory ([scripts/data/lib/s3_helpers.sh:390-400](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L390-L400)).
- Globs **only `*.csv`** ([scripts/data/lib/s3_helpers.sh:404](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L404)). A `.json` placed in `RACHEL/pending` would be counted by `count_queue_state` (which counts `*.csv` and `*.json`, [line 264](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L264)) but never uploaded by this function. [Inference]; no current producer writes JSON to those stages.
- On upload success for RACHEL/ModuleGaze it first removes the processed run folder named in `.cdnrun`, then moves the item to `completed/`, falling back to `rm -f` if even that move fails ([scripts/data/lib/s3_helpers.sh:415-420](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L415-L420)).

### OC4D: `flush_oc4d_queue`

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#2d333b','primaryBorderColor':'#6d5dfc','primaryTextColor':'#e6edf3','lineColor':'#8b949e','actorBkg':'#2d333b','actorBorder':'#6d5dfc','actorTextColor':'#e6edf3','signalColor':'#8b949e','signalTextColor':'#e6edf3','noteBkgColor':'#161b22','noteBorderColor':'#30363d','noteTextColor':'#e6edf3','sequenceNumberColor':'#e6edf3','labelBoxBkgColor':'#2d333b','labelTextColor':'#e6edf3','loopTextColor':'#e6edf3'}}}%%
sequenceDiagram
  autonumber
  participant F as flush_oc4d_queue
  participant P as OC4DAssessments/pending
  participant U as OC4DAssessments/uploading
  participant S as upload_oc4d_one
  participant S3 as S3 OC4D_BUCKET
  participant ST as uploaded-state.json
  participant C as OC4DAssessments/completed

  F->>P: list *.json then *.csv
  loop each file
    F->>P: sidecar .oc4dkey present?
    alt missing sidecar
      F->>F: warn, leave in queue, failed=1
    else present
      F->>U: _queue_move_item (payload + sidecar)
      F->>S: s3_key from sidecar line 1
      S->>S: validate_oc4d_upload_key
      S->>S3: aws s3 cp via background_aws_upload
      alt upload ok
        F->>ST: record_oc4d_uploaded_id (sidecar line 2)
        F->>C: _queue_move_item
      else upload failed
        F->>P: move back to pending, failed=1
      end
    end
  end
```

<!-- Sources: scripts/data/lib/oc4d_assessment_helpers.sh:181-202, scripts/data/lib/oc4d_assessment_helpers.sh:294-351, scripts/data/lib/oc4d_assessment_helpers.sh:145-179 -->

Design points:

| Point | Detail | Source |
|-------|--------|--------|
| JSON before CSV | The glob is `*.json` then `*.csv`, so subject metadata is uploaded before the scheme CSV that depends on it; comment says the cloud handler is also meant to tolerate reversal | [scripts/data/lib/oc4d_assessment_helpers.sh:304-309](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L304-L309) |
| Key validation | Key must look like `{org}/Assessments/{student}/{assessment}/{base}__{ts}.csv` or `{org}/MarkingSchemes/{assessment}/{file}.csv` or `.json` | [scripts/data/lib/oc4d_assessment_helpers.sh:88-124](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L88-L124) |
| State-on-success | `record_oc4d_uploaded_id` writes `{formatVersion: 2, uploadedIds: [...]}` via temp file + replace, only after a successful upload | [scripts/data/lib/oc4d_assessment_helpers.sh:144-179](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L144-L179), [scripts/data/lib/oc4d_assessment_helpers.sh:334-336](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L334-L336) |
| Bucket | `OC4D_BUCKET` accepts a bare name or `s3://…`; default `oc4d-raw-reports` | [scripts/data/lib/oc4d_assessment_helpers.sh:24-29](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L24-L29) |
| Key builder | `build_oc4d_assessment_key parentOrg studentId assessmentId base isoTs`; segments are sanitized, base is lower-cased and slugified, `:` in the timestamp becomes `-` | [scripts/data/lib/oc4d_assessment_helpers.sh:55-86](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L55-L86) |

## Retention

Age alone never deletes queue payloads. `purge_completed_queue` is a deliberate no-op ([scripts/data/lib/s3_helpers.sh:208-212](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L208-L212)) and `QUEUE_COMPLETED_RETENTION_DAYS=7` is declared but not consumed by it ([scripts/data/lib/s3_helpers.sh:10-11](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L10-L11)). Deletion is delegated to `cdn-auto-s3-verified-cleanup.timer`, which runs `background-cleanup.sh` → `verify_s3_cleanup.py` ([scripts/data/automation/install-safeguards.sh:17-48](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install-safeguards.sh#L17-L48), [scripts/data/automation/background-cleanup.sh:15](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/background-cleanup.sh#L15)). Each candidate:

1. Is selected from the `completed`, `pending` and `failed` folders of all three stages, `.csv`/`.json` only ([scripts/data/automation/verify_s3_cleanup.py:165-171](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/verify_s3_cleanup.py#L165-L171)); then hashes the local file and the S3 object in streaming chunks and compares them ([scripts/data/automation/verify_s3_cleanup.py:100-111](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/verify_s3_cleanup.py#L100-L111)).
2. Aborts if the file's fingerprint changed during verification.
3. Takes a non-blocking `flock` on the queue lock (`retained_queue_busy` otherwise).
4. Refuses symlinks, paths escaping the root, items in `uploading/`, and OC4D items whose sidecar key no longer matches.
5. Writes the `.s3receipt` for OC4D items, then deletes the payload and its `.cdnrun`/`.oc4dkey` sidecars ([scripts/data/automation/verify_s3_cleanup.py:119-150](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/verify_s3_cleanup.py#L119-L150)).

The job is also memory-gated and exits quietly when `background_memory_ready` is false ([scripts/data/automation/background-cleanup.sh:8](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/background-cleanup.sh#L8)).

## Markers

| Marker | Helper | Source |
|--------|--------|--------|
| Path rule | `{queue_root}/.{name}` | [scripts/data/lib/s3_helpers.sh:105-109](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L105-L109) |
| Write | `write_queue_marker` (ISO-8601 default value, temp + `mv -f`) | [scripts/data/lib/s3_helpers.sh:111-120](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L111-L120) |
| Read | `read_queue_marker` strips CR/LF; returns 1 if absent | [scripts/data/lib/s3_helpers.sh:122-129](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L122-L129) |

The full list of marker names and when each is written is in [Harvest and Dispatch](harvest-dispatch.md#markers-written-by-each-mode).

## Tests that pin this behaviour

| Test | Covers | Source |
|------|--------|--------|
| `test_queue_states.sh` | Directory creation, legacy migration, replace-pending, skip-after-completed, uploading recovery, window/FORCE, marker read, scheme versioning | [scripts/data/lib/test_queue_states.sh:58-142](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_queue_states.sh#L58-L142) |
| `test_resilience.sh` | `uploading`/`failed` recovery, `.cdnrun` sidecar, S3 receipt skip | [scripts/data/lib/test_resilience.sh:12-37](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_resilience.sh#L12-L37), [scripts/data/lib/test_resilience.sh:81](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_resilience.sh#L81) |
| `test_cleanup_routes.sh` | Processed-folder cleanup after verified queue copy | [scripts/data/lib/test_cleanup_routes.sh:89](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_cleanup_routes.sh#L89) |

## References

- [scripts/data/lib/s3_helpers.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh)
- [scripts/data/lib/oc4d_assessment_helpers.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh)
- [scripts/data/lib/cleanup_helpers.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/cleanup_helpers.sh)
- [scripts/data/lib/resilience_helpers.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh)
- [scripts/data/automation/verify_s3_cleanup.py](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/verify_s3_cleanup.py)
- [scripts/data/automation/runner.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh)
- [docs/DEVELOPER-WIKI.md §8](https://github.com/ComDevNet/cdn-auto/blob/main/docs/DEVELOPER-WIKI.md#L488-L547)

## Related Pages

| Page | Relationship |
|------|-------------|
| [System Overview](system-overview.md) | Context: why a queue sits between harvest and dispatch |
| [Harvest and Dispatch](harvest-dispatch.md) | Who writes into and drains the queue, and when |
| [Repository Structure](repository-structure.md) | Where the lib helpers and `00_DATA` live |
| [Collection and Processing](../03-data-pipeline/collection-and-processing.md) | Producers of RACHEL and ModuleGaze CSVs |
| [OC4D Assessments](../03-data-pipeline/assessments.md) | Producer of assessment CSVs, manifests and keys |
| [Operations Runbooks](../06-operations/runbooks.md) | Storage-blowup repair and queue flush procedures |
| [Upload and S3](../03-data-pipeline/upload-and-s3.md) | Key contracts for items leaving the queue |
| [Testing Guide](../07-testing/testing-guide.md) | How to run the queue test suites |
| [Troubleshooting](../06-operations/troubleshooting.md) | Inspecting stuck `pending/` or `uploading/` items |
| [Contributor Guide](../onboarding/contributor-guide.md) | Running the queue tests before a PR |

---
title: "automation.conf Reference"
description: "Every key in config/automation.conf: what configure.sh writes, the defaults the runner applies, which keys actually reach the Python processors, and known gaps"
---

# automation.conf Reference

`config/automation.conf` is a plain shell fragment of `KEY="value"` lines. There is no parser: every consumer runs `source` on it. That has three consequences that explain most surprises below:

- Keys are **shell variables, not environment variables**, unless a script exports or forwards them.
- A key that is not in the file takes the **default of whichever script reads it**, and those defaults live in several places.
- Anything you add by hand is silently dropped the next time you run **Configure** (see [Gotchas](#gotchas)).

The file is gitignored, written by `scripts/data/automation/configure.sh`, owned by the service user (normally `pi`) with mode `600` ([config/README.md:3](https://github.com/ComDevNet/cdn-auto/blob/main/config/README.md#L3), [config/README.md:11-15](https://github.com/ComDevNet/cdn-auto/blob/main/config/README.md#L11-L15), [scripts/data/automation/configure.sh:472-474](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L472-L474)).

## How the file is loaded

| Consumer | How it loads | Notes |
|---|---|---|
| `runner.sh` (harvest, dispatch) | `source` directly; if unreadable, `sudo cat` into a `/tmp` copy and source that | Exits 1 if neither works. Then applies defaults to each key ([scripts/data/automation/runner.sh:22-96](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L22-L96)) |
| `flush_queue.sh` | same direct-or-sudo pattern | Only `UPLOAD_WINDOW` gets a default; it also forces `FORCE_UPLOAD=1` ([scripts/data/automation/flush_queue.sh:14-42](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/flush_queue.sh#L14-L42)) |
| `background-cleanup.sh` | `set -a; source; set +a` | The only loader that **exports** every key, so `verify_s3_cleanup.py` can read `S3_BUCKET` ([scripts/data/automation/background-cleanup.sh:9-11](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/background-cleanup.sh#L9-L11)) |
| `configure.sh` | `source` if present, then defaults for each prompt key | Re-seeds the menus from the existing values ([scripts/data/automation/configure.sh:213-245](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L213-L245)) |
| Manual upload scripts | `source` if the file exists | `modulegaze.sh`, `oc4d_assessments.sh`, `oc4d_assessments_once.sh` |
| `status.sh` | reads lines with `awk`, does not execute them | Shows `AWS_PROFILE`, `AWS_REGION` and others ([scripts/data/automation/status.sh:104-105](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/status.sh#L104-L105)) |

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#2d333b','primaryTextColor':'#e6edf3','primaryBorderColor':'#6d5dfc','lineColor':'#8b949e','secondaryColor':'#161b22','tertiaryColor':'#161b22','background':'#161b22','mainBkg':'#2d333b','nodeBorder':'#6d5dfc','clusterBkg':'#161b22','clusterBorder':'#30363d','titleColor':'#e6edf3','edgeLabelBackground':'#161b22','labelColor':'#e6edf3','transitionColor':'#8b949e','stateLabelColor':'#e6edf3','stateBkg':'#2d333b','compositeBackground':'#161b22','altBackground':'#161b22','noteBkgColor':'#2d333b','noteTextColor':'#e6edf3','attributeBackgroundColorOdd':'#2d333b','attributeBackgroundColorEven':'#161b22'}}}%%
flowchart LR
  cfg["configure.sh"]
  conf["config/automation.conf"]
  runner["runner.sh"]
  flush["flush_queue.sh"]
  clean["background-cleanup.sh"]
  man["manual upload scripts"]
  fwd["explicit VAR=value env forwarding"]
  asm["assessment.py"]
  mg["modulegaze.py"]
  ver["verify_s3_cleanup.py"]
  helpers["s3_helpers.sh and oc4d helpers as shell vars"]
  cfg -->|"rewrites whole file"| conf
  conf -->|"source"| runner
  conf -->|"source"| flush
  conf -->|"set -a source"| clean
  conf -->|"source"| man
  runner --> helpers
  runner --> fwd
  man --> fwd
  fwd --> asm
  fwd --> mg
  clean -->|"exported"| ver
  classDef n fill:#2d333b,stroke:#6d5dfc,color:#e6edf3
  classDef d fill:#161b22,stroke:#30363d,color:#8b949e
  class cfg,runner,flush,clean,man,asm,mg,ver n
  class conf,fwd,helpers d
```
<!-- Sources: scripts/data/automation/runner.sh:22-96, scripts/data/automation/runner.sh:281-283, scripts/data/automation/runner.sh:331-355, scripts/data/automation/background-cleanup.sh:9-11, scripts/data/automation/configure.sh:437-475 -->

## Key reference

"Written" means `configure.sh` puts the key in the file ([scripts/data/automation/configure.sh:439-471](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L439-L471)). "Default" is the value the runner applies when the key is missing ([scripts/data/automation/runner.sh:48-96](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L48-L96)).

### Device and log source

| Key | Default | Written | Meaning |
|---|---|---|---|
| `SERVER_VERSION` | `v2` | yes | Log flavor. `v1`/`v4` Apache, `v2`/`v5` OC4D or Castle, `v3`/`dhub`/`d-hub` D-Hub, `v6` OC4D with module paths. The menu stores `v4`→`v1`, `v5`→`v2`, `dhub`→`v3` ([configure.sh:256-261](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L256-L261)) |
| `PYTHON_SCRIPT` | `oc4d` | yes | Only read when `SERVER_VERSION=v2`: `oc4d` → `logv2.py`, `cape_coast_d` → `castle.py` ([runner.sh:178-195](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L178-L195)). Configure forces it to `oc4d` for every other version |
| `DEVICE_LOCATION` | `device` | yes | Used in run folder names and CSV file names. Validated by configure as `[A-Za-z0-9_-]{2,64}` ([configure.sh:85](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L85)). Folder names that do not match the strict run-folder regex are never auto-deleted |

### S3 destination (usage logs)

| Key | Default | Written | Meaning |
|---|---|---|---|
| `S3_BUCKET` | `s3://example-bucket` | yes | RACHEL and ModuleGaze bucket. The default is a placeholder, not a working bucket |
| `S3_SUBFOLDER` | empty | yes | Prefix on every key in `S3_BUCKET`. Cloud ingest treats it as the organisation, and an empty value yields keys the cloud skips ([Upload and S3](../03-data-pipeline/upload-and-s3.md#cloud-ingest-reality)) |
| `RACHEL_SUBFOLDER` | empty | yes | Inserted **after** `RACHEL/`: `{S3_SUBFOLDER}/RACHEL/{RACHEL_SUBFOLDER}/file` |
| `MODULEGAZE_SUBFOLDER` | empty | **no** | Same idea for `ModuleGaze/`. Read by `s3_helpers.sh`, `verify_s3_cleanup.py` and `backfill_s3_days.sh`; not prompted by configure and not in `config/README.md` ([s3_helpers.sh:73-74](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L73-L74)) |
| `AWS_PROFILE` | unset | no | Exported to the AWS CLI if non-empty, otherwise **unset** ([runner.sh:45](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L45)) |
| `AWS_REGION` | unset | no | Copied to `AWS_DEFAULT_REGION` if non-empty ([runner.sh:46](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L46)). Bucket region itself is auto-detected per upload |

### Schedule and upload window

| Key | Default | Written | Meaning |
|---|---|---|---|
| `SCHEDULE_TYPE` | `daily` | yes | Row filter window: `near_realtime`, `rolling`, `hourly`, `daily`, `weekly`, `monthly`, `yearly`, `custom`. Table in [Collection and Processing](../03-data-pipeline/collection-and-processing.md#schedule-filtering) |
| `RUN_INTERVAL` | `86400` | yes | Seconds. For `custom` and `near_realtime` it sets the bucket size; for the others it is only a label. Near-realtime falls back to 900 if under 60 ([time_window.py:109](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/time_window.py#L109)). Configure asks for at least 300 for `custom` |
| `HARVEST_INTERVAL` | `3600` | yes | Written into the harvester timer drop-in. The runner itself only logs it ([runner.sh:444](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L444)). Configure requires at least 300 (except near-realtime where it equals `RUN_INTERVAL`) |
| `UPLOAD_WINDOW` | derived | yes | `always`, or `HH:MM-HH:MM` (overnight allowed). Derived when empty: `near_realtime` and `rolling` → `always`, `daily` → `00:00-01:00`, everything else `always` ([runner.sh:58-67](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L58-L67)) |

Schedule presets in the Configure menu ([configure.sh:347-373](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L347-L373)):

| Menu choice | `SCHEDULE_TYPE` | `RUN_INTERVAL` | `HARVEST_INTERVAL` | `UPLOAD_WINDOW` |
|---|---|---|---|---|
| Every 15 minutes | `near_realtime` | 900 | 900 | `always` |
| Every 30 minutes | `near_realtime` | 1800 | 1800 | `always` |
| Every hour | `near_realtime` | 3600 | 3600 | `always` |
| Hourly (Castle only) | `hourly` | 3600 | asked | asked |
| Daily | `daily` | 86400 | asked | asked |
| Weekly | `weekly` | 604800 | asked | asked |
| Monthly | `monthly` | 2592000 | asked | asked |
| Yearly | `yearly` | 31536000 | asked | asked |
| Custom | `custom` | user (≥ 300) | asked | asked |

The upload window menu offers `00:00-01:00`, `22:00-06:00`, `always`, or a custom `HH:MM-HH:MM` ([configure.sh:393-411](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L393-L411)). `hourly` is offered only with Castle logs and downgraded to `daily` otherwise, but the runner does not enforce that ([configure.sh:272-277](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L272-L277)).

### ModuleGaze

| Key | Default | Written | Meaning |
|---|---|---|---|
| `MODULEGAZE_ENABLED` | `1` | yes | `1` enables the ModuleGaze stream. It also needs `/var/log/modulegaze` to exist ([runner.sh:243-252](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L243-L252)) |
| `MODULEGAZE_API_BASE_URL` | `http://127.0.0.1:3002` | yes | Catalog lookup for display names. `0`, `false`, `none`, `off` or `disabled` skip the call ([modulegaze.py:107-111](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/modulegaze.py#L107-L111)) |
| `MODULEGAZE_MODULE_MAP_FILE` | `config/oc4d/module-map.csv` | yes | CSV `source_module_id,moduleName` overlay applied **after** the API names |

### OC4D assessments: enable and destination

| Key | Default | Written | Meaning |
|---|---|---|---|
| `OC4D_ASSESSMENTS_ENABLED` | `0` | yes | `1` or `true` enables the stage. Configure only asks for `v2`/`v6` and forces `0` otherwise ([configure.sh:296-315](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L296-L315)) |
| `OC4D_BUCKET` | `oc4d-raw-reports` | yes | Destination bucket. `s3://` and trailing paths are stripped ([oc4d_assessment_helpers.sh:24-29](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L24-L29)) |
| `OC4D_PARENT_ORG` | `Home-Schooling` | yes | First key segment unless a map row overrides it |
| `OC4D_UPLOAD_MODE` | `direct_s3` | yes | Any other value logs "not implemented yet" and still uses `direct_s3` ([runner.sh:320-322](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L320-L322)) |
| `OC4D_STATE_FILE` | `00_DATA/00_OC4D_ASSESSMENTS/uploaded-state.json` | yes | Result ids already uploaded |
| `OC4D_UNASSIGNED_STUDENT_ID` | `unassigned` | yes | Student folder for unmatched users |
| `OC4D_SOURCE_DIR` | empty | yes | Optional folder of `{assessment}__{student}.csv`. Unmapped rows fail; there is no `unassigned` fallback ([assessment.py:1591-1641](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L1591-L1641)) |

### OC4D assessments: mapping

| Key | Default | Written | Meaning |
|---|---|---|---|
| `OC4D_STUDENT_MAP_FILE` | `config/oc4d/student-map.csv` | yes | Local overrides; created from the example on configure |
| `OC4D_ASSESSMENT_MAP_FILE` | `config/oc4d/assessment-map.csv` | yes | Local overrides |
| `OC4D_STUDENT_PREFIX_SYNC` | `1` | yes | List existing S3 student folders to match users |
| `OC4D_CLOUD_STUDENT_MAP_FILE` | empty | yes | Roster as local JSON or CSV |
| `OC4D_CLOUD_STUDENT_MAP_S3_URI` | empty | yes | Roster as an S3 object |
| `OC4D_CLOUD_STUDENT_MAP_URL` | empty | yes | Roster URL; `{parentOrg}` is substituted |
| `OC4D_CLOUD_STUDENTS_API_BASE_URL` | empty | yes | Roster API base |
| `OC4D_CLOUD_API_TOKEN` | empty | yes | Bearer for the two URL forms |

### OC4D assessments: data source

| Key | Default | Written | Meaning |
|---|---|---|---|
| `OC4D_ASSESSMENT_SOURCE` | empty | no | `api` skips the DB and goes straight to HTTP |
| `OC4D_DATABASE_URL` | empty | no | Direct Postgres URL; wins over every file |
| `OC4D_DATABASE_URL_FILE` | `config/oc4d/database.url` | no | File containing the URL |
| `OC4D_DB_DOCKER_CONTAINER` | `oc4d_db` | no | Container for the `docker exec psql` fallback |
| `OC4D_API_BASE_URL` | `http://127.0.0.1:3000` | yes | HTTP fallback base. Configure **resets this and the token** whenever assessments are enabled ([configure.sh:297-300](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L297-L300)) |
| `OC4D_API_TOKEN` | empty | yes | Optional bearer |
| `OC4D_API_IDENTIFIER` | `admin@comdevnet.com` | no | Login to mint a token |
| `OC4D_API_PASSWORD` | empty | no | Login password |
| `OC4D_API_CREDENTIALS_FILE` | empty | no | File with the two lines above (`config/oc4d/api-credentials.example`) |
| `OC4D_API_TAKE` | `2000` | no | Page size |
| `OC4D_API_START_DATE` | `2020-01-01` | no | Earliest result date |
| `OC4D_API_MAX_RESULTS` | `100000` | no | Safety cap across pages |
| `OC4D_STAGING_KEEP` | `2` | no | Number of `staging_*` folders kept |
| `OC4D_MARKING_SCHEMES_ENABLED` | `1` (in Python) | no | `0` skips marking schemes |
| `OC4D_SCHEME_DELIVERY_VERSION` | `2` | no | Increase to redeliver completed schemes |

### Queue and resilience tunables

These are normally left alone. They are read from the environment, and the runner's `source` of `automation.conf` makes them visible to the helpers that run in the same shell.

| Key | Default | Where | Meaning |
|---|---|---|---|
| `CDN_AUTO_HARVEST_LIGHT_MEM_KB` | 262144 | [resilience_helpers.sh:7](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L7) | MemAvailable needed for the light harvest tier (assessments only) |
| `CDN_AUTO_HARVEST_FULL_MEM_KB` | 524288 | [resilience_helpers.sh:8](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L8) | MemAvailable needed for the full harvest |
| `CDN_AUTO_BG_MEM_MIN_KB` | 393216 | [resilience_helpers.sh:10](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L10) | MemAvailable needed for dispatch and cleanup |
| `CDN_AUTO_MIN_FREE_KB` | 5242880 | [resilience_helpers.sh:59](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L59) | Free disk below this (or 90 % used) pauses collection |
| `CDN_AUTO_RESUME_FREE_KB` | 8388608 | [resilience_helpers.sh:60](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L60) | Free disk needed to resume (and 85 % used or less) |
| `CDN_AUTO_UPLOAD_TIMEOUT_SECONDS` | `120 + bytes/512 KiB` | [resilience_helpers.sh:88](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L88) | Per-upload deadline |
| `CDN_AUTO_MAX_QUEUE_FILE_BYTES` | 104857600 | [s3_helpers.sh:294](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L294) | Largest CSV accepted into the queue |
| `QUEUE_COMPLETED_RETENTION_DAYS` | 7 | [s3_helpers.sh:11](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L11) | **No effect**; `purge_completed_queue` is a no-op |
| `FORCE_UPLOAD` | unset | [s3_helpers.sh:342](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L342) | `1` ignores `UPLOAD_WINDOW` |

## What reaches `assessment.py`

The runner passes selected variables as a command-prefix environment on the single `python3` call, so only those arrive. The Python then applies its own default for everything else.

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#2d333b','primaryTextColor':'#e6edf3','primaryBorderColor':'#6d5dfc','lineColor':'#8b949e','secondaryColor':'#161b22','tertiaryColor':'#161b22','background':'#161b22','mainBkg':'#2d333b','nodeBorder':'#6d5dfc','clusterBkg':'#161b22','clusterBorder':'#30363d','titleColor':'#e6edf3','edgeLabelBackground':'#161b22','labelColor':'#e6edf3','transitionColor':'#8b949e','stateLabelColor':'#e6edf3','stateBkg':'#2d333b','compositeBackground':'#161b22','altBackground':'#161b22','noteBkgColor':'#2d333b','noteTextColor':'#e6edf3','attributeBackgroundColorOdd':'#2d333b','attributeBackgroundColorEven':'#161b22'}}}%%
flowchart TB
  subgraph forwarded["Forwarded by runner.sh"]
    f1["OC4D_API_BASE_URL, TOKEN, IDENTIFIER, PASSWORD, CREDENTIALS_FILE"]
    f2["OC4D_DATABASE_URL, DATABASE_URL_FILE, DB_DOCKER_CONTAINER, ASSESSMENT_SOURCE"]
    f3["OC4D_BUCKET, PARENT_ORG, SOURCE_DIR, STATE_FILE, UNASSIGNED_STUDENT_ID"]
    f4["OC4D_STUDENT_MAP_FILE, ASSESSMENT_MAP_FILE, STUDENT_PREFIX_SYNC"]
    f5["OC4D_CLOUD_* five keys"]
    f6["OC4D_STAGING_KEEP, API_MAX_RESULTS"]
  end
  subgraph notfwd["Not forwarded from automation.conf"]
    n1["OC4D_API_TAKE"]
    n2["OC4D_API_START_DATE"]
    n3["OC4D_MARKING_SCHEMES_ENABLED"]
    n4["OC4D_POSTGRES_CONTAINER"]
  end
  py["assessment.py os.environ"]
  def["Python defaults: 2000, 2020-01-01, 1, oc4d_db"]
  forwarded --> py
  notfwd -.->|"no export"| def
  def --> py
  classDef n fill:#2d333b,stroke:#6d5dfc,color:#e6edf3
  classDef d fill:#161b22,stroke:#30363d,color:#8b949e
  class f1,f2,f3,f4,f5,f6,py n
  class n1,n2,n3,n4,def d
```
<!-- Sources: scripts/data/automation/runner.sh:331-355, scripts/data/process/processors/assessment.py:1051-1056, scripts/data/process/processors/assessment.py:1238, scripts/data/process/processors/assessment.py:1791, scripts/data/process/processors/assessment.py:2025 -->

The two manual assessment scripts forward a shorter list still: base URL, token, bucket, parent org, source dir, the two maps, state file, unassigned id, prefix sync, and the five cloud-roster keys. They do **not** forward the database, source-selection, or credential keys ([scripts/data/upload/oc4d_assessments.sh:72-87](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/upload/oc4d_assessments.sh#L72-L87), [scripts/data/upload/oc4d_assessments_once.sh:56-71](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/upload/oc4d_assessments_once.sh#L56-L71)). From the manual path the DB route therefore relies on the auto-discovered `database.url`, `.env` files, or the docker fallback.

To make a non-forwarded key take effect today, export it where the process starts (for example in the systemd unit environment or the wrapper script), or add it to the forwarding list in `runner.sh`. `config/README.md` lists `OC4D_API_TAKE` and `OC4D_API_START_DATE` as runner-only keys, which is true for the default values but not for conf-file overrides.

## What `configure.sh` does

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#2d333b','primaryTextColor':'#e6edf3','primaryBorderColor':'#6d5dfc','lineColor':'#8b949e','secondaryColor':'#161b22','tertiaryColor':'#161b22','background':'#161b22','mainBkg':'#2d333b','nodeBorder':'#6d5dfc','actorBkg':'#2d333b','actorBorder':'#6d5dfc','actorTextColor':'#e6edf3','actorLineColor':'#8b949e','signalColor':'#8b949e','signalTextColor':'#e6edf3','noteBkgColor':'#2d333b','noteTextColor':'#e6edf3','noteBorderColor':'#30363d','activationBkgColor':'#30363d','sequenceNumberColor':'#e6edf3','loopTextColor':'#e6edf3','labelBoxBkgColor':'#2d333b','labelBoxBorderColor':'#30363d','labelTextColor':'#e6edf3'}}}%%
sequenceDiagram
  autonumber
  participant U as operator
  participant C as configure.sh
  participant A as AWS CLI as service user
  participant F as automation.conf
  participant S as systemd
  U->>C: Configure automation
  C->>F: source existing file for defaults
  C->>A: preflight network and sts get-caller-identity
  C->>U: version, flavor, ModuleGaze, OC4D, location, bucket, subfolders, schedule
  C->>F: write tmp, mv, chown service user, chmod 600
  C->>A: test upload put-object, retry with SSE-S3
  C->>S: drop-in for harvester timer using HARVEST_INTERVAL
  C->>S: drop-in for dispatcher timer, 60 s after each run
```
<!-- Sources: scripts/data/automation/configure.sh:195-211, scripts/data/automation/configure.sh:437-475, scripts/data/automation/configure.sh:519-585 -->

Key behaviours:

- **Preflight is advisory**: failed network or AWS identity checks can be ignored ([configure.sh:199-211](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L199-L211)).
- **Whole-file rewrite**: it writes exactly the 30 keys in the "Written" column to a temp file, then moves it over the old config ([configure.sh:437-472](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L437-L472)).
- **Test upload** with up to three attempts, offering `aws configure` between them; it retries with SSE-S3 when the first put fails ([configure.sh:485-525](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L485-L525)).
- **Timer drop-ins**: the harvester gets `OnUnitActiveSec={HARVEST_INTERVAL}`; the dispatcher gets `OnBootSec=240`, `OnUnitInactiveSec=60s`, `AccuracySec=5s` ([configure.sh:538-584](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L538-L584)). Timers are installed earlier by `install.sh`; if they are missing configure prints a warning and skips this.
- **Legacy timer**: `v5-log-processor.timer` is stopped and disabled if it exists ([configure.sh:527-536](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L527-L536)).

## Gotchas

| Problem | Why | What to do |
|---|---|---|
| Hand-added keys disappear | Configure rewrites only its own list | Re-add after configure, or export via the systemd unit, or extend `configure.sh` |
| `OC4D_API_TAKE`, `OC4D_API_START_DATE`, `OC4D_MARKING_SCHEMES_ENABLED` do nothing from the conf | Not forwarded, conf not exported | See the forwarding section above |
| `MODULEGAZE_SUBFOLDER` seems ignored | Configure never writes it, and the live-keys docs omit it | Add it manually and re-add after each configure |
| `QUEUE_COMPLETED_RETENTION_DAYS` seems ignored | `purge_completed_queue` is a no-op | Completed items are removed by the S3 verifier only |
| `UPLOAD_WINDOW` unexpectedly closed | `daily` schedules default to `00:00-01:00` | Set `always` or a wider window; `flush_queue.sh` bypasses it |
| `OC4D_API_BASE_URL` reverts | Configure resets it to `http://127.0.0.1:3000` when assessments are enabled | Edit after configure, or use a credentials file |
| Placeholder bucket in uploads | `S3_BUCKET` default is `s3://example-bucket` | Run configure; the test upload will fail on a placeholder |

## Related Pages

- [Collection and Processing](../03-data-pipeline/collection-and-processing.md): `SERVER_VERSION`, `PYTHON_SCRIPT`, `SCHEDULE_TYPE` in action
- [Assessments](../03-data-pipeline/assessments.md): all `OC4D_*` behaviour
- [Upload and S3](../03-data-pipeline/upload-and-s3.md): `S3_*`, `UPLOAD_WINDOW`, verified cleanup
- [External Systems](../05-integrations/external-systems.md): what each endpoint in the conf points at
- [Systemd and scheduling](../06-operations/systemd-and-scheduling.md)
- [Local setup](../01-getting-started/local-setup.md)

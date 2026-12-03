---
title: "Repository Structure"
description: "Annotated map of the cdn-auto repository: top-level layout, scripts tree, the automation and lib folders, runtime data directories and how the shell libraries source each other."
---

# Repository Structure

## Why the layout looks like this

The repository is simultaneously three things: an **interactive tool** (nested bash menus a field technician navigates over SSH), an **unattended agent** (`runner.sh` fired by systemd), and a **small Python processing library**. The folder tree reflects that:

- menu scripts mirror the menu hierarchy (`scripts/<area>/main.sh`);
- everything the unattended agent needs is concentrated under `scripts/data/automation/` and `scripts/data/lib/`;
- runtime state lives in a single gitignored directory, `00_DATA/`, so `git pull` never touches field data ([.gitignore:1](https://github.com/ComDevNet/cdn-auto/blob/main/.gitignore#L1)).

Menus use **relative paths** such as `./scripts/data/main.sh` and rely on `main.sh` having `cd`-ed into the repo root first ([main.sh:7](https://github.com/ComDevNet/cdn-auto/blob/main/main.sh#L7), [main.sh:44-71](https://github.com/ComDevNet/cdn-auto/blob/main/main.sh#L44-L71)). Headless scripts instead derive `PROJECT_ROOT` from their own location ([scripts/data/automation/runner.sh:8-10](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L8-L10)).

## Top level

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#2d333b','primaryBorderColor':'#6d5dfc','primaryTextColor':'#e6edf3','lineColor':'#8b949e','secondaryColor':'#161b22','tertiaryColor':'#161b22','clusterBkg':'#161b22','clusterBorder':'#30363d','edgeLabelBackground':'#161b22'}}}%%
flowchart LR
  ROOT["cdn-auto/"]

  subgraph entry["Entry scripts"]
    M["main.sh<br>root menu"]
    I["install.sh<br>host bootstrap"]
    X["exit.sh"]
  end
  subgraph code["Code"]
    S["scripts/<br>menus, automation, processors"]
  end
  subgraph cfg["Configuration"]
    C["config/<br>automation.conf, oc4d/*.csv"]
    F["files/<br>hostapd_secure.conf"]
  end
  subgraph docs["Documentation"]
    D["docs/<br>DEVELOPER-WIKI, codebase, wiki"]
    R["README.md, CHANGELOG.md, img/"]
  end
  subgraph rt["Runtime, gitignored"]
    DATA["00_DATA/<br>queue, processed, assessments"]
  end
  subgraph meta["Repo metadata"]
    G[".gitignore, .gitattributes,<br>requirements.txt, .vscode/, .cursor/"]
  end

  ROOT --> entry
  ROOT --> code
  ROOT --> cfg
  ROOT --> docs
  ROOT --> rt
  ROOT --> meta

  style entry fill:#161b22,stroke:#30363d,color:#e6edf3
  style code fill:#161b22,stroke:#30363d,color:#e6edf3
  style cfg fill:#161b22,stroke:#30363d,color:#e6edf3
  style docs fill:#161b22,stroke:#30363d,color:#e6edf3
  style rt fill:#161b22,stroke:#30363d,color:#e6edf3
  style meta fill:#161b22,stroke:#30363d,color:#e6edf3
```

<!-- Sources: main.sh:1-71, install.sh:1-69, exit.sh:1-4, .gitignore:1-4, .gitattributes:1-3, requirements.txt:1-10, scripts/system/wifi-password.sh:47 -->

| Path | Purpose | Source |
|------|---------|--------|
| `main.sh` | Root 7-option menu; also the target of the `cdn-auto` symlink | [main.sh:31-37](https://github.com/ComDevNet/cdn-auto/blob/main/main.sh#L31-L37), [install.sh:53-54](https://github.com/ComDevNet/cdn-auto/blob/main/install.sh#L53-L54) |
| `install.sh` | One-time host bootstrap: set clock, `apt`, figlet/lolcat, `pip`, ZeroTier, `awscli`, symlinks, chmod | [install.sh:4-69](https://github.com/ComDevNet/cdn-auto/blob/main/install.sh#L4-L69) |
| `exit.sh` | Prints a thank-you and `exit 0` | [exit.sh:3-4](https://github.com/ComDevNet/cdn-auto/blob/main/exit.sh#L3-L4) |
| `requirements.txt` | Python pins (Flask 2.3.2, user-agents 2.2.0, ua-parser 0.18.0, and their dependencies) | [requirements.txt:1-10](https://github.com/ComDevNet/cdn-auto/blob/main/requirements.txt#L1-L10) |
| `config/` | `automation.conf` (generated, gitignored) and `oc4d/` mapping files | [.gitignore:2-4](https://github.com/ComDevNet/cdn-auto/blob/main/.gitignore#L2-L4), [docs/DEVELOPER-WIKI.md:118-163](https://github.com/ComDevNet/cdn-auto/blob/main/docs/DEVELOPER-WIKI.md#L118-L163) |
| `files/hostapd_secure.conf` | Template copied by the Wi-Fi password script | [scripts/system/wifi-password.sh:47](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/system/wifi-password.sh#L47) |
| `00_DATA/` | Runtime data; created by the runner | [scripts/data/automation/runner.sh:98-101](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L98-L101) |
| `.gitattributes` | Forces LF endings for `*.sh`, `*.py`, `*.bash` | [.gitattributes:1-3](https://github.com/ComDevNet/cdn-auto/blob/main/.gitattributes#L1-L3) |
| `docs/` | `DEVELOPER-WIKI.md`, OC4D integration handoff, `codebase/` scan notes, `wiki/` (this wiki) | [docs/DEVELOPER-WIKI.md:1-12](https://github.com/ComDevNet/cdn-auto/blob/main/docs/DEVELOPER-WIKI.md#L1-L12) |
| `.cursor/` | Two goal notes: `goal-harvest-upload-decouple.md`, `goal-near-realtime-dashboard.md` | (directory listing; contents not analysed, [Unverified] role) |

`.gitattributes` exists because the code is authored on Windows but executed on Linux; `runner.sh` and the installer wrappers *also* strip `\r` at run time as a second line of defence ([scripts/data/automation/runner.sh:12-13](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L12-L13), [scripts/data/automation/install.sh:89](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L89)).

## The `scripts/` tree

| Folder | Menu entry | Contents | Source |
|--------|------------|----------|--------|
| `scripts/update/` | Root → 1 Update | `main.sh`, `system.sh`, `tool.sh` | [main.sh:45-46](https://github.com/ComDevNet/cdn-auto/blob/main/main.sh#L45-L46) |
| `scripts/vpn/` | Root → 2 VPN | `main.sh`, `connect.sh`, `disconnect.sh`, `status.sh` (ZeroTier) | [main.sh:32](https://github.com/ComDevNet/cdn-auto/blob/main/main.sh#L32) |
| `scripts/data/` | Root → 3 Data | Collection, processing, upload, automation (see below) | [scripts/data/main.sh:29-33](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/main.sh#L29-L33) |
| `scripts/system/` | Root → 4 System | `wifi-name.sh`, `wifi-password.sh`, `modem.sh`, `networking.sh`, `raspi-config.sh`, `reboot.sh`, `shutdown.sh`, `networking/` | [main.sh:34](https://github.com/ComDevNet/cdn-auto/blob/main/main.sh#L34) |
| `scripts/troubleshoot/` | Root → 5 Troubleshoot | `main.sh`, `oc4d.sh`, `storage.sh`, `wifi.sh` | [main.sh:35](https://github.com/ComDevNet/cdn-auto/blob/main/main.sh#L35) |
| `scripts/database/` | Root → 6 Database | `backup.sh`, `restore.sh`, `status.sh`, `install.sh`, `lib.sh` (installer creates `oc4d-db-backup` timer) | [main.sh:36](https://github.com/ComDevNet/cdn-auto/blob/main/main.sh#L36), [scripts/database/install.sh:17](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/install.sh#L17) |
| `scripts/lib/permissions.sh` | none | `ensure_oc4d_backup_dirs`, `chmod_cdn_auto_scripts` | [scripts/lib/permissions.sh:4-41](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/lib/permissions.sh#L4-L41) |

### `scripts/data/` in detail

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#2d333b','primaryBorderColor':'#6d5dfc','primaryTextColor':'#e6edf3','lineColor':'#8b949e','secondaryColor':'#161b22','tertiaryColor':'#161b22','clusterBkg':'#161b22','clusterBorder':'#30363d','edgeLabelBackground':'#161b22'}}}%%
flowchart TB
  subgraph manual["Manual one-shot path"]
    ALL["all.sh<br>pick v1 to v5"]
    ALLV["all/v1..v5/<br>collection.sh and process/logs.sh"]
    COL["collection/<br>main.sh, all.sh"]
    PRC["process/<br>main.sh, logs.sh"]
    UPL["upload/<br>upload.sh, modulegaze.sh,<br>oc4d_assessments.sh, configure.sh,<br>s3_bucket.sh, process_csv.py"]
  end
  subgraph auto["Unattended path"]
    AUT["automation/<br>runner.sh, install.sh, configure.sh,<br>status.sh, flush_queue.sh, filters,<br>verified cleanup, repair, backfill"]
    LIB["lib/<br>s3_helpers, oc4d_assessment_helpers,<br>resilience_helpers, cleanup_helpers,<br>s3_picker_helpers, tests"]
    PYP["process/processors/<br>log, logv2, castle, dhub, log-v6,<br>modulegaze, assessment"]
  end
  MAIN["data/main.sh"] --> ALL --> ALLV
  MAIN --> COL
  MAIN --> PRC
  MAIN --> UPL
  MAIN --> AUT
  AUT --> LIB
  AUT --> PYP
  PRC --> PYP

  style manual fill:#161b22,stroke:#30363d,color:#e6edf3
  style auto fill:#161b22,stroke:#30363d,color:#e6edf3
```

<!-- Sources: scripts/data/main.sh:29-70, scripts/data/all.sh:14-44, scripts/data/automation/main.sh:33-92, scripts/data/automation/runner.sh:15-16, scripts/data/automation/runner.sh:178-195 -->

#### `scripts/data/automation/` (grouped by role)

| Role | Files | Source |
|------|-------|--------|
| Orchestrator | `runner.sh` (harvest, dispatch, all) | [scripts/data/automation/runner.sh:489-505](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L489-L505) |
| Installers | `install.sh` (units + wrappers), `install-safeguards.sh` (bandwidth cap + cleanup timer), `migrate_near_realtime.sh`, `update_service_logging.sh` | [scripts/data/automation/install.sh:289](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L289), [scripts/data/automation/migrate_near_realtime.sh:31-37](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/migrate_near_realtime.sh#L31-L37), [scripts/data/automation/update_service_logging.sh:1-5](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/update_service_logging.sh#L1-L5) |
| Operator tools | `configure.sh`, `status.sh`, `flush_queue.sh`, `validate_near_realtime.sh`, `main.sh` menu | [scripts/data/automation/main.sh:33-39](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/main.sh#L33-L39) |
| Time-window Python | `time_window.py`, `filter_time_based.py`, `filter_day.py` | [scripts/data/automation/time_window.py:17-129](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/time_window.py#L17-L129), [scripts/data/automation/runner.sh:217-219](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L217-L219) |
| Verified cleanup | `background-cleanup.sh`, `verify_s3_cleanup.py` | [scripts/data/automation/background-cleanup.sh:15](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/background-cleanup.sh#L15) |
| Repair / recovery | `repair_storage_blowup.sh` + `_menu`, `recover_services_menu.sh`, `recover_services_after_repair.sh` | [scripts/data/automation/main.sh:37-38](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/main.sh#L37-L38) |
| Backfill | `backfill_s3_days.sh` + `_menu`, `s3_day_coverage.py` | [scripts/data/automation/main.sh:39](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/main.sh#L39) |
| Tests | `test_time_window.py`, `test_verified_cleanup.py` | (directory listing) |

#### `scripts/data/process/processors/`

| File | Used when | Source |
|------|-----------|--------|
| `log.py` | `SERVER_VERSION` `v1`/`v4` | [scripts/data/automation/runner.sh:179-181](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L179-L181) |
| `logv2.py` | `v2`/`v5`, `PYTHON_SCRIPT=oc4d` (also the default) | [scripts/data/automation/runner.sh:183-187](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L183-L187) |
| `castle.py` | `v2`/`v5`, `PYTHON_SCRIPT=cape_coast_d` | [scripts/data/automation/runner.sh:185](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L185) |
| `dhub.py` | `v3`, `dhub`, `d-hub` | [scripts/data/automation/runner.sh:189-191](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L189-L191) |
| `log-v6.py` | `v6` | [scripts/data/automation/runner.sh:192-194](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L192-L194) |
| `modulegaze.py` | ModuleGaze stream | [scripts/data/automation/runner.sh:280-284](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L280-L284) |
| `assessment.py` | OC4D assessment stream | [scripts/data/automation/runner.sh:330-356](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L330-L356) |
| `test_assessment.py`, `test_processor_logging.py` | Unit tests | (directory listing) |

The numbered `all/v1` to `all/v5` folders are the **manual** collect+process flows. Their numbering (V1 Server v4, V2 Server v5, V3 Server v6, V4 D-Hub, V5 ModuleGaze) is *not* the same as the internal `SERVER_VERSION` codes the runner uses (`v1` = Apache/Server v4, `v2` = Server v5, `v3` = D-Hub, `v6` = Server v6) ([scripts/data/all.sh:14-18](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/all.sh#L14-L18), [scripts/data/automation/runner.sh:130-170](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L130-L170)). Do not map one onto the other.

## Shell library dependencies

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#2d333b','primaryBorderColor':'#6d5dfc','primaryTextColor':'#e6edf3','lineColor':'#8b949e','secondaryColor':'#161b22','tertiaryColor':'#161b22','clusterBkg':'#161b22','clusterBorder':'#30363d','edgeLabelBackground':'#161b22'}}}%%
flowchart LR
  RUN["runner.sh"] -->|"source line 15"| S3H["s3_helpers.sh"]
  RUN -->|"source line 16"| OCH["oc4d_assessment_helpers.sh"]
  S3H -->|"source line 5"| CLH["cleanup_helpers.sh"]
  S3H -->|"source line 6"| RSH["resilience_helpers.sh"]
  OCH -->|"source line 12"| RSH
  S3H -.->|"lazy source, lines 158 and 450"| OCH
  CFG["configure.sh"] -->|"source line 188"| PCK["s3_picker_helpers.sh"]
  UP["upload/upload.sh, modulegaze.sh,<br>s3_bucket.sh"] -->|"source line 5 or 6"| PCK
  FQ["flush_queue.sh"] -->|"source"| S3H
  BG["background-cleanup.sh"] -->|"source"| RSH

  style RUN fill:#2d333b,stroke:#6d5dfc,color:#e6edf3
```

<!-- Sources: scripts/data/automation/runner.sh:15-16, scripts/data/lib/s3_helpers.sh:5-6, scripts/data/lib/s3_helpers.sh:158, scripts/data/lib/s3_helpers.sh:450, scripts/data/lib/oc4d_assessment_helpers.sh:12, scripts/data/automation/configure.sh:188, scripts/data/upload/modulegaze.sh:6, scripts/data/automation/flush_queue.sh:12, scripts/data/automation/background-cleanup.sh:6 -->

| Library | Public functions (selection) | Source |
|---------|------------------------------|--------|
| `s3_helpers.sh` | `prepare_queue_dirs`, `queue_one`, `flush_queue_dir`, `flush_all_queues`, `upload_window_open`, `write_queue_marker`, `count_queue_state` | [scripts/data/lib/s3_helpers.sh:227-458](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L227-L458) |
| `oc4d_assessment_helpers.sh` | `build_oc4d_assessment_key`, `validate_oc4d_upload_key`, `queue_oc4d_one`, `flush_oc4d_queue`, `record_oc4d_uploaded_id`, `resolve_oc4d_api_token`, `fetch_oc4d_assessment_payload` | [scripts/data/lib/oc4d_assessment_helpers.sh:72-422](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L72-L422) |
| `resilience_helpers.sh` | `harvest_memory_tier`, `harvest_storage_ready`, `background_memory_ready`, `background_aws_upload` | [scripts/data/lib/resilience_helpers.sh:23-92](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L23-L92) |
| `cleanup_helpers.sh` | `queue_run_sidecar_for`, `write_queue_run_sidecar`, `cleanup_raw_run_folder`, `cleanup_processed_run_folder`, `cleanup_processed_for_uploaded_csv` | [scripts/data/lib/cleanup_helpers.sh:45-70](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/cleanup_helpers.sh#L45-L70) |
| `s3_picker_helpers.sh` | Interactive S3 bucket/prefix pickers for configure and manual upload | [scripts/data/automation/configure.sh:188](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L188) |

Two details worth knowing before editing:

- `resilience_helpers.sh` calls `log` but does not define it; `oc4d_assessment_helpers.sh` defines a fallback `log` only if none exists ([scripts/data/lib/oc4d_assessment_helpers.sh:4-6](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L4-L6), [scripts/data/lib/resilience_helpers.sh:27](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L27)). Callers must define `log` first. [Inference] from reading both files; `runner.sh` and `flush_queue.sh` each define their own ([scripts/data/automation/runner.sh:5-6](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L5-L6), [scripts/data/automation/flush_queue.sh:5-6](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/flush_queue.sh#L5-L6)).
- `s3_helpers.sh` sources `oc4d_assessment_helpers.sh` lazily **inside** functions, which keeps the two libraries mutually available regardless of which one a script sources first ([scripts/data/lib/s3_helpers.sh:156-159](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L156-L159), [scripts/data/lib/s3_helpers.sh:447-452](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L447-L452)).

## Runtime data layout (`00_DATA/`)

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#2d333b','primaryBorderColor':'#6d5dfc','primaryTextColor':'#e6edf3','lineColor':'#8b949e','secondaryColor':'#161b22','tertiaryColor':'#161b22','clusterBkg':'#161b22','clusterBorder':'#30363d','edgeLabelBackground':'#161b22'}}}%%
flowchart TD
  D["00_DATA/"]
  D --> RAW1["{DEVICE_LOCATION}_logs_YYYY_MM_DD/<br>raw RACHEL copy, deleted after processing"]
  D --> RAW2["{DEVICE_LOCATION}_modulegaze_logs_YYYY_MM_DD/<br>raw ModuleGaze copy"]
  D --> P["00_PROCESSED/<br>summary.csv and filtered CSV per run"]
  D --> OA["00_OC4D_ASSESSMENTS/<br>staging, manifest.json, uploaded-state.json"]
  D --> Q["00_UPLOAD_QUEUE/"]
  Q --> ST["RACHEL, ModuleGaze, OC4DAssessments<br>each with pending, uploading, completed, failed"]
  Q --> MK[".last_* markers and .automation.lock"]

  style D fill:#2d333b,stroke:#6d5dfc,color:#e6edf3
```

<!-- Sources: scripts/data/automation/runner.sh:98-108, scripts/data/automation/runner.sh:254-256, scripts/data/automation/runner.sh:324, scripts/data/automation/runner.sh:87, scripts/data/lib/s3_helpers.sh:227-241 -->

| Directory | Created by | Lifetime | Source |
|-----------|------------|----------|--------|
| `00_DATA/` , `00_PROCESSED/`, `00_UPLOAD_QUEUE/` | `runner.sh` start-up `mkdir -p` | Permanent | [scripts/data/automation/runner.sh:98-101](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L98-L101) |
| `{DEVICE_LOCATION}_logs_{YYYY_MM_DD}` | `process_rachel_logs` | Removed by `cleanup_raw_run_folder` after the processor succeeds | [scripts/data/automation/runner.sh:106-108](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L106-L108), [scripts/data/automation/runner.sh:207](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L207) |
| `{DEVICE_LOCATION}_modulegaze_logs_{YYYY_MM_DD}` | `process_modulegaze_logs` | Same pattern | [scripts/data/automation/runner.sh:254-256](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L254-L256) |
| `00_PROCESSED/{run}` | Python processors | Removed after queue copy is verified, or when nothing matched | [scripts/data/lib/s3_helpers.sh:327-332](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L327-L332), [scripts/data/automation/runner.sh:209-213](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L209-L213) |
| `00_OC4D_ASSESSMENTS/` | `process_oc4d_assessments` | Staging pruned by the processor (`OC4D_STAGING_KEEP`); `uploaded-state.json` persists | [scripts/data/automation/runner.sh:324-329](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L324-L329), [scripts/data/automation/runner.sh:87](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L87) |

The verified-cleanup job and the runner both assume this layout; the cleanup Python script hardcodes `/home/pi/cdn-auto/00_DATA` ([scripts/data/automation/verify_s3_cleanup.py:156](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/verify_s3_cleanup.py#L156)). See [Queue Protocol](queue-protocol.md) for the queue subtree.

## Bootstrap sequence

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#2d333b','primaryBorderColor':'#6d5dfc','primaryTextColor':'#e6edf3','lineColor':'#8b949e','actorBkg':'#2d333b','actorBorder':'#6d5dfc','actorTextColor':'#e6edf3','signalColor':'#8b949e','signalTextColor':'#e6edf3','noteBkgColor':'#161b22','noteBorderColor':'#30363d','noteTextColor':'#e6edf3','sequenceNumberColor':'#e6edf3','labelBoxBkgColor':'#2d333b','labelTextColor':'#e6edf3','loopTextColor':'#e6edf3'}}}%%
sequenceDiagram
  autonumber
  actor Op as Field technician
  participant I as install.sh
  participant PM as scripts/lib/permissions.sh
  participant M as main.sh menus
  participant AI as automation/install.sh
  participant CF as automation/configure.sh
  participant SD as systemd

  Op->>I: ./install.sh
  I->>I: set clock, apt, pip, ZeroTier, awscli, aws configure
  I->>I: symlink cdn-auto to main.sh
  I->>PM: ensure_oc4d_backup_dirs, chmod_cdn_auto_scripts
  I->>M: exec ./main.sh
  Op->>M: Data, then Automation, then Install
  M->>AI: sudo install.sh
  AI->>SD: write wrappers, units, timers, logrotate
  AI->>SD: install-safeguards.sh adds cleanup timer
  Op->>M: Automation, then Configure
  M->>CF: sudo configure.sh
  CF->>CF: write config/automation.conf, test S3 put
  CF->>SD: timer drop-ins, daemon-reload, restart timers
```

<!-- Sources: install.sh:4-69, scripts/lib/permissions.sh:4-41, scripts/data/automation/main.sh:48-60, scripts/data/automation/install.sh:73-289, scripts/data/automation/configure.sh:526-583 -->

| Step | Detail | Source |
|------|--------|--------|
| Host bootstrap | `pip3 install -r requirements.txt --break-system-packages`, ZeroTier via installer script, `apt install awscli`, optional `aws configure` if `~/.aws/config` is absent | [install.sh:21-47](https://github.com/ComDevNet/cdn-auto/blob/main/install.sh#L21-L47) |
| Permissions | `chmod +x` for every script folder; `/var/backups/oc4d` (mode 700) and `/var/log/oc4d-db-backup` (mode 750) created and chowned | [scripts/lib/permissions.sh:4-41](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/lib/permissions.sh#L4-L41) |
| Automation install | Menu option 1 runs `sudo ./scripts/data/automation/install.sh`; it requires root and installs for user `pi` | [scripts/data/automation/main.sh:49-53](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/main.sh#L49-L53), [scripts/data/automation/install.sh:3-7](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L3-L7), [scripts/data/automation/install.sh:42](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L42) |
| Configure | Menu option 3 runs `sudo configure.sh`, then re-opens the menu | [scripts/data/automation/main.sh:57-63](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/main.sh#L57-L63) |

## What to touch for common changes

| Goal | Edit | Also update |
|------|------|-------------|
| New log format / server version | `process/processors/<new>.py`, the two `case "$SERVER_VERSION"` blocks in `runner.sh` | `configure.sh` menu mapping ([scripts/data/automation/configure.sh:266](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L266)), `DEVELOPER-WIKI.md` |
| New queue stage | `QUEUE_STAGES` in `s3_helpers.sh`; flush call in `flush_all_queues` | `verify_s3_cleanup.py` stage tuple ([scripts/data/automation/verify_s3_cleanup.py:165-171](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/verify_s3_cleanup.py#L165-L171)) |
| Change timer cadence | `install.sh` unit text **and** the drop-in writers in `configure.sh` / `migrate_near_realtime.sh` | [scripts/data/automation/install.sh:193-249](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L193-L249) |
| New script folder | Add a `chmod +x` line in `permissions.sh` | [scripts/lib/permissions.sh:15-41](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/lib/permissions.sh#L15-L41) |

## References

- [main.sh](https://github.com/ComDevNet/cdn-auto/blob/main/main.sh)
- [install.sh](https://github.com/ComDevNet/cdn-auto/blob/main/install.sh)
- [scripts/lib/permissions.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/lib/permissions.sh)
- [scripts/data/automation/runner.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh)
- [scripts/data/automation/install.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh)
- [scripts/data/lib/s3_helpers.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh)
- [docs/DEVELOPER-WIKI.md §2](https://github.com/ComDevNet/cdn-auto/blob/main/docs/DEVELOPER-WIKI.md#L118-L163)

## Related Pages

| Page | Relationship |
|------|-------------|
| [System Overview](system-overview.md) | What these folders do together at runtime |
| [Harvest and Dispatch](harvest-dispatch.md) | The two modes implemented in `runner.sh` |
| [Queue Protocol](queue-protocol.md) | The `00_UPLOAD_QUEUE` subtree in depth |
| [Project Overview](../01-getting-started/overview.md) | Install and first-run orientation |
| [Collection and Processing](../03-data-pipeline/collection-and-processing.md) | The processors and filters listed above |
| [Configuration Reference](../04-configuration/automation-conf.md) | Keys in `config/automation.conf` |
| [Local Setup](../01-getting-started/local-setup.md) | Install and bootstrap steps summarised in the sequence above |
| [Testing Guide](../07-testing/testing-guide.md) | The test files listed under `lib/` and `automation/` |
| [Troubleshooting](../06-operations/troubleshooting.md) | Using this layout to find stuck data |
| [Contributor Guide](../onboarding/contributor-guide.md) | Dev setup and test commands |

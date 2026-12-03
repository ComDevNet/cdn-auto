---
title: "System Overview"
description: "How cdn-auto turns Raspberry Pi / Rachel OS field servers into a power-cycle-safe log and assessment harvesting pipeline with a decoupled S3 uploader."
---

# System Overview

## Why this system exists

CDN/Rachel field servers are Raspberry Pis that lose power, lose connectivity, and run with little memory. They produce three kinds of data worth shipping to the cloud: web access logs (RACHEL), ModuleGaze session logs, and OC4D assessment results. A naive "collect → process → upload" script fails on such hardware because any step that needs the network blocks every step before it.

`cdn-auto` solves this by splitting the work into two independent jobs that only communicate through a **durable on-disk queue**:

- the **harvester** collects, parses, filters and enqueues data and never needs the network;
- the **dispatcher** uploads whatever is queued, but only when an *upload window* is open *and* S3 is reachable.

Both are one bash script, [`runner.sh`](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh), selected by a mode argument ([scripts/data/automation/runner.sh:20](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L20)). Everything else in the repository is either an interactive menu that drives it, an installer that schedules it, or a Python processor that it calls.

> **Platform:** Linux on Raspberry Pi / Rachel OS only. The repository's own wiki states Windows is not supported ([docs/DEVELOPER-WIKI.md:10](https://github.com/ComDevNet/cdn-auto/blob/main/docs/DEVELOPER-WIKI.md#L10)). The runner even strips CRLF from every `scripts/**/*.sh` on each run because the code is edited on Windows ([scripts/data/automation/runner.sh:12-13](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L12-L13)).

## At a glance

| Concern | Answer | Source |
|---------|--------|--------|
| Language mix | Bash orchestration + Python 3 processors | [scripts/data/automation/runner.sh:1](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L1), [requirements.txt](https://github.com/ComDevNet/cdn-auto/blob/main/requirements.txt) |
| Run modes | `harvest` (default), `dispatch`, `all` / `legacy` | [scripts/data/automation/runner.sh:489-505](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L489-L505) |
| Scheduling | Two systemd timers + a third cleanup timer | [scripts/data/automation/install.sh:193-249](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L193-L249), [scripts/data/automation/install-safeguards.sh:40-48](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install-safeguards.sh#L40-L48) |
| Persistence | `00_DATA/00_UPLOAD_QUEUE/{RACHEL,ModuleGaze,OC4DAssessments}/{pending,uploading,completed,failed}` | [scripts/data/lib/s3_helpers.sh:8-9](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L8-L9) |
| Destination | AWS S3 via the `aws` CLI | [scripts/data/lib/resilience_helpers.sh:84-92](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L84-L92) |
| Configuration | `config/automation.conf`, sourced by the runner | [scripts/data/automation/runner.sh:18-43](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L18-L43) |
| Does it POST to `oc4d-server`? | No. Local `:3000` is only an assessment-results *fallback* | [docs/DEVELOPER-WIKI.md:60](https://github.com/ComDevNet/cdn-auto/blob/main/docs/DEVELOPER-WIKI.md#L60) |

## Architecture

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#2d333b','primaryBorderColor':'#6d5dfc','primaryTextColor':'#e6edf3','lineColor':'#8b949e','secondaryColor':'#161b22','tertiaryColor':'#161b22','clusterBkg':'#161b22','clusterBorder':'#30363d','edgeLabelBackground':'#161b22','fontFamily':'monospace'}}}%%
flowchart TB
  subgraph sources["Local sources on the Pi"]
    L1["/var/log/apache2, /var/log/oc4d, /var/log/dhub"]
    L2["/var/log/modulegaze"]
    L3["oc4d_db Postgres, or :3000 API fallback"]
  end

  subgraph ctl["Control plane"]
    MENU["main.sh and scripts/*/main.sh<br>interactive menus"]
    INST["automation/install.sh<br>configure.sh"]
    TMR["systemd timers<br>harvester, dispatcher, cleanup"]
  end

  subgraph core["Execution plane"]
    RUN["runner.sh<br>harvest | dispatch | all"]
    PROC["Python processors<br>log, logv2, castle, dhub, log-v6,<br>modulegaze, assessment"]
    FILT["filter_time_based.py<br>time_window.py"]
    LIB["lib helpers<br>s3_helpers, oc4d_assessment_helpers,<br>resilience_helpers, cleanup_helpers"]
  end

  Q[("00_DATA/00_UPLOAD_QUEUE<br>pending, uploading, completed, failed")]
  S3[("AWS S3<br>S3_BUCKET and OC4D_BUCKET")]

  L1 --> RUN
  L2 --> RUN
  L3 --> RUN
  MENU --> INST
  INST --> TMR
  TMR --> RUN
  RUN --> PROC --> FILT --> LIB
  LIB --> Q
  Q -->|"dispatch: window open and online"| S3

  style sources fill:#161b22,stroke:#30363d,color:#e6edf3
  style ctl fill:#161b22,stroke:#30363d,color:#e6edf3
  style core fill:#161b22,stroke:#30363d,color:#e6edf3
```

<!-- Sources: scripts/data/automation/runner.sh:120-241, scripts/data/automation/runner.sh:443-487, scripts/data/automation/install.sh:78-249, scripts/data/lib/s3_helpers.sh:8-9, scripts/data/lib/s3_helpers.sh:431-458, main.sh:44-71 -->

### Layers

| Layer | Responsibility | Key files | Source |
|-------|----------------|-----------|--------|
| Entry menus | Human-driven navigation; Update / VPN / Data / System / Troubleshoot / Database | `main.sh`, `scripts/*/main.sh` | [main.sh:31-37](https://github.com/ComDevNet/cdn-auto/blob/main/main.sh#L31-L37) |
| Installers | Host bootstrap and systemd registration | `install.sh`, `scripts/data/automation/install.sh` | [install.sh:21-30](https://github.com/ComDevNet/cdn-auto/blob/main/install.sh#L21-L30), [scripts/data/automation/install.sh:78-129](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L78-L129) |
| Orchestrator | `harvest` / `dispatch` / `all` | `scripts/data/automation/runner.sh` | [scripts/data/automation/runner.sh:443-505](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L443-L505) |
| Processors | Parse raw logs or DB rows into CSV/JSON | `scripts/data/process/processors/*.py` | [scripts/data/automation/runner.sh:178-195](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L178-L195) |
| Queue + upload library | Durable FSM, dedup, S3 copy | `scripts/data/lib/*.sh` | [scripts/data/lib/s3_helpers.sh:280-335](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L280-L335) |
| Resource governors | Memory and disk gates, upload timeout | `resilience_helpers.sh` | [scripts/data/lib/resilience_helpers.sh:23-82](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L23-L82) |
| Verified cleanup | Deletes local payloads only when a byte-identical S3 copy is confirmed | `background-cleanup.sh`, `verify_s3_cleanup.py` | [scripts/data/automation/background-cleanup.sh:8-15](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/background-cleanup.sh#L8-L15) |

## The three data streams

Each stream has its own queue folder, its own filename namespace, and its own sidecar format. They never share state, so a failure in one never blocks another ([docs/DEVELOPER-WIKI.md:109-111](https://github.com/ComDevNet/cdn-auto/blob/main/docs/DEVELOPER-WIKI.md#L109-L111)).

| Stream | Input | Processor | Queue stage | S3 destination | Source |
|--------|-------|-----------|-------------|----------------|--------|
| RACHEL | Apache / OC4D / D-Hub access logs, chosen by `SERVER_VERSION` | `log.py`, `logv2.py`, `castle.py`, `dhub.py`, `log-v6.py` | `RACHEL` | `{S3_BUCKET}/{S3_SUBFOLDER}/RACHEL/…` | [scripts/data/automation/runner.sh:129-195](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L129-L195), [scripts/data/lib/s3_helpers.sh:62-77](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L62-L77) |
| ModuleGaze | `/var/log/modulegaze/modulegaze-sessions*` | `modulegaze.py` | `ModuleGaze` | `{S3_BUCKET}/{S3_SUBFOLDER}/ModuleGaze/…` | [scripts/data/automation/runner.sh:242-312](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L242-L312) |
| OC4D assessments | Postgres `oc4d_db` first, HTTP API fallback | `assessment.py` | `OC4DAssessments` | `s3://{OC4D_BUCKET}/{parentOrg}/Assessments/…` and `…/MarkingSchemes/…` | [scripts/data/automation/runner.sh:314-441](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L314-L441), [scripts/data/lib/oc4d_assessment_helpers.sh:72-86](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L72-L86) |

The assessment stream is gated by `OC4D_ASSESSMENTS_ENABLED` ([scripts/data/lib/oc4d_assessment_helpers.sh:126-128](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L126-L128)) and defaults to `0` ([scripts/data/automation/runner.sh:71](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L71)). The ModuleGaze stream defaults to enabled ([scripts/data/automation/runner.sh:68](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L68)).

## Runtime lifecycle

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#2d333b','primaryBorderColor':'#6d5dfc','primaryTextColor':'#e6edf3','lineColor':'#8b949e','actorBkg':'#2d333b','actorBorder':'#6d5dfc','actorTextColor':'#e6edf3','signalColor':'#8b949e','signalTextColor':'#e6edf3','noteBkgColor':'#161b22','noteBorderColor':'#30363d','noteTextColor':'#e6edf3','sequenceNumberColor':'#e6edf3','labelBoxBkgColor':'#2d333b','labelTextColor':'#e6edf3','loopTextColor':'#e6edf3'}}}%%
sequenceDiagram
  autonumber
  participant HT as v5-log-harvester.timer
  participant HW as run_v5_log_harvester.sh
  participant R as runner.sh
  participant Q as 00_UPLOAD_QUEUE
  participant DT as v5-log-dispatcher.timer
  participant DW as run_v5_log_dispatcher.sh
  participant S3 as AWS S3

  HT->>HW: fire (boot+2min, then every interval)
  HW->>HW: flock -w 900 on .automation.lock
  HW->>R: runner.sh harvest
  R->>R: storage gate, memory tier gate
  R->>Q: queue_one / queue_oc4d_one into pending
  R->>Q: write .last_harvest_ok
  DT->>DW: fire (boot+5min, then 60s after each run)
  DW->>DW: flock -n on .automation.lock
  DW->>R: runner.sh dispatch
  R->>R: memory gate, upload window, has_internet
  R->>Q: flush_all_queues
  Q->>S3: aws s3 cp pending files
  S3-->>Q: success moves item to completed
  R->>Q: write .last_upload_ok if all stages succeeded
```

<!-- Sources: scripts/data/automation/install.sh:78-111, scripts/data/automation/install.sh:193-249, scripts/data/automation/runner.sh:443-487, scripts/data/lib/s3_helpers.sh:383-455 -->

Key facts that this diagram encodes:

- The wrappers `run_v5_log_harvester.sh` and `run_v5_log_dispatcher.sh` are **generated** by the installer, not checked in ([scripts/data/automation/install.sh:73-111](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L73-L111)).
- The harvester waits up to 900 s for the shared lock and then skips; the dispatcher uses a non-blocking `flock -n` and skips immediately ([scripts/data/automation/install.sh:84](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L84), [scripts/data/automation/install.sh:101](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L101)).
- The installed dispatcher timer re-fires 60 s after each run (`OnUnitInactiveSec=60s`) ([scripts/data/automation/install.sh:242-243](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L242-L243)). `configure.sh` rewrites both timers through drop-ins ([scripts/data/automation/configure.sh:526-583](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L526-L583)).
- Both services run as user `pi` with CPU/IO throttling and OOM limits ([scripts/data/automation/install.sh:166-191](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L166-L191)).

See [Harvest and Dispatch](harvest-dispatch.md) for the gate-by-gate walk-through and [Queue Protocol](queue-protocol.md) for the file-level state machine.

## Entry points

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#2d333b','primaryBorderColor':'#6d5dfc','primaryTextColor':'#e6edf3','lineColor':'#8b949e','secondaryColor':'#161b22','tertiaryColor':'#161b22','clusterBkg':'#161b22','clusterBorder':'#30363d','edgeLabelBackground':'#161b22'}}}%%
flowchart LR
  ROOT["main.sh<br>root menu"]
  ROOT --> U["1 Update<br>scripts/update/main.sh"]
  ROOT --> V["2 VPN<br>scripts/vpn/main.sh"]
  ROOT --> D["3 Data<br>scripts/data/main.sh"]
  ROOT --> SY["4 System<br>scripts/system/main.sh"]
  ROOT --> T["5 Troubleshoot<br>scripts/troubleshoot/main.sh"]
  ROOT --> DB["6 Database<br>scripts/database/main.sh"]
  D --> D1["1 Start<br>data/all.sh"]
  D --> D2["2 Collect"]
  D --> D3["3 Process"]
  D --> D4["4 Upload"]
  D --> D5["5 Automation<br>data/automation/main.sh"]
  D5 --> A1["Install: automation/install.sh"]
  D5 --> A2["Status: status.sh"]
  D5 --> A3["Configure: configure.sh"]
  D5 --> A4["Flush: flush_queue.sh"]
  D5 --> A5["Repair / Recover / Backfill"]

  style ROOT fill:#2d333b,stroke:#6d5dfc,color:#e6edf3
  style D5 fill:#2d333b,stroke:#6d5dfc,color:#e6edf3
```

<!-- Sources: main.sh:31-71, scripts/data/main.sh:29-70, scripts/data/automation/main.sh:33-92, scripts/data/all.sh:14-18 -->

| Entry point | What it does | Source |
|-------------|--------------|--------|
| `main.sh` | Changes into its own directory, prints the 7-option root menu, dispatches via `case` | [main.sh:7](https://github.com/ComDevNet/cdn-auto/blob/main/main.sh#L7), [main.sh:44-71](https://github.com/ComDevNet/cdn-auto/blob/main/main.sh#L44-L71) |
| `scripts/data/main.sh` | Data menu: Start (all-in-one), Collect, Process, Upload, Automation | [scripts/data/main.sh:29-33](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/main.sh#L29-L33) |
| `scripts/data/all.sh` | One-shot manual run; picks `all/v1..v5/collection.sh` (Server v4, Server v5, Server v6, D-Hub, ModuleGaze) | [scripts/data/all.sh:14-18](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/all.sh#L14-L18), [scripts/data/all.sh:28-44](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/all.sh#L28-L44) |
| `scripts/data/automation/main.sh` | Nine-option automation menu (install, status, configure, flush, repair, recover, backfill, back, exit) | [scripts/data/automation/main.sh:33-39](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/main.sh#L33-L39) |
| `runner.sh [mode]` | Headless entry used by systemd wrappers; `CDN_AUTO_MODE` env also selects mode | [scripts/data/automation/runner.sh:20](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L20) |
| `flush_queue.sh` | Force-flush with `FORCE_UPLOAD=1`, bypassing the window | [scripts/data/automation/flush_queue.sh:40](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/flush_queue.sh#L40) |

The installer symlinks `main.sh` as the `cdn-auto` command in both `~/bin` and `/usr/local/bin` ([install.sh:53-54](https://github.com/ComDevNet/cdn-auto/blob/main/install.sh#L53-L54)). Note the `/usr/local/bin` link target is hardcoded to `/home/pi/cdn-auto/main.sh`.

## Design principles (as implemented)

| Principle | Implementation | Source |
|-----------|----------------|--------|
| Harvest never needs the network | `run_harvest` has no `has_internet` call; only `run_dispatch` does | [scripts/data/automation/runner.sh:443-465](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L443-L465), [scripts/data/automation/runner.sh:475](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L475) |
| Fail soft per stream | RACHEL and ModuleGaze failures `return 0` after a warning, so the next stage still runs | [scripts/data/automation/runner.sh:131-137](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L131-L137), [scripts/data/automation/runner.sh:202-206](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L202-L206) |
| Crash recovery on every entry | `prepare_queue_dirs` is called at runner start and by every queue/flush function | [scripts/data/automation/runner.sh:102](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L102), [scripts/data/lib/s3_helpers.sh:227-241](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L227-L241) |
| Resource-aware on 2 GB devices | Light/full harvest tiers keyed on `MemAvailable`; disk-pressure pause marker | [scripts/data/lib/resilience_helpers.sh:35-82](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L35-L82) |
| Idempotent assessments | State recorded only after a successful S3 upload | [scripts/data/lib/oc4d_assessment_helpers.sh:143-179](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L143-L179), [scripts/data/lib/oc4d_assessment_helpers.sh:335](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L335) |
| Never delete on age alone | `purge_completed_queue` is a no-op; verified cleanup removes only byte-identical cloud copies | [scripts/data/lib/s3_helpers.sh:208-212](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L208-L212), [scripts/data/automation/verify_s3_cleanup.py:117-150](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/verify_s3_cleanup.py#L117-L150) |

## Configuration surface

`runner.sh` reads `config/automation.conf` directly, or via `sudo cat` into a `chmod 600` temp file when the caller lacks read permission ([scripts/data/automation/runner.sh:22-43](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L22-L43)). Key defaults baked into the runner:

| Key | Default | Source |
|-----|---------|--------|
| `SERVER_VERSION` | `v2` | [scripts/data/automation/runner.sh:48](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L48) |
| `SCHEDULE_TYPE` | `daily` | [scripts/data/automation/runner.sh:54](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L54) |
| `RUN_INTERVAL` / `HARVEST_INTERVAL` | `86400` / `3600` | [scripts/data/automation/runner.sh:55-56](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L55-L56) |
| `UPLOAD_WINDOW` | `always` for `near_realtime`/`rolling`, `00:00-01:00` for `daily`, else `always` | [scripts/data/automation/runner.sh:58-67](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L58-L67) |
| `OC4D_BUCKET` | `oc4d-raw-reports` | [scripts/data/automation/runner.sh:81](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L81) |
| `OC4D_UPLOAD_MODE` | `direct_s3` (other values warn and fall back) | [scripts/data/automation/runner.sh:83](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L83), [scripts/data/automation/runner.sh:320-322](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L320-L322) |

## Scope boundaries

| In scope | Out of scope (per repo wiki) |
|----------|------------------------------|
| Harvest/dispatch automation, CSV/S3 contracts, systemd installers, OC4D DB backup scripts, interactive menus | `oc4d-server` Prisma migrations, cloud Lambdas/DynamoDB, Docker images, Terraform, CI |

Source: [docs/DEVELOPER-WIKI.md:11-12](https://github.com/ComDevNet/cdn-auto/blob/main/docs/DEVELOPER-WIKI.md#L11-L12). Cloud ingest behaviour (S3 `OBJECT_CREATED` → Lambda → DynamoDB for `RACHEL`/`Kolibri` keys only) is documented there as verified against a sibling `oc4d` checkout ([docs/DEVELOPER-WIKI.md:965-1019](https://github.com/ComDevNet/cdn-auto/blob/main/docs/DEVELOPER-WIKI.md#L965-L1019)); [Unverified] from within this repository, because that code is not present here.

## Where the repository wiki and the code disagree

| Topic | `DEVELOPER-WIKI.md` says | Code says | Source |
|-------|--------------------------|-----------|--------|
| Dispatcher timer cadence | `OnCalendar=hourly` ([docs/DEVELOPER-WIKI.md:1068](https://github.com/ComDevNet/cdn-auto/blob/main/docs/DEVELOPER-WIKI.md#L1068)) | `OnBootSec=5min` + `OnUnitInactiveSec=60s` | [scripts/data/automation/install.sh:242-243](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L242-L243) |
| Lock behaviour | All wrappers `flock -w 900` ([docs/DEVELOPER-WIKI.md:267](https://github.com/ComDevNet/cdn-auto/blob/main/docs/DEVELOPER-WIKI.md#L267)) | Dispatcher uses `flock -n` | [scripts/data/automation/install.sh:101](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L101) |
| Harvest gating | Not described in §7 | Storage and memory gates run before any collection | [scripts/data/automation/runner.sh:445-452](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L445-L452) |

When they disagree, this wiki follows the code.

## References

- [scripts/data/automation/runner.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh)
- [scripts/data/automation/install.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh)
- [scripts/data/lib/s3_helpers.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh)
- [scripts/data/lib/oc4d_assessment_helpers.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh)
- [scripts/data/lib/resilience_helpers.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh)
- [main.sh](https://github.com/ComDevNet/cdn-auto/blob/main/main.sh)
- [docs/DEVELOPER-WIKI.md](https://github.com/ComDevNet/cdn-auto/blob/main/docs/DEVELOPER-WIKI.md)

## Related Pages

| Page | Relationship |
|------|-------------|
| [Harvest and Dispatch](harvest-dispatch.md) | Gate-by-gate detail of the two run modes introduced here |
| [Queue Protocol](queue-protocol.md) | The durable queue that decouples harvest from dispatch |
| [Repository Structure](repository-structure.md) | Directory map and sourcing relationships |
| [Project Overview](../01-getting-started/overview.md) | Non-technical introduction and install pointers |
| [Collection and Processing](../03-data-pipeline/collection-and-processing.md) | Per-stream collection, processors and time-window filtering |
| [OC4D Assessments](../03-data-pipeline/assessments.md) | Assessment harvesting, identity resolution, marking schemes |
| [Systemd and Scheduling](../06-operations/systemd-and-scheduling.md) | Installed units and timer drop-ins |
| [Upload and S3](../03-data-pipeline/upload-and-s3.md) | S3 key contracts and what the cloud ingests |
| [Configuration Reference](../04-configuration/automation-conf.md) | `automation.conf` keys referenced above |
| [External Systems](../05-integrations/external-systems.md) | S3, Postgres, oc4d-server, ModuleGaze |
| [Troubleshooting](../06-operations/troubleshooting.md) | Symptoms and fixes for stalled pipelines |
| [Contributor Guide](../onboarding/contributor-guide.md) | Dev setup and codebase tour |

---
title: Staff Engineer Guide
description: The core design insight of cdn-auto (harvest/dispatch separation over a durable on-disk queue), its invariants, failure modes, trade-offs, and a recommended reading order for engineers who will own or evaluate it.
outline: deep
---

# Staff Engineer Guide

**Audience:** staff and principal engineers who need to judge the design quickly, then own it. Read time about 45 minutes. If you want to change code, also read the [Contributor guide](./contributor-guide.md).

## The core insight

> **Collecting data and delivering data are different problems with different failure modes. Join them with a durable, inspectable queue on local disk, and every failure in the field becomes a delay instead of a loss.**

The system is a store-and-forward pipeline for devices that lose power, lose internet, have 2 GB of RAM and a small SD card, and have no operator nearby. The original design ran collect, filter and upload as one scheduled job. The in-repo goal brief names the flaw: if the Pi is off at the upload moment, on-period data is "missed or delayed" ([.cursor/goal-harvest-upload-decouple.md](https://github.com/ComDevNet/cdn-auto/blob/main/.cursor/goal-harvest-upload-decouple.md#L1)). The fix was a **harvester** and a **dispatcher** that never call each other and communicate only through directories ([ADR-001](../09-decisions/adrs.md#adr-001-split-harvest-from-upload), [ADR-002](../09-decisions/adrs.md#adr-002-durable-per-stage-queue-with-four-states)).

Everything else follows from it:

| Consequence | How it shows up |
|-------------|-----------------|
| The queue is the source of truth, not process memory | State is directory membership; recovery is a re-scan at the start of every run ([s3_helpers.sh:183-243](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L183)) |
| Upload must be idempotent-ish and retry-safe | Failure moves a file back to `pending/`; success moves it to `completed/` ([s3_helpers.sh:407-424](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L407)) |
| Deletion must be conservative | Local files are removed only after S3 proves an identical object ([ADR-005](../09-decisions/adrs.md#adr-005-never-delete-local-data-until-s3-proves-it)) |
| Resource pressure must degrade, not crash | Tiered memory floors and a disk gate with hysteresis ([ADR-006](../09-decisions/adrs.md#adr-006-tiered-memory-gates-and-a-disk-gate)) |
| Two timers need one mutual-exclusion point | A shared `flock` ([ADR-003](../09-decisions/adrs.md#adr-003-one-shared-lock-between-harvest-and-dispatch)) |

## Architecture

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#1e293b','primaryTextColor':'#e2e8f0','primaryBorderColor':'#475569','lineColor':'#94a3b8','secondaryColor':'#0f172a','tertiaryColor':'#111827','background':'#0b1020','edgeLabelBackground':'#0b1020'}}}%%
flowchart LR
  subgraph SRC["Sources on the Pi"]
    L1["Web logs<br/>/var/log/oc4d, apache2, dhub"]
    L2["ModuleGaze sessions"]
    DB[("oc4d_db Postgres")]
  end
  subgraph HV["Harvest (hourly+, under flock)"]
    G["Gates: disk, RAM tier"]
    PR["Processors (Python)<br/>logv2 / log-v6 / dhub / modulegaze / assessment"]
    FL["Window filter<br/>time_window.py"]
  end
  subgraph QU["Durable queue (00_UPLOAD_QUEUE)"]
    P["pending"] --> U["uploading"] --> C["completed"]
    U -. "failure or crash" .-> P
  end
  subgraph DP["Dispatch (~60 s cadence, flock -n)"]
    W{"window open?<br/>online? RAM?"}
    AW["aws s3 cp<br/>timeout + 1 MB/s cap"]
  end
  subgraph VC["Verified cleanup (6h, idle priority)"]
    V["head-object + SHA-256<br/>then delete local"]
  end
  S3[("Amazon S3")]
  L1 --> G
  L2 --> G
  DB --> G
  G --> PR --> FL --> P
  C --> V
  P --> W --> AW --> S3
  S3 --> V
  style SRC fill:#0f172a,stroke:#334155,color:#e2e8f0
  style HV fill:#0f2a44,stroke:#3b82f6,color:#bfdbfe
  style QU fill:#2a1a0b,stroke:#a16207,color:#fde68a
  style DP fill:#0f2a44,stroke:#3b82f6,color:#bfdbfe
  style VC fill:#1e1b3a,stroke:#7c3aed,color:#ddd6fe
  style S3 fill:#052e1c,stroke:#16a34a,color:#bbf7d0
```

Control plane: systemd `Type=oneshot` services fired by timers; the harvester is `OnBootSec=2min, OnUnitActiveSec=1h`, the dispatcher `OnBootSec=5min, OnUnitInactiveSec=60s`, and `configure.sh` rewrites both with drop-ins ([install.sh:192-215,236-250](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L192), [configure.sh:538-575](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L538)). Resource caps per unit: harvest 50% CPU and 768 MiB, dispatch 50% CPU and 384 MiB, cleanup 20% CPU and 256 MiB at idle I/O priority ([install.sh:173-182,217-226](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L173), [install-safeguards.sh:21-39](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install-safeguards.sh#L21)).

## Invariants (what must always hold)

| # | Invariant | Enforced by | Pinned by test |
|---|-----------|-------------|----------------|
| I1 | A queued payload is never half-written | Copy to a hidden `.tmp`, `cmp`, then `mv` ([s3_helpers.sh:312-324](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L312)) | cleanup route fault injection |
| I2 | Source data survives a failed enqueue | Processed folder kept when copy fails ([s3_helpers.sh:319-323](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L319)) | [test_cleanup_routes.sh:138-155](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_cleanup_routes.sh#L138) |
| I3 | A completed name is not re-enqueued | `queue_one` skip ([s3_helpers.sh:304-308](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L304)) | [test_queue_states.sh:69-82](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_queue_states.sh#L69) |
| I4 | An interrupted upload is retried, not lost | Recovery in `prepare_queue_dirs` | [test_resilience.sh:32-37](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_resilience.sh#L32) |
| I5 | Local data is deleted only if cloud size and hash match | `verify_s3_cleanup.py` | [test_verified_cleanup.py](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/test_verified_cleanup.py) |
| I6 | An assessment ID is recorded as delivered only after S3 success | `flush_oc4d_queue` | partly; see gaps |
| I7 | Harvest and dispatch do not mutate the queue at once | `flock` in wrappers | not unit-testable off-device |
| I8 | No queue file exceeds 100 MiB | `queue_one` refusal | [test_cleanup_routes.sh:159-166](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_cleanup_routes.sh#L159) |

## The data model you actually have

There is no database. The "schema" is a directory convention plus sidecars:

```text
00_DATA/00_UPLOAD_QUEUE/
  .automation.lock                       # flock target
  .last_harvest_ok  .last_upload_ok  .last_dispatch_* .harvest_storage_paused ...   # markers
  RACHEL/            {pending,uploading,completed,failed}/<export>.csv[.cdnrun]
  ModuleGaze/        {pending,uploading,completed,failed}/<export>.csv[.cdnrun]
  OC4DAssessments/   {pending,uploading,completed,failed}/<file>.csv|.json  + .oc4dkey [+ .s3receipt]
```

Identity of a RACHEL/ModuleGaze item is its **file name**, which embeds device, schedule stamp and window. That makes dedup cheap and rename-atomic, and it means correctness leans on stable naming (see [Trade-offs](#trade-offs-and-what-i-would-challenge)). OC4D items carry their S3 key in a sidecar and are deduplicated on payload plus key plus scheme version ([oc4d_assessment_helpers.sh:222-253](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L222)).

Full protocol: [Queue protocol](../02-architecture/queue-protocol.md).

## Concurrency model

| Actor | Lock behavior | Consequence |
|-------|---------------|-------------|
| Harvester wrapper | Waits up to 900 s for the lock | Rides out a long dispatch; skips (logged) if still held |
| Dispatcher wrapper | `flock -n`, skips if held | Never queues behind a harvest; retries about 60 s after finishing |
| Verified cleanup | Non-blocking lock; yields; rechecks fingerprint before delete | Cannot race an uploader ([verify_s3_cleanup.py:118-152](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/verify_s3_cleanup.py#L118)) |
| `flush_queue.sh` (manual) | **No lock** | A manual flush during a tick can interleave with the dispatcher; `prepare_queue_dirs` would move an in-flight `uploading/` file back to pending (derived from the code; not exercised) |
| Repair and recover | Stop timers first, restore afterwards | Operator-driven mutual exclusion ([repair_storage_blowup.sh:186-197](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/repair_storage_blowup.sh#L186)) |

The shared lock is a single point of contention by design. Wrapper code: [install.sh:76-125](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L76). Deeper treatment: [Harvest and dispatch](../02-architecture/harvest-dispatch.md), [Systemd and scheduling](../06-operations/systemd-and-scheduling.md).

## Failure modes and responses

| Failure | Detection | Response | Residual risk |
|---------|-----------|----------|---------------|
| Power cut mid-harvest | Orphan `.tmp` and `uploading/` on next run | Cleaned and recovered by `prepare_queue_dirs` | Raw logs for that run may be collected again on the next harvest; dedup by file name limits duplicate uploads |
| Power cut mid-upload | File in `uploading/` | Back to `pending/`, re-uploaded | S3 object overwritten with identical content (same key) |
| No internet | DNS/HTTPS probe fails | `[dispatch] Offline`, items stay queued ([runner.sh:110-116,475-479](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L110)) | Disk grows until link returns |
| Disk filling | Gate at 5 GiB free or 90% used | Collection pauses, marker written; resumes at 8 GiB and 85% | Queue itself does not shrink without verified cleanup |
| RAM pressure | `MemAvailable` tiers | Light harvest (assessments only) or deferral | RACHEL/ModuleGaze lag on a busy 2 GB Pi |
| Runaway export growth | 100 MiB cap | Refuse and drop that export | Data for that window is lost to cloud; source logs remain ([ADR-011](../09-decisions/adrs.md#adr-011-repair-tools-default-to-dry-run)) |
| Bad upload window string | Regex mismatch | Logs a warning and treats the window as **always open** ([s3_helpers.sh:343-346](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L343)) | Fail-open: uploads outside the intended window |
| Postgres unreachable | `psql` and docker errors | Falls back to HTTP API; otherwise logs a warning and continues other stages | Assessments delayed |
| S3 object differs from local | Hash or size mismatch | Local copy retained | Changing near-realtime files stay until they match |
| Credentials lost or expired | `aws` errors in log | Items stay pending | Silent on the cloud side; see [Troubleshooting](../06-operations/troubleshooting.md) |

## Trade-offs and what I would challenge

**1. Files and directories instead of a real queue or SQLite.** Wins: inspectable with `ls`, trivial recovery, zero dependencies, rename atomicity. Costs: identity by file name; metadata in sidecars that can orphan (the code warns on a missing `.oc4dkey` and leaves the item); no transactional multi-file moves. SQLite would remove the sidecar class of bug but add a binary state store that field techs cannot read.

**2. Bash for orchestration.** Wins: native to the Pi, easy to run from a menu, no runtime to install. Costs: weak error handling (`set -e` interactions), stringly-typed contracts, config loaded with `source` (code execution, [Security S-3](../08-security/security.md#finding-s-3-the-config-file-is-executed-inferred)), and the only tests are bash scripts that source the same helpers. Python already handles the logic-heavy parts; moving orchestration there would be the natural next step if the team grows.

**3. Today-to-now near-realtime exports.** Each export repeats the earlier part of the day so cloud ingest, which overwrites day maps per CSV, never loses hours ([time_window.py:104-107](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/time_window.py#L104)). Cost: upload volume grows through the day, and any re-import bug compounds (the code comment calls it an "exponential re-import blowup", [s3_helpers.sh:292](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L292)). That is exactly what produced multi-GiB files ([repair_storage_blowup.sh:5-12](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/repair_storage_blowup.sh#L5)). The 100 MiB cap is a circuit breaker, not a fix; the fix is in the processors and is tested.

**4. Verified cleanup instead of delete-after-upload.** Safer, but it makes disk usage a function of cleanup cadence (6 h) and of file stability. Files that keep changing are retained by design.

**5. Hard-coded `/home/pi/cdn-auto`.** Simple for an imaged fleet, brittle for anything else ([ADR-014](../09-decisions/adrs.md#adr-014-shell-sourced-config-and-a-fixed-install-path)).

**6. At-least-once delivery.** Retries and crash recovery can re-upload. Object keys make most repeats harmless overwrites; assessment keys include a timestamp, so a repeat is a new object (inferred from the key shape).

**7. DB-first coupling.** Reading Postgres directly avoids stored admin passwords, but binds this repo to `oc4d-server`'s schema and container name, and the fallback uses `sudo docker exec`.

**8. No CI.** The tests are good and offline, but nothing runs them automatically, and large parts of the control plane (installers, systemd, DB scripts) have no tests ([Testing guide: Gaps](../07-testing/testing-guide.md#gaps-and-what-needs-a-pi)).

**9. Operational blind spot.** There is no push-based alerting from the device. A Pi with broken credentials looks healthy locally. The code writes markers (`.last_upload_ok`, `.last_dispatch_error`) but nothing in this repository reads them off-box; fleet monitoring would have to be built on top.

## Known drift and debt

- DEVELOPER-WIKI differs from the code on the dispatcher timer, `failed/` handling, completed purge, dispatcher lock and memory/disk gates; the wiki set follows the code ([Overview](../01-getting-started/overview.md)).
- Repair script's timer-name handling and a stale comment in `configure.sh` are logged in [Systemd and scheduling: Known inconsistencies](../06-operations/systemd-and-scheduling.md#known-inconsistencies).
- `pre-restore-*` DB snapshots are never rotated ([Database backup](../06-operations/database-backup.md)).
- Two secret-bearing config paths are not gitignored ([Security S-1](../08-security/security.md#finding-s-1-two-secret-bearing-paths-are-not-gitignored-observed)).
- Compiled `.pyc` files are tracked in git.
- Cloud ingest currently uses only `RACHEL` keys per the developer wiki, so assessment and ModuleGaze uploads are stored but not yet charted; that belongs to the sibling `oc4d` repo and was not re-verified here ([DEVELOPER-WIKI.md:999-1017](https://github.com/ComDevNet/cdn-auto/blob/main/docs/DEVELOPER-WIKI.md#L999)).

## Recommended reading order (about 90 minutes of code)

| Step | Read | Why |
|------|------|-----|
| 1 | [Overview](../01-getting-started/overview.md) and [ADRs](../09-decisions/adrs.md) | The shape and the reasons |
| 2 | [runner.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh) lines 443-506 | The two modes in 60 lines |
| 3 | [s3_helpers.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh) 132-336, 383-455 | The queue state machine |
| 4 | [resilience_helpers.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh) | Gates and the upload wrapper |
| 5 | [test_queue_states.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_queue_states.sh) and [test_resilience.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_resilience.sh) | The behavioral spec |
| 6 | [time_window.py](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/time_window.py) | Schedule semantics |
| 7 | [verify_s3_cleanup.py](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/verify_s3_cleanup.py) | The deletion safety argument |
| 8 | [install.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh) (wrappers, units) | The control plane |
| 9 | [oc4d_assessment_helpers.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh) and [assessment.py](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py) | The most complex stage |
| 10 | [Security](../08-security/security.md) | The attack surface and findings |

## Questions to ask the maintainers

1. What is the fleet size, and how do you learn that a device is silently failing?
2. Is a path-agnostic install wanted ([ADR-014](../09-decisions/adrs.md#adr-014-shell-sourced-config-and-a-fixed-install-path))?
3. Is the cloud going to ingest assessments and ModuleGaze, and does the S3 key contract change when it does?
4. Should `flush_queue.sh` take the shared lock?
5. Is Kolibri truly retired ([ADR-012](../09-decisions/adrs.md#adr-012-kolibri-removed-from-the-streams))?

## Related Pages

- [Onboarding hub](./index.md)
- [Contributor guide](./contributor-guide.md)
- [System overview](../02-architecture/system-overview.md)
- [Harvest and dispatch](../02-architecture/harvest-dispatch.md)
- [Queue protocol](../02-architecture/queue-protocol.md)
- [Architecture decisions](../09-decisions/adrs.md)
- [Security](../08-security/security.md)
- [Testing guide](../07-testing/testing-guide.md)

---
title: Architecture Decision Records
description: Decisions that shaped cdn-auto, each tied to code, commits, or docs as evidence. Decisions whose reasoning is not recorded are labeled Inferred.
outline: deep
---

# Architecture Decision Records

These records explain **why the system looks the way it does**. Each one lists the evidence that supports it. The repository has no formal ADR files, so the context and consequences below are reconstructed from code, commit messages, the CHANGELOG, and in-repo goal documents.

**How to read the status labels**

| Label | Meaning |
|-------|---------|
| **Evidenced** | The decision, and the reason, are stated in a commit message, a doc, or a code comment |
| **Evidenced (decision), Inferred (reason)** | The code clearly does this, but nobody wrote down why; the reason is our best reading |
| **Inferred** | Reconstructed from patterns in the code only; confirm with the maintainers |

Commit links use the short hash on [ComDevNet/cdn-auto](https://github.com/ComDevNet/cdn-auto).

## Index

| ADR | Decision | Status |
|-----|----------|--------|
| [001](#adr-001-split-harvest-from-upload) | Split harvest from upload | Evidenced |
| [002](#adr-002-durable-per-stage-queue-with-four-states) | Durable per-stage disk queue with four states | Evidenced |
| [003](#adr-003-one-shared-lock-between-harvest-and-dispatch) | One shared `flock` between harvest and dispatch | Evidenced |
| [004](#adr-004-near-realtime-means-today-up-to-now) | Near-realtime window is today up to now | Evidenced |
| [005](#adr-005-never-delete-local-data-until-s3-proves-it) | Delete local data only after S3 proves a byte-identical copy | Evidenced |
| [006](#adr-006-tiered-memory-gates-and-a-disk-gate) | Tiered memory gates and a disk gate | Evidenced |
| [007](#adr-007-database-first-assessment-harvest) | Database-first assessment harvest | Evidenced |
| [008](#adr-008-record-uploaded-ids-only-after-s3-success) | Record uploaded IDs only after S3 success | Evidenced |
| [009](#adr-009-auto-map-students-and-fall-back-to-unassigned) | Auto-map students; fall back to `unassigned` | Evidenced |
| [010](#adr-010-s3-is-the-only-data-destination) | S3 is the only data destination | Evidenced |
| [011](#adr-011-repair-tools-default-to-dry-run) | Repair tools default to dry-run | Evidenced |
| [012](#adr-012-kolibri-removed-from-the-streams) | Kolibri removed from the upload streams | Evidenced |
| [013](#adr-013-oneshot-systemd-services-driven-by-timers) | Oneshot systemd services driven by timers | Inferred |
| [014](#adr-014-shell-sourced-config-and-a-fixed-install-path) | Shell-sourced config and a fixed `/home/pi/cdn-auto` install path | Evidenced (decision), Inferred (reason) |
| [015](#adr-015-bash-plus-python-no-resident-daemon) | Bash plus Python, no resident daemon | Inferred |
| [016](#adr-016-code-is-the-source-of-truth-where-docs-drift) | Code is the source of truth where docs drift | Evidenced |

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#1e293b','primaryTextColor':'#e2e8f0','primaryBorderColor':'#475569','lineColor':'#94a3b8','secondaryColor':'#0f172a','tertiaryColor':'#111827','background':'#0b1020','edgeLabelBackground':'#0b1020'}}}%%
flowchart TD
  P1["Pi loses power and uplink"] --> A1["ADR-001 split harvest / upload"]
  A1 --> A2["ADR-002 durable queue"]
  A1 --> A3["ADR-003 shared lock"]
  A2 --> A5["ADR-005 delete only after S3 proof"]
  A4["ADR-004 today-to-now window"] --> A1
  P2["2 GB Pi, small SD card"] --> A6["ADR-006 memory and disk gates"]
  A6 --> A11["ADR-011 dry-run repair"]
  P3["OC4D lives on the Pi"] --> A7["ADR-007 DB first"]
  A7 --> A8["ADR-008 IDs after S3"]
  A7 --> A9["ADR-009 auto-map + unassigned"]
  A10["ADR-010 S3 only"] --> A2
  style P1 fill:#3b1d1d,stroke:#dc2626,color:#fecaca
  style P2 fill:#3b1d1d,stroke:#dc2626,color:#fecaca
  style P3 fill:#3b1d1d,stroke:#dc2626,color:#fecaca
  style A1 fill:#0f2a44,stroke:#3b82f6,color:#bfdbfe
  style A2 fill:#0f2a44,stroke:#3b82f6,color:#bfdbfe
  style A3 fill:#0f2a44,stroke:#3b82f6,color:#bfdbfe
  style A4 fill:#0f2a44,stroke:#3b82f6,color:#bfdbfe
  style A5 fill:#0f2a44,stroke:#3b82f6,color:#bfdbfe
  style A6 fill:#0f2a44,stroke:#3b82f6,color:#bfdbfe
  style A7 fill:#0f2a44,stroke:#3b82f6,color:#bfdbfe
  style A8 fill:#0f2a44,stroke:#3b82f6,color:#bfdbfe
  style A9 fill:#0f2a44,stroke:#3b82f6,color:#bfdbfe
  style A10 fill:#0f2a44,stroke:#3b82f6,color:#bfdbfe
  style A11 fill:#0f2a44,stroke:#3b82f6,color:#bfdbfe
```

---

## ADR-001: Split harvest from upload

**Status:** Evidenced

**Context.** The original automation was one scheduled job that collected, filtered and uploaded. The in-repo goal brief states the problem: if the Pi is off at upload time, "on-period data can be missed or delayed", and there was "no clean split between gather data and send data" ([.cursor/goal-harvest-upload-decouple.md:1-40](https://github.com/ComDevNet/cdn-auto/blob/main/.cursor/goal-harvest-upload-decouple.md#L1)).

**Decision.** Two systemd units and timers, `v5-log-harvester` (collect, process, enqueue) and `v5-log-dispatcher` (upload only), selected by one runner argument ([runner.sh:19-20,489-506](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L19)). The harvester timer fires 2 minutes after boot then hourly; the dispatcher starts 5 minutes after boot ([install.sh:198-199,242](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L198)). A legacy combined `v5-log-processor` timer is detected and migrated ([status.sh:142-145](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/status.sh#L142)).

**Consequences.** Collection continues while offline or outside the upload window. The price is more moving parts: two timers, a queue, markers, and a lock. Commit [0511a79](https://github.com/ComDevNet/cdn-auto/commit/0511a79) ("split harvester/dispatcher automation") landed it with the near-realtime schedules.

**Alternatives.** Keep a single job and widen its schedule (the goal brief rejects this). A resident daemon is not evidenced anywhere.

## ADR-002: Durable per-stage queue with four states

**Status:** Evidenced

**Context.** Offline retry needs files that survive reboots and half-finished uploads. An earlier layout was a flat queue; [CHANGELOG.md:23](https://github.com/ComDevNet/cdn-auto/blob/main/CHANGELOG.md#L23) records the move to `00_DATA/00_UPLOAD_QUEUE/{stage}/{state}/`.

**Decision.** Each stage (RACHEL, ModuleGaze, OC4DAssessments) has `pending/`, `uploading/`, `completed/`, `failed/`. Moves are file renames; sidecars (`.cdnrun`, `.oc4dkey`, `.s3receipt`) carry metadata. Every run calls `prepare_queue_dirs`, which migrates legacy files, removes orphan temp files and returns `uploading/` and `failed/` to `pending/` unless a same-named item already exists ([s3_helpers.sh:176-243](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L176)).

**Consequences.** Crash recovery is automatic and the state is inspectable with `ls`. Dedup is by file name, not content, for RACHEL/ModuleGaze; the closed-form behaviors are pinned by [test_queue_states.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_queue_states.sh). See [Queue protocol](../02-architecture/queue-protocol.md).

## ADR-003: One shared lock between harvest and dispatch

**Status:** Evidenced

**Context.** Two timers plus manual flushes could overlap and move or delete the same files.

**Decision.** Wrapper scripts take `flock` on `/home/pi/cdn-auto/00_DATA/00_UPLOAD_QUEUE/.automation.lock`. The harvester waits up to 900 s; the dispatcher uses non-blocking `-n` and logs "skipped ... (queue lock busy)" ([install.sh:76-111](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L76)). Commit [4e1c663](https://github.com/ComDevNet/cdn-auto/commit/4e1c663) also staggers start times.

**Consequences.** Safe against overlap with one primitive. A long harvest delays uploads; a stuck holder makes the dispatcher skip every minute, which is visible in the log. `flush_queue.sh` does not take this lock, so avoid running it during a tick ([runbooks](../06-operations/runbooks.md#_4-flush-the-upload-queue)).

## ADR-004: Near-realtime means today up to now

**Status:** Evidenced

**Context.** The daily schedule exports **yesterday** only, so dashboards were "about a day behind" ([.cursor/goal-near-realtime-dashboard.md:1-15](https://github.com/ComDevNet/cdn-auto/blob/main/.cursor/goal-near-realtime-dashboard.md#L1)).

**Decision.** `near_realtime` filters from midnight today to the current time, with a 15/30/60-minute bucketed file stamp such as `nr_20260914_1415_900s`. Within a bucket the stamp is identical, so the export is overwritten rather than multiplied ([test_time_window.py:25-41](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/test_time_window.py#L25)). Commit [2a9cadc](https://github.com/ComDevNet/cdn-auto/commit/2a9cadc) changed the earlier rolling logic to include today's whole activity.

**Why today-to-now rather than rolling slices.** A code comment records the reason ([time_window.py:104-107](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/time_window.py#L104)), and the developer wiki repeats it: "ModuleGaze cloud ingest SETs day maps from each CSV; partial-day slices would wipe earlier hours" ([DEVELOPER-WIKI.md:429](https://github.com/ComDevNet/cdn-auto/blob/main/docs/DEVELOPER-WIKI.md#L429)). Each export therefore must contain the whole day so far. That reason concerns the sibling `oc4d` repo and was not re-verified there.

**Consequences.** Fresh data, but each export repeats the earlier part of the day, and a partial day never covers earlier days, which is why [backfill](../06-operations/runbooks.md#_7-backfill-missing-s3-days) exists. The repeat-and-overwrite pattern is also what the pre-fix re-import bug amplified (ADR-011).

## ADR-005: Never delete local data until S3 proves it

**Status:** Evidenced

**Context.** Commit [bcd3831](https://github.com/ComDevNet/cdn-auto/commit/bcd3831) is titled "Keep uploads retrying and verify S3 data before cleanup". Earlier flush deleted local files after upload.

**Decision.** `purge_completed_queue` became a deliberate no-op with the comment "A successful historical upload alone is insufficient proof for deleting today's local copy" ([s3_helpers.sh:208-212](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L208)). A separate low-priority timer runs `verify_s3_cleanup.py`, which deletes a local file only when the cloud object has the same size and SHA-256, using an ETag-pinned read and a non-blocking lock, and records a JSONL audit ([verify_s3_cleanup.py:86-150](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/verify_s3_cleanup.py#L86), [install-safeguards.sh:21-39](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install-safeguards.sh#L21)).

**Consequences.** Data cannot be lost to a bad upload, at the cost of disk use until cleanup runs, and files that legitimately change (near-realtime exports) are kept until content matches. Disk pressure is handled by ADR-006.

## ADR-006: Tiered memory gates and a disk gate

**Status:** Evidenced

**Context.** Pis have 2 GB RAM and small cards. Commit [b912d9e](https://github.com/ComDevNet/cdn-auto/commit/b912d9e) records the change: "Replace the hard 768MiB MemAvailable gate with tiered floors (256 light / 512 full / 384 dispatch) so 2GB Pis keep pulling assessments when RACHEL/ModuleGaze processing must wait."

**Decision.** Harvest tiers `none/light/full` and a 384 MiB background floor; collection pauses below 5 GiB free or at ≥90% used and resumes at ≥8 GiB free and ≤85% used (hysteresis) ([resilience_helpers.sh:20-82](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L20)). Queue payloads over 100 MiB are refused ([s3_helpers.sh:292-302](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L292)). The tiers and hysteresis are tested ([test_resilience.sh:39-75](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_resilience.sh#L39)).

**Consequences.** The device degrades gracefully instead of being OOM-killed or filling the card; data stays queued. Operators must understand "deferred" log lines ([troubleshooting](../06-operations/troubleshooting.md#harvest-produces-nothing)). All thresholds are environment-tunable.

## ADR-007: Database-first assessment harvest

**Status:** Evidenced

**Context.** Pulling results over the OC4D HTTP API needs an admin credential on the device.

**Decision.** Read assessment results straight from the local Postgres first (`psql` with a resolved URL, else `docker exec` into `oc4d_db`), and fall back to the HTTP API; `OC4D_ASSESSMENT_SOURCE=api` forces the API ([assessment.py:1363-1364](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L1363)). The configure prompt states it plainly: "reads local Postgres (no admin password). API auth is fallback only." ([configure.sh:305](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L305)). Commit [0511a79](https://github.com/ComDevNet/cdn-auto/commit/0511a79) introduced it; [5fea6e6](https://github.com/ComDevNet/cdn-auto/commit/5fea6e6) added local Postgres configuration.

**Consequences.** No stored admin password on most devices. It couples cdn-auto to the container name and schema of `oc4d-server`, and the fallback uses `sudo docker` ([Security S-2/S-3](../08-security/security.md#privilege-model)).

## ADR-008: Record uploaded IDs only after S3 success

**Status:** Evidenced

**Context.** Marking an assessment result "done" at enqueue time would lose it if the upload then failed.

**Decision.** `uploaded-state.json` is written by `flush_oc4d_queue` after the S3 upload succeeds ([oc4d_assessment_helpers.sh:145,334-335](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L145)); commit [5fea6e6](https://github.com/ComDevNet/cdn-auto/commit/5fea6e6) states "record uploaded IDs only after successful uploads". Marking schemes get an additional `.s3receipt` (hash, key, version, bucket) so unchanged schemes are not re-sent and changed ones are ([oc4d_assessment_helpers.sh:222-253](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L222), [test_resilience.sh:77-87](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_resilience.sh#L77)).

**Consequences.** At-least-once delivery; a crash between upload and state write can re-upload the same result. Object keys include a timestamp, so a repeat is a new object rather than an overwrite. That last point is an inference from the key shape.

## ADR-009: Auto-map students and fall back to `unassigned`

**Status:** Evidenced

**Context.** The first design hard-failed any student or assessment without a CSV mapping. The handoff doc records the change from "Hard-fail unmapped student/assessment" to "Auto-map + `unassigned` + generated assessment IDs" ([OC4D-ASSESSMENT-INTEGRATION-TEST-HANDOFF.md:14-19](https://github.com/ComDevNet/cdn-auto/blob/main/docs/OC4D-ASSESSMENT-INTEGRATION-TEST-HANDOFF.md#L14)). Commits [a871e30](https://github.com/ComDevNet/cdn-auto/commit/a871e30) ("auto-map OC4D students from cloud") and [1fdef3b](https://github.com/ComDevNet/cdn-auto/commit/1fdef3b) ("removed mapping from codes so its not fixed") document the shift, and [CHANGELOG.md:24](https://github.com/ComDevNet/cdn-auto/blob/main/CHANGELOG.md#L24) lists it.

**Decision.** Resolve identities from the cloud roster and S3 prefixes on the DB/API path; upload unmatched students under `unassigned` for later cloud-side assignment. CSV maps remain optional overrides. The `OC4D_SOURCE_DIR` import path still hard-fails ([config/README.md:40](https://github.com/ComDevNet/cdn-auto/blob/main/config/README.md#L40), [assessment.py:451-484](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L451)).

**Consequences.** No result is dropped for missing mapping, at the cost of an admin cleanup task in the cloud.

## ADR-010: S3 is the only data destination

**Status:** Evidenced

**Context and decision.** The goal brief is explicit: destination remains "OC4D cloud via S3 (`oc4d-raw-reports` to Lambda). Do **not** POST analytics to oc4d-server. Local `http://127.0.0.1:3000` is only for pulling assessment results to harvest." ([.cursor/goal-harvest-upload-decouple.md:27](https://github.com/ComDevNet/cdn-auto/blob/main/.cursor/goal-harvest-upload-decouple.md#L27)). The near-realtime brief adds "Do not route CSV upload over ZeroTier" ([.cursor/goal-near-realtime-dashboard.md:32](https://github.com/ComDevNet/cdn-auto/blob/main/.cursor/goal-near-realtime-dashboard.md#L32)).

**Consequences.** One simple, asynchronous interface to the cloud and no inbound dependency on the Pi. Cloud-side processing is entirely decoupled; the repository documents that, today, only `RACHEL` keys feed the usage dashboard ([DEVELOPER-WIKI.md:999-1017](https://github.com/ComDevNet/cdn-auto/blob/main/docs/DEVELOPER-WIKI.md#L999); cloud behavior not re-verified).

## ADR-011: Repair tools default to dry-run

**Status:** Evidenced

**Context.** Pre-fix processors merged prior `*_access_logs.csv` exports back into `summary.csv`, roughly doubling each export per harvest until the queue held multi-GiB files ([repair_storage_blowup.sh:5-12](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/repair_storage_blowup.sh#L5)).

**Decision.** Fix the processors (tested in [test_processor_logging.py](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/test_processor_logging.py)), cap queue payloads at 100 MiB, and ship a repair tool that "defaults to dry-run; use `--apply` to delete" ([repair_storage_blowup.sh:2-3](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/repair_storage_blowup.sh#L2)). Commit [eedcd64](https://github.com/ComDevNet/cdn-auto/commit/eedcd64) added the repair menu, oversized-payload refusal and temp-file cleanup; [3c17489](https://github.com/ComDevNet/cdn-auto/commit/3c17489) added service recovery with the same dry-run default.

**Consequences.** Destructive actions need an explicit flag; source logs are treated as authoritative and bloated queue CSVs as disposable. See [Runbook 5](../06-operations/runbooks.md#_5-repair-a-storage-blowup).

## ADR-012: Kolibri removed from the streams

**Status:** Evidenced

Commit [decd158](https://github.com/ComDevNet/cdn-auto/commit/decd158) is "Remove Kolibri upload support", and the CHANGELOG records "Kolibri upload support removed from the automation streams" ([CHANGELOG.md:26](https://github.com/ComDevNet/cdn-auto/blob/main/CHANGELOG.md#L26)). The stages are now RACHEL, ModuleGaze and OC4DAssessments. A reason is not written down; treat that as unknown. The cloud ingest still recognizes a `Kolibri` key segment per the developer wiki, which is the sibling repo's concern.

## ADR-013: Oneshot systemd services driven by timers

**Status:** Inferred

**Observation.** Both automation units are `Type=oneshot` and are fired by `OnBootSec`/`OnUnitActiveSec` timers rather than running as daemons ([install.sh:172,198-199,216,242](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L172)). The DB backup uses the same pattern ([database/install.sh:40-68](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/install.sh#L40)).

**Probable reason.** Timers survive reboots, are visible in `systemctl list-timers`, and a crashed run cannot leave a hung process. Resource caps (`CPUQuota`, `MemoryMax`) apply per run. **Confirm with the maintainers.**

## ADR-014: Shell-sourced config and a fixed install path

**Status:** Evidenced (decision), Inferred (reason)

**Observation.** `automation.conf` is plain `KEY="value"` lines that the runner `source`s ([runner.sh:22-28](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L22), [configure.sh:439-471](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L439)). The lock, cleanup root and some wrappers assume the project lives at `/home/pi/cdn-auto` ([install.sh:76](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L76), [verify_s3_cleanup.py:156](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/verify_s3_cleanup.py#L156), [root install.sh:54](https://github.com/ComDevNet/cdn-auto/blob/main/install.sh#L54)).

**Probable reason.** Every device is imaged the same way, so zero-parsing config and a fixed path were the shortest working route. **Consequences:** installs elsewhere break the lock and cleanup, and config values are executed ([Security S-3](../08-security/security.md#finding-s-3-the-config-file-is-executed-inferred)). Whether a path-agnostic install is wanted is an open question.

## ADR-015: Bash plus Python, no resident daemon

**Status:** Inferred

Orchestration, queueing and systemd glue are bash; parsing, windowing, assessment mapping and verified cleanup are Python, with no framework and no database of its own. The runtime dependencies are `user-agents` and the AWS CLI; the Flask pins in `requirements.txt` are unused by the code read ([requirements.txt](https://github.com/ComDevNet/cdn-auto/blob/main/requirements.txt)). The likely reasons are Pi footprint and operability by field technicians through a text menu. This is not stated anywhere in the repository.

## ADR-016: Code is the source of truth where docs drift

**Status:** Evidenced

The handoff document opens with a status note: several sections describe the original design and are "superseded by current code. Use docs/wiki/ + DEVELOPER-WIKI.md as the canonical sources" ([OC4D-ASSESSMENT-INTEGRATION-TEST-HANDOFF.md:3-10](https://github.com/ComDevNet/cdn-auto/blob/main/docs/OC4D-ASSESSMENT-INTEGRATION-TEST-HANDOFF.md#L3)). When writing this wiki, the code disagreed with DEVELOPER-WIKI on several details (dispatcher timer, `failed/` handling, completed purge, dispatcher lock, memory/disk gates); the wiki follows the code and lists the differences in the [Overview](../01-getting-started/overview.md).

**Consequences.** When changing behavior, update the wiki page and the DEVELOPER-WIKI together, and let the tests in [Testing guide](../07-testing/testing-guide.md) pin the behavior.

---

## Open questions for maintainers

1. Should the install be path-agnostic instead of requiring `/home/pi/cdn-auto` (ADR-014)?
2. Why was Kolibri removed, and is it expected to return (ADR-012)?
3. Should the `.s3receipt` mechanism extend beyond marking schemes to RACHEL/ModuleGaze exports (ADR-005, ADR-008)?
4. Should config be parsed instead of sourced (ADR-014, Security S-3)?
5. Do `pre-restore-*` DB snapshots need rotation ([Database backup](../06-operations/database-backup.md))?

## Related Pages

- [Overview](../01-getting-started/overview.md)
- [System overview](../02-architecture/system-overview.md)
- [Harvest and dispatch](../02-architecture/harvest-dispatch.md)
- [Queue protocol](../02-architecture/queue-protocol.md)
- [Security](../08-security/security.md)
- [Staff engineer guide](../onboarding/staff-engineer-guide.md)

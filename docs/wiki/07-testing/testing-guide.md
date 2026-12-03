---
title: Testing Guide
description: The seven automated test suites in cdn-auto, what each one proves, how to run them on a laptop, how to add a test, and the gaps that still need Pi-side verification.
outline: deep
---

# Testing Guide

cdn-auto has **seven test files** and one composite validation script. All run offline on a laptop: no AWS, no OC4D, no Raspberry Pi. There is **no CI workflow** in the repository (no `.github/` directory) and no coverage gate, so these tests run only when a developer runs them.

> [!NOTE]
> The tests prove logic (queue state machine, time windows, mapping, safety rules). They do not prove real S3, systemd, Docker, or the interactive menus. See [Gaps](#gaps-and-what-needs-a-pi).

## Suites at a glance

| Suite | Language | Proves | Source |
|-------|----------|--------|--------|
| Queue states | bash | Directory layout, legacy migration, dedup, crash recovery, upload window, markers, marking-scheme refresh and upload order | [test_queue_states.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_queue_states.sh) |
| Cleanup routes | bash | When processed or raw run folders are removed, and when they are preserved | [test_cleanup_routes.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_cleanup_routes.sh) |
| Resilience | bash | Offline retry, memory tiers, disk gate with hysteresis, delivery receipts, upload timeout | [test_resilience.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_resilience.sh) |
| Assessments | Python `unittest` | Marking-scheme grouping, answer merging, subject metadata | [test_assessment.py](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/test_assessment.py) |
| Processor logging | Python `unittest` | Re-harvest does not re-import exports; bounded output on noisy input | [test_processor_logging.py](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/test_processor_logging.py) |
| Time windows | Python script with `assert` | Daily/hourly/weekly/monthly/near-realtime windows and stamps | [test_time_window.py](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/test_time_window.py) |
| Verified cleanup | Python `unittest` | S3-verified deletion refuses unsafe cases | [test_verified_cleanup.py](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/test_verified_cleanup.py) |
| Near-realtime validation | bash | Time windows plus queue, window gate and force flush | [validate_near_realtime.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/validate_near_realtime.sh) |

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#1e293b','primaryTextColor':'#e2e8f0','primaryBorderColor':'#475569','lineColor':'#94a3b8','secondaryColor':'#0f172a','tertiaryColor':'#111827','background':'#0b1020','edgeLabelBackground':'#0b1020'}}}%%
flowchart LR
  subgraph L["Offline laptop tests (automated)"]
    Q["queue_states<br/>cleanup_routes<br/>resilience"] --> S3H["lib/s3_helpers.sh<br/>resilience_helpers.sh"]
    A["test_assessment<br/>test_processor_logging"] --> PR["processors/*.py"]
    T["test_time_window"] --> TW["time_window.py"]
    V["test_verified_cleanup"] --> VC["verify_s3_cleanup.py"]
    N["validate_near_realtime"] --> TW
    N --> S3H
  end
  subgraph P["Needs a Pi (manual)"]
    I["install, configure, timers"]
    R["real S3 upload"]
    D["oc4d_db backup/restore"]
    X["repair / recover scripts"]
  end
  L -.->|"does not cover"| P
  style L fill:#0f172a,stroke:#334155,color:#e2e8f0
  style P fill:#2a1a0b,stroke:#a16207,color:#fde68a
```

## Running everything

From the repository root, with Python 3.10+ and GNU bash:

```bash
python3 -m pip install -r requirements.txt   # processors import user_agents; tests stub it where needed

bash scripts/data/lib/test_queue_states.sh
bash scripts/data/lib/test_cleanup_routes.sh
bash scripts/data/lib/test_resilience.sh

python3 scripts/data/process/processors/test_assessment.py
python3 scripts/data/process/processors/test_processor_logging.py
python3 scripts/data/automation/test_time_window.py
PYTHONDONTWRITEBYTECODE=1 python3 scripts/data/automation/test_verified_cleanup.py

bash scripts/data/automation/validate_near_realtime.sh   # prints NEAR_REALTIME_VALIDATE_OK
```

The commands are listed in [README.md:86-93](https://github.com/ComDevNet/cdn-auto/blob/main/README.md#L86) and [scripts/data/automation/README.md:136-141](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/README.md#L136).

### Observed baseline

On a Windows machine with Cygwin bash 5.3 and Python 3.14 (smoke only; Windows is not a production target): `test_assessment.py` ran 12 tests, `test_processor_logging.py` 3, `test_time_window.py` printed its PASS line, `test_verified_cleanup.py` ran 3 with 2 skipped, `test_queue_states.sh` reported 21 checks, `test_cleanup_routes.sh` 17 checks, and `test_resilience.sh` passed. Use these as a rough expectation, not a contract.

### Exit codes and output

| Suite | Pass signal | Failure signal |
|-------|-------------|----------------|
| `test_queue_states.sh`, `test_cleanup_routes.sh` | `=== Results: N passed, 0 failed ===`, exit 0 | `FAIL:` lines, exit 1 ([test_queue_states.sh:159-162](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_queue_states.sh#L159)) |
| `test_resilience.sh` | `PASS:` lines | First failed `[[ ... ]]` stops the script (`set -e`), no message beyond the explicit `FAIL:` echo ([test_resilience.sh:2,18](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_resilience.sh#L2)) |
| `unittest` modules | `OK` | tracebacks |
| `test_time_window.py` | `PASS: near_realtime + legacy schedule windows` | `AssertionError` ([test_time_window.py:43](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/test_time_window.py#L43)) |
| `validate_near_realtime.sh` | `NEAR_REALTIME_VALIDATE_OK` | non-zero exit |

## What each suite covers

### Queue states (`test_queue_states.sh`)

Sources `s3_helpers.sh` and drives the real functions against a scratch queue ([test_queue_states.sh:49-55](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_queue_states.sh#L49)).

| Section | Behavior asserted | Lines |
|---------|-------------------|-------|
| State dirs | Each stage gets `pending/uploading/completed/failed` | [57-59](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_queue_states.sh#L57) |
| Legacy migrate | Loose root or stage CSVs move into `RACHEL/pending/` | [61-67](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_queue_states.sh#L61) |
| Dedup enqueue | A newer export replaces the pending copy; a completed twin blocks re-enqueue | [69-82](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_queue_states.sh#L69) |
| Crash recovery | A file left in `uploading/` returns to `pending/` | [84-88](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_queue_states.sh#L84) |
| Upload window | `always` and zero-length windows are open; `FORCE_UPLOAD=1` bypasses | [90-106](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_queue_states.sh#L90) |
| Markers | `write_queue_marker`/`read_queue_marker` round trip | [108-110](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_queue_states.sh#L108) |
| Closed-window flush | Flush is a no-op when the window is closed | [112-123](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_queue_states.sh#L112) |
| Marking schemes | One-time refresh of legacy completed schemes; delivery version recorded on sidecar line 3; changed content replaces completed; JSON metadata uploads before the CSV | [125-156](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_queue_states.sh#L125) |

One honest caveat: the closed-window assertions depend on the wall clock. If the chosen window happens to be open, the test logs a PASS without asserting ([test_queue_states.sh:117-123](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_queue_states.sh#L117)); `validate_near_realtime.sh` does the same.

### Cleanup routes (`test_cleanup_routes.sh`)

Covers when raw and processed run folders are removed ([test_cleanup_routes.sh:67-110](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_cleanup_routes.sh#L67)):

- raw folder removal, including a trailing-slash name, and processed folder removal after an empty window;
- reserved folder `00_PROCESSED` is never removed ([line 78](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_cleanup_routes.sh#L78));
- run-name normalization for ModuleGaze folders ([line 81](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_cleanup_routes.sh#L81));
- the `.cdnrun` sidecar selects which processed workspace to clean, even when two folders share a CSV base name, with a basename fallback ([lines 90-101](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_cleanup_routes.sh#L90));
- after a durable enqueue the workspace is cleaned and the queued payload survives ([lines 107-116](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_cleanup_routes.sh#L107));
- fault injection: when `cp` fails or leaves a truncated copy, processed data is **kept** ([lines 138-155](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_cleanup_routes.sh#L138)); a 200-byte file over a 50-byte cap is refused ([lines 159-166](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_cleanup_routes.sh#L159)).

### Resilience (`test_resilience.sh`)

Uses a temp dir with an `EXIT` trap and **stubs** (`upload_one`, `df`, a fake `meminfo`, a fake `aws`), so nothing real is touched ([test_resilience.sh:6-16](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_resilience.sh#L6)).

| Scenario | Assertion |
|----------|-----------|
| Offline retry | A failing file stays pending with its `.cdnrun` sidecar; the other file still completes; after reconnect the original payload is delivered ([lines 17-30](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_resilience.sh#L17)) |
| Interrupted/failed recovery | Files in `uploading/` and `failed/` return to `pending/` ([lines 32-37](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_resilience.sh#L32)) |
| Memory tiers | 100 MB available means `none`; 300 MB means `light` and blocks background work; 600 MB means `full`; the background floor is overridable ([lines 39-60](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_resilience.sh#L39)) |
| Disk gate | 95% used pauses and writes `.harvest_storage_paused`; 82% used with 180 free stays paused (hysteresis); 70% used resumes and removes the marker ([lines 61-75](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_resilience.sh#L61)) |
| Delivery receipt | A matching `.s3receipt` deduplicates unchanged content and permits changed content ([lines 77-87](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_resilience.sh#L77)) |
| Upload timeout | A hung fake `aws` is killed after 1 s; the source file remains ([lines 89-97](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_resilience.sh#L89)) |

The disk-gate test lowers thresholds to 100/200 KB so the stubbed `df` numbers are decisive; production values are 5 GiB/8 GiB and 90%/85%.

### Assessments (`test_assessment.py`)

12 tests in `AssessmentAnswerSyncTests` ([test_assessment.py:10-306](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/test_assessment.py#L10)):

- same-named assessments with identical questions share one scheme; with different questions they get **separate** schemes (lines 11, 30, 53);
- rich review answers survive without a numeric selected index; a zero index is preserved; database IDs are merged into rich questions by ID, or by prompt when order differs (97, 128, 152);
- the review question ID beats array position, and an unanswered question never borrows another's selection (166, 183);
- all rich answer types reach the synced CSV (197);
- old state IDs are preserved during a format upgrade (245);
- subject metadata derives cloud grading fields from legacy MCQ and prefers the module category for subject name (256, 288).

### Processor logging (`test_processor_logging.py`)

Three tests that guard the storage-blowup bug class ([test_processor_logging.py:15-94](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/test_processor_logging.py#L15)):

1. Re-running `log-v6.py`, `logv2.py` and `dhub.py` three times on the same input never re-imports previously exported `*_access_logs.csv` files or stale data (header + 1 row each time); a file with no access entries does not reuse its old CSV.
2. `modulegaze.create_master_csv` merges only the explicit paths it is given, ignoring a 50-row filtered export sitting in the folder.
3. Noisy input yields bounded output while keeping access rows.

These are the regression tests for the near-realtime re-import problem handled operationally by [Runbook 5](../06-operations/runbooks.md#_5-repair-a-storage-blowup). They stub the `user_agents` module so they run without it ([test_processor_logging.py:29-31](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/test_processor_logging.py#L29)).

### Time windows (`test_time_window.py`)

Pins `now = 2026-09-14 14:22:30` and asserts ([test_time_window.py:10-43](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/test_time_window.py#L10)):

| Schedule | Expectation |
|----------|-------------|
| `daily` | stamp `13_09_2026`, ends on the 13th |
| `hourly` | the previous hour (13:00 hour) |
| `weekly` | ends on the 13th |
| `monthly` | stamp `08_2026` |
| `near_realtime` (900 s) | start `00:00:00` today, end = now, stamp `nr_20260914_1415_900s` |
| same bucket (14:28) | identical stamp, so the file name is stable within a 15-minute bucket |
| next bucket (14:30) | new stamp, same midnight start |

### Verified cleanup (`test_verified_cleanup.py`)

Uses an in-memory fake S3 client whose `get_object` insists on `IfMatch` ([test_verified_cleanup.py:10-16](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/test_verified_cleanup.py#L10)).

| Test | Behavior |
|------|----------|
| `test_hash_mismatch_and_missing_cloud_copy_preserve_local_data` | `retained_hash_mismatch` and a missing cloud object both keep local data ([line 19](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/test_verified_cleanup.py#L19)) |
| `test_cleanup_yields_to_uploader_and_rechecks_the_file` | Skipped on Windows (Linux locking). Cleanup yields to an active uploader ([line 29-30](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/test_verified_cleanup.py#L29)) |
| `test_verified_assessment_keeps_receipt_and_changed_key_is_retained` | Skipped on Windows. Assessment receipts are kept; a changed key is retained ([line 49-50](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/test_verified_cleanup.py#L49)) |

On Windows this suite therefore proves only the first case. Run it on Linux or WSL for the locking behavior.

### Near-realtime validation (`validate_near_realtime.sh`)

A composite script: it runs `test_time_window.py`, then queues a synthetic near-realtime export, checks completed-twin dedup, checks that a closed window holds pending items and that `FORCE_UPLOAD=1` opens it, and checks the harvest marker ([validate_near_realtime.sh:37-89](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/validate_near_realtime.sh#L37)). Run it after changing schedule logic.

## Side effects

- `test_queue_states.sh`, `test_cleanup_routes.sh` and `validate_near_realtime.sh` write scratch directories under `00_DATA/` (`.queue_state_test`, `.cleanup_route_test`, `.nr_validate_test`) and remove them at the end. `00_DATA` is gitignored ([.gitignore:1](https://github.com/ComDevNet/cdn-auto/blob/main/.gitignore#L1)). If a run is interrupted, delete the leftover directory.
- Python imports may create `__pycache__`; set `PYTHONDONTWRITEBYTECODE=1`.
- No test makes network calls. The tests do not read `config/automation.conf`.

## Adding a test

Follow the existing patterns rather than adding a framework:

| You changed | Add the test to | Pattern |
|-------------|-----------------|---------|
| Queue moves, dedup, sidecars, markers | `test_queue_states.sh` | `assert_eq/assert_true/assert_false` against a scratch `QUEUE_DIR`; shadow `upload_one`/`upload_oc4d_one` with shell functions as the file does at [lines 152-153](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_queue_states.sh#L152) |
| Memory/disk/timeout gates | `test_resilience.sh` | Override `CDN_AUTO_MEMINFO_FILE`, shadow `df`, shim `aws` via `PATH` |
| Raw/processed cleanup | `test_cleanup_routes.sh` | Fault-inject `cp` with a shell function |
| A processor | `test_processor_logging.py` | `runpy.run_path` with patched `argv`, temp dirs and a fake `user_agents` |
| OC4D assessment mapping or CSV shape | `test_assessment.py` | Plain `unittest`, no database required |
| Schedule or window math | `test_time_window.py` | Pass `now=` explicitly; never depend on the real clock |
| S3-verified deletion | `test_verified_cleanup.py` | Subclass the fake `Cloud` |

Keep tests deterministic: avoid the wall clock (the one known exception is the closed-window check), avoid real AWS, and never write outside a temp dir or `00_DATA/.something_test`.

## Gaps and what needs a Pi

Nothing under `scripts/` besides the files above matches a test; a repository search for tests referencing `runner.sh`, `configure.sh`, `install.sh`, `repair_storage_blowup.sh`, `recover_services_after_repair.sh`, `backfill_s3_days.sh`, or the database scripts finds none. Treat these as manually verified:

| Area | Why it matters | How to verify today |
|------|----------------|---------------------|
| `runner.sh` end-to-end (harvest, dispatch) | It orchestrates everything | `sudo systemctl start v5-log-harvester`, then `status.sh` ([Runbook 1](../06-operations/runbooks.md#_1-install-a-new-pi)) |
| `configure.sh` prompts and drop-ins | Interactive; writes root-owned files | Run on a lab Pi; read `systemctl cat` of the timers |
| systemd timers, wrapper `flock` behavior | Not exercised off-device | `systemctl list-timers`, observe skipped-tick log lines |
| Real S3 uploads and SSE | Tests stub `aws` | `configure.sh` test upload; check the object in S3 |
| DB-first assessment path | Needs Postgres in `oc4d_db` | Point `OC4D_DATABASE_URL` at a seeded DB ([DEVELOPER-WIKI.md:713](https://github.com/ComDevNet/cdn-auto/blob/main/docs/DEVELOPER-WIKI.md#L713)) |
| `repair_storage_blowup.sh` (destructive) | Dry-run is the default | Run dry-run first, read the plan ([Runbook 5](../06-operations/runbooks.md#_5-repair-a-storage-blowup)) |
| `recover_services_after_repair.sh` | Starts units, can restore DB | `--apply` is required for changes; dry-run prints `WOULD ...` |
| `backfill_s3_days.sh` | Lists real S3 | Dry-run first ([Runbook 7](../06-operations/runbooks.md#_7-backfill-missing-s3-days)) |
| Database backup/restore | Needs Docker and `oc4d_db` | `backup.sh`, then `restore.sh --list` ([database backup](../06-operations/database-backup.md)) |
| Cloud ingest of Assessments/MarkingSchemes | Lives in the sibling `oc4d` repo | See cross-repo notes in the [integration test handoff](https://github.com/ComDevNet/cdn-auto/blob/main/docs/OC4D-ASSESSMENT-INTEGRATION-TEST-HANDOFF.md) (historical; the wiki and DEVELOPER-WIKI supersede its design sections) |

The handoff document also carries a Pi E2E checklist, but its own header warns that parts describe the earlier API-only design ([OC4D-ASSESSMENT-INTEGRATION-TEST-HANDOFF.md:3-10](https://github.com/ComDevNet/cdn-auto/blob/main/docs/OC4D-ASSESSMENT-INTEGRATION-TEST-HANDOFF.md#L3)).

### Suggested improvements (not implemented)

These are recommendations, not existing behavior:

- Add a minimal CI job that runs the seven commands above on Linux (so locking tests do not skip).
- Make the closed-window assertions clock-independent by stubbing `date`.
- Add `bash -n` / ShellCheck over `scripts/**/*.sh`; the repo already carries ShellCheck source directives.
- Add a dry-run test for `repair_storage_blowup.sh` using a fake queue tree.

## Related Pages

- [Local setup](../01-getting-started/local-setup.md)
- [Quick reference](../01-getting-started/quick-reference.md)
- [Runbooks](../06-operations/runbooks.md)
- [Troubleshooting](../06-operations/troubleshooting.md)
- [Contributor guide](../onboarding/contributor-guide.md)
- [Queue protocol](../02-architecture/queue-protocol.md)

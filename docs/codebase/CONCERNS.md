# Codebase Concerns

## Core Sections (Required)

### 1) Top Risks (Prioritized)

| Severity | Concern | Evidence | Impact | Suggested action |
|----------|---------|----------|--------|------------------|
| High | Storage blowup from oversized NR/export CSVs filling Pi disks | `repair_storage_blowup.sh`, automation README, recent commits | Device becomes unusable; harvest/upload stall | Keep repair/recover/backfill menus documented; ensure installs ship size caps + logrotate |
| High | Hardcoded `/home/pi/cdn-auto` lock/log assumptions | `install.sh` wrappers | Nonstandard clone paths break flock / logging | Parameterize install path or document Pi path as mandatory |
| Medium | `assessment.py` size + high churn | Scan: 75.4KB; 11 commits/90d | Regression risk on grading/identity | Split modules; keep `test_assessment.py` green on every change |
| Medium | Unused Flask stack in `requirements.txt` | Grep: no Flask imports | Confused onboarding; larger attack/update surface | Trim requirements to used deps (`user-agents`) after confirming no out-of-tree use |
| Medium | No CI | Scan CI section empty | Regressions land unnoticed | Add GitHub Action running unit + bash smoke tests |
| Low–Med | Org-prefix / wrong-bucket misconfig | `S3_SUBFOLDER` empty → 2-segment keys skipped by cloud Lambda | Objects upload but never ingest | Configure org as `S3_SUBFOLDER`; keep buckets on watched `oc4d-raw-reports` |
| Low | Default API identifier baked into runner | `runner.sh` `OC4D_API_IDENTIFIER` default | Misleading if password later set against wrong account | Prefer empty default; force configure |

### 2) Technical Debt

| Debt item | Why it exists | Where | Risk if ignored | Suggested fix |
|-----------|---------------|-------|-----------------|---------------|
| Monolithic assessment processor | Feature accretion (DB, API, schemes, maps) | `assessment.py` | Hard reviews | Extract DB client, mapping, CSV writers |
| Legacy `all/v1..v5` script trees | Historical menu “start all” paths | `scripts/data/all/` | Confusion vs automation | Document as legacy; prefer automation |
| Leftover Python web deps | Historical requirements | `requirements.txt` | Noise | Prune after confirmation |
| Dual documentation centers | Rapid feature growth | `DEVELOPER-WIKI.md` + module READMEs | Drift | Point READMEs at `docs/wiki/` + `docs/codebase/` |
| `OC4D_UPLOAD_MODE=presigned_api` reserved | Future path not implemented | `runner.sh` warns and uses `direct_s3` | False expectations | Remove or implement |
| `QUEUE_COMPLETED_RETENTION_DAYS` unused | Flush purge became verified-cleanup based | `s3_helpers.sh` | Conf misleading | Remove var or wire it; docs now say unused |
| Cleanup timer name drift | Rename to `cdn-auto-s3-verified-cleanup` | `repair_storage_blowup.sh` default `cdn-auto-s3-cleanup.timer` | Repair may not stop live cleanup timer | Align default env / script string |
| Collect menu ModuleGaze folder name | `collection/all.sh` uses `_logs_` | vs `*_modulegaze_logs_*` expected by v5 process | Manual ModuleGaze process list empty | Prefer v5 collection or automation; or rename in `collection/all.sh` |
| Manual `upload.sh` bucket | Hard-coded `s3://rachel-upload-test` | `scripts/data/upload/upload.sh` | Easy to upload to wrong/test bucket | Point at automation flush / conf-driven path |
| Configure drops hand keys | Full conf rewrite of ~30 keys | `configure.sh` | Optional runner keys vanish after reconfigure | Documented; re-add or use unit env |
| Conf `source` execution | Values interpolated as shell | `runner.sh` `load_config` | Local code exec if conf writable / crafted input | chmod 600; avoid shell metacharacters in prompts |
| Invalid `UPLOAD_WINDOW` | Regex fail → treat as always | `s3_helpers.sh` | Silent always-on uploads | Validate in configure; ops check `status.sh` |
| `pre-restore-*` not rotated | `list_backups` only `oc4d-backup-*` | `scripts/database/lib.sh` | Disk fill under backup dir | Manual prune or extend rotate/list |

### 3) Security Concerns

| Risk | OWASP category | Evidence | Current mitigation | Gap |
|------|----------------|----------|--------------------|-----|
| Secrets in local conf files | A02 Cryptographic Failures | `automation.conf`, API credentials files | gitignore + chmod 600 guidance | No secrets manager; physical Pi access = secret access |
| AWS credentials on device | A07 Identification/Auth failures | `aws configure` in install | Standard AWS CLI files | Field device theft risk — `[ASK USER]` wipe/rotation SOP |
| Local unauthenticated APIs assumed | A01 Broken Access Control | `127.0.0.1:3000/3002` | Bound to localhost | Compromised local process can read assessments |
| `install.sh` pipes ZeroTier installer via curl\|bash | A08 Software/Data Integrity | `install.sh` | Official ZeroTier URL | Supply-chain trust on install host |
| Default admin identifier string | A07 | `runner.sh` | Password empty by default | Still a footgun if password filled later |

### 4) Performance and Scaling Concerns

| Concern | Evidence | Current symptom | Scaling risk | Suggested improvement |
|---------|----------|-----------------|-------------|-----------------------|
| Full log reprocess each harvest | `process_rachel_logs` copies + processes | CPU/IO spikes on busy sites | 2GB Pi OOM / slowness | Memory tiers already defer heavy work; continue tuning |
| Near-realtime today→now window grows through the day | `time_window.py` / README | Larger CSVs later in day | Disk/upload pressure | Size caps + verified cleanup; monitor |
| Assessment fetch caps | `OC4D_API_MAX_RESULTS` | Large DBs may truncate | Missing results | Monitor counts; paginate carefully |
| Sequential stream processing | `run_harvest` order | Longer harvest wall time | Missed windows if harvest > interval | Acceptable for Pi; avoid parallel disk thrash |

### 5) Fragile/High-Churn Areas

| Area | Why fragile | Churn signal | Safe change strategy |
|------|-------------|-------------|----------------------|
| `assessment.py` | Identity + grading edge cases | Top churn (11/90d) | Always run `test_assessment.py`; update wiki contracts |
| `runner.sh` / `install.sh` / `configure.sh` | Many env interactions | High recent commits | Pair code + conf README + wiki updates |
| `oc4d_assessment_helpers.sh` / `s3_helpers.sh` | Queue correctness critical | Elevated churn | Run `test_queue_states.sh` + resilience tests |
| Storage repair / recover / backfill scripts | Destructive ops potential | New feature area | Dry-run first; menu confirmations |

### 6) `[ASK USER]` Questions

1. [ASK USER] Should `requirements.txt` be trimmed to only `user-agents` (plus transitive `ua-parser`), or do external/local tools still import Flask from this install?
2. [ASK USER] Is `/home/pi/cdn-auto` the only supported install path, or should installers become path-agnostic?
3. [ASK USER] Are production Lambdas already on the current `oc4d` ingest handlers (ModuleGaze + Assessments + MarkingSchemes), or do some sites still run an older skip-only build?
4. [ASK USER] Should a GitHub Actions smoke-test workflow be added to this repo?
5. [ASK USER] Who owns rotating AWS keys and OC4D API passwords on field devices, and is there a documented wipe procedure?

### 7) Evidence

- `docs/codebase/.codebase-scan.txt` (churn, metrics, no CI)
- `requirements.txt` + Flask usage grep
- `scripts/data/automation/install.sh` lock path
- `scripts/data/process/processors/assessment.py`
- `docs/DEVELOPER-WIKI.md` §14
- Recent commits: storage blowup repair, recover services, S3 backfill

## Extended Sections (Optional)

### Intent vs reality (Phase 1)

| Intent (README / docs) | Reality in code |
|------------------------|-----------------|
| Edge automation for harvest + S3 upload | Matches |
| Not for Windows | Matches production path; some tests skip on win32 |
| Flask in requirements | Unused in tracked Python |
| Assessments enable cloud grading | Objects upload to watched bucket; current `oc4d` Lambda ingests Assessments/MarkingSchemes/ModuleGaze when keys match (wiki §14) |

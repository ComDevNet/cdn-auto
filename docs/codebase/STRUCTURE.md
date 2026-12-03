# Codebase Structure

## Core Sections (Required)

### 1) Top-Level Map

| Path | Purpose | Evidence |
|------|---------|----------|
| `main.sh` | Root interactive menu | `main.sh` |
| `install.sh` | First-time Pi bootstrap (packages, AWS, symlink, permissions) | `install.sh` |
| `exit.sh` | Menu exit helper | `exit.sh` |
| `requirements.txt` | Python dependency pins | `requirements.txt` |
| `README.md` / `CHANGELOG.md` | Project overview + release notes | root |
| `config/` | Generated `automation.conf` + OC4D map/credential templates | `config/README.md` |
| `docs/` | Developer wiki, handoff notes, codebase knowledge, wiki | `docs/` |
| `scripts/data/` | Collect → process → upload → automation pipeline | `scripts/data/README.md` |
| `scripts/database/` | OC4D Postgres backup/restore/timer | `scripts/database/README.md` |
| `scripts/system/` | Wi‑Fi, networking, reboot, raspi-config helpers | `scripts/system/main.sh` |
| `scripts/vpn/` | ZeroTier connect/disconnect/status | `scripts/vpn/main.sh` |
| `scripts/update/` | OS / Rachel / tool updates | `scripts/update/main.sh` |
| `scripts/troubleshoot/` | Diagnostics, storage repair entry points | `scripts/troubleshoot/main.sh` |
| `scripts/lib/` | Shared permissions helpers | `scripts/lib/permissions.sh` |
| `00_DATA/` | Runtime data + upload queue (gitignored) | `.gitignore`, queue layout in `s3_helpers.sh` |
| `files/` | Static samples (e.g. hostapd conf) | `files/hostapd_secure.conf` |
| `img/` | README screenshot | `img/shot.png` |
| `.cursor/` | Agent goal notes (not runtime) | `.cursor/goal-*.md` |

### 2) Entry Points

- Main runtime entry: `main.sh` (symlink `cdn-auto` after install)
- Secondary entry points:
  - `scripts/data/automation/runner.sh` (`harvest` \| `dispatch` \| `all`)
  - Installed wrappers: `/usr/local/bin/run_v5_log_harvester.sh`, `run_v5_log_dispatcher.sh`, `run_v5_log_processor.sh`
  - Manual upload / flush / assessment scripts under `scripts/data/upload/` and `scripts/data/automation/`
  - Database: `scripts/database/{install,backup,restore,status}.sh`
- How entry is selected: interactive numbered menus; systemd timers invoke harvest/dispatch wrappers; CLI args/`CDN_AUTO_MODE` for runner

### 3) Module Boundaries

| Boundary | What belongs here | What must not be here |
|----------|-------------------|------------------------|
| `scripts/data/collection/` | Copying source logs into `00_DATA/` | Processing, S3 upload |
| `scripts/data/process/` | Python processors writing `summary.csv` | Queue FSM, systemd |
| `scripts/data/upload/` | Manual upload + AWS configure helpers | Schedule filtering policy (owned by automation) |
| `scripts/data/automation/` | Harvest/dispatch orchestration, filters, timers, ops repair | Cloud Lambda / Prisma schema ownership |
| `scripts/data/lib/` | Shared bash helpers (S3, OC4D queue, cleanup, resilience) | Menu UX |
| `scripts/database/` | Postgres dump/restore only | Assessment CSV shaping |
| `config/` | Device conf + maps | Application logic |
| `docs/` | Documentation only | Executable automation |

### 4) Naming and Organization Rules

- File naming pattern: kebab-case or snake_case shell scripts (`flush_queue.sh`, `s3_helpers.sh`); Python processors mostly lowercase (`logv2.py`, `assessment.py`); tests prefixed `test_`
- Directory organization pattern: feature menus under `scripts/{domain}/` with `main.sh`; data pipeline layered as collection/process/upload/automation
- Import aliasing or path conventions: none; Python processors invoked with relative paths from project root; bash sources helpers by absolute `$PROJECT_ROOT/...`

### 5) Evidence

- `docs/codebase/.codebase-scan.txt`
- `main.sh`
- `scripts/data/automation/runner.sh`
- `scripts/data/README.md`

## Extended Sections (Optional)

### Data pipeline deep map

```text
scripts/data/
├── main.sh, all.sh, all/v{1..5}/
├── collection/
├── process/processors/{log,logv2,log-v6,dhub,castle,modulegaze,assessment}.py
├── upload/
├── automation/   # heart: runner, configure, install, repair, backfill
└── lib/          # s3_helpers, oc4d_assessment_helpers, cleanup, resilience
```

### Runtime data layout

```text
00_DATA/
├── {DEVICE}_logs_YYYY_MM_DD/          # collected logs (ephemeral)
├── 00_PROCESSED/.../summary.csv
├── 00_OC4D_ASSESSMENTS/               # staging + uploaded-state.json
└── 00_UPLOAD_QUEUE/{RACHEL|ModuleGaze|OC4DAssessments}/{pending|uploading|completed|failed}/
```

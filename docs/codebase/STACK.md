# Technology Stack

## Core Sections (Required)

### 1) Runtime Summary

| Area | Value | Evidence |
|------|-------|----------|
| Primary language | Bash (orchestration) + Python 3 (processors / filters) | `main.sh`, `scripts/data/automation/runner.sh`, `scripts/data/process/processors/*.py` |
| Runtime + version | Linux / Raspberry Pi (Rachel OS). Python 3 via `python3`. Not supported on Windows for production install. | `README.md`; `runner.sh` uses bash/`flock`/systemd |
| Package manager | `pip` / `pip3` (`requirements.txt`); system packages via `apt` in `install.sh` | `requirements.txt`, `install.sh` |
| Module/build system | None (script-driven; no Makefile/pyproject/npm) | Scan: no build manifests beyond `requirements.txt` |

### 2) Production Frameworks and Dependencies

| Dependency | Version | Role in system | Evidence |
|------------|---------|----------------|----------|
| `user-agents` | 2.2.0 | Parse User-Agent strings in log processors | `requirements.txt`; imports in `log.py`, `logv2.py`, `log-v6.py`, `dhub.py`, `castle.py` |
| `ua-parser` | 0.18.0 | Transitive dependency of `user-agents` | `requirements.txt` |
| AWS CLI | system (`awscli` apt package) | S3 upload / list / region detect | `install.sh`; `scripts/data/lib/s3_helpers.sh` |
| systemd | host | Harvester / dispatcher / DB backup timers | `scripts/data/automation/install.sh`, `scripts/database/install.sh` |
| Docker + `pg_dump`/`psql` | host (`oc4d_db` container) | OC4D Postgres backup and assessment DB-first harvest | `scripts/database/*`, `assessment.py` `resolve_database_url` / `_run_psql_query` |
| ZeroTier | host (`zerotier-cli`) | VPN menu / field connectivity | `install.sh`, `scripts/vpn/*` |
| Flask / Jinja2 / Werkzeug / Click / Blinker / itsdangerous / MarkupSafe / colorama | pinned in `requirements.txt` | **Not imported by any tracked project `.py` file** — treat as leftover install baggage unless used outside this repo | Grep: no `Flask`/`flask` usage; only `user_agents` used |

Additional install-time packages (not in `requirements.txt`): `figlet`, `lolcat`, `tqdm` (`install.sh`). `tqdm` is not referenced in tracked `.py` files.

### 3) Development Toolchain

| Tool | Purpose | Evidence |
|------|---------|----------|
| Python `unittest` | Unit tests for assessment + processors + cleanup | `test_assessment.py`, `test_processor_logging.py`, `test_verified_cleanup.py` |
| Bash assert scripts | Queue / resilience / cleanup smoke tests | `scripts/data/lib/test_*.sh` |
| Plain `assert` script | Time-window filter checks | `scripts/data/automation/test_time_window.py` |
| No ESLint/Prettier/ruff/black/mypy config | No formal lint/format toolchain | Scan: empty lint section |

### 4) Key Commands

```bash
# Pi install (production path)
./install.sh
sudo ./scripts/data/automation/install.sh
sudo ./scripts/data/automation/configure.sh
./scripts/data/automation/status.sh

# Dev-laptop smoke (no Pi hardware required for these)
python3 -m pip install -r requirements.txt
bash scripts/data/lib/test_queue_states.sh
bash scripts/data/lib/test_resilience.sh
bash scripts/data/lib/test_cleanup_routes.sh
python3 scripts/data/process/processors/test_assessment.py
python3 scripts/data/process/processors/test_processor_logging.py
python3 scripts/data/automation/test_time_window.py
PYTHONDONTWRITEBYTECODE=1 python3 scripts/data/automation/test_verified_cleanup.py
```

There is no build or lint command.

### 5) Environment and Config

- Config sources: `config/automation.conf` (generated, gitignored); `config/oc4d/*` maps and optional `database.url` / API credentials; AWS CLI `~/.aws/*`; optional env overrides listed in `config/README.md`.
- Required env vars: none mandatory at process start if `automation.conf` is present. Runtime keys are mostly conf-sourced (`SERVER_VERSION`, `S3_BUCKET`, `SCHEDULE_TYPE`, OC4D_*, etc.). Optional env: `CDN_AUTO_MODE`, `AWS_PROFILE`, `AWS_REGION`, `FORCE_UPLOAD`, memory/size gates (`CDN_AUTO_HARVEST_*`, `CDN_AUTO_MAX_QUEUE_FILE_BYTES`).
- Deployment/runtime constraints: Raspberry Pi / Linux only for install + systemd; interactive menus assume `figlet`/`lolcat`; automation lock path hardcoded to `/home/pi/cdn-auto/...` in install wrappers.

### 6) Evidence

- `requirements.txt`
- `install.sh`
- `config/README.md`
- `scripts/data/automation/install.sh`
- `docs/codebase/.codebase-scan.txt`

## Extended Sections (Optional)

### Full dependency taxonomy

| Category | Items |
|----------|-------|
| Used by processors | `user-agents` (+ `ua-parser`) |
| Installed but unused in-repo | Flask stack, `colorama`, `click` (as direct app deps), `tqdm` |
| Host OS tools | bash, systemd, awscli, docker, gzip, flock, curl, getent |
| UI cosmetics | figlet, lolcat |

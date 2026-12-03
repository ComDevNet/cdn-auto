# Coding Conventions

## Core Sections (Required)

### 1) Naming Rules

| Item | Rule | Example | Evidence |
|------|------|---------|----------|
| Files | Shell: snake/kebab `.sh`; Python processors: lowercase module names; tests `test_*.py` / `test_*.sh` | `flush_queue.sh`, `logv2.py`, `test_assessment.py` | `scripts/data/` |
| Functions/methods | Bash: `snake_case`; Python: `snake_case` | `run_harvest`, `queue_one`, `resolve_database_url` | `runner.sh`, `assessment.py` |
| Types/interfaces | Minimal typing in Python 3 (`str \| None`, `dict[str, Any]`); no classes for domain model beyond unittest | `build_object_key(...)` | `assessment.py` |
| Constants/env vars | `UPPER_SNAKE` for conf/env keys | `SCHEDULE_TYPE`, `OC4D_BUCKET` | `config/README.md`, `runner.sh` |

### 2) Formatting and Linting

- Formatter: none configured
- Linter: none configured (occasional `# shellcheck source=` comments)
- Most relevant enforced rules: none automated; CRLF stripping at runtime (`runner.sh` `find ... sed` for `*.sh`)
- Run commands: N/A

### 3) Import and Module Conventions

- Import grouping/order: stdlib then third-party (`user_agents`); no isort config
- Alias vs relative import policy: processors imported as top-level modules when tests run from their directory (`import assessment`); production invokes `python3 path/to/script.py`
- Public exports/barrel policy: none; bash `source`s helper libraries explicitly

### 4) Error and Logging Conventions

- Error strategy by layer:
  - Runner harvest stages: log warn and `return 0` so sibling streams continue
  - Dispatch flush: nonzero status if uploads remain pending; markers for offline/error
  - Assessment processor: manifest `failed`/`skipped` lists; runner still completes harvest
- Logging style: bash `log() { echo "[$(ts)] $*"; }` with bracket tags (`[rachel]`, `[oc4d]`, `[dispatch]`); automation appends to `/var/log/v5_log_processor/automation.log`
- Sensitive-data redaction rules: `[TODO]` — no dedicated redaction helper observed; API passwords/tokens live in conf/credential files with `chmod 600` guidance

### 5) Testing Conventions

- Test file naming/location rule: co-located near code (`processors/test_*.py`, `automation/test_*.py`, `lib/test_*.sh`)
- Mocking strategy norm: `unittest.mock.patch` for modules/filesystem; bash tests use temp dirs and sourced helpers
- Coverage expectation: none enforced (no coverage config / CI)

### 6) Evidence

- `scripts/data/automation/runner.sh`
- `scripts/data/process/processors/assessment.py`
- `scripts/data/process/processors/test_assessment.py`
- Scan lint section: empty

## Extended Sections (Optional)

### Menu UX convention

Menus clear the screen, print figlet banners via `lolcat` when available, use numbered choices, and `exec` back to parent `main.sh` on invalid input (`main.sh`).

### Documentation ownership convention

PRs changing queue layout, S3 keys, assessment SQL/CSV shape, schedules, or systemd installers are expected to update `docs/wiki/` (and `docs/DEVELOPER-WIKI.md` when that single-file reference still covers the topic) in the same change.

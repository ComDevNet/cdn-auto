---
title: Local Setup
description: Install cdn-auto on a Raspberry Pi (production path) and run laptop smoke tests. Windows is not a production target.
outline: deep
---

# Local Setup

There are two very different setups:

| Environment | Purpose | Supported |
|-------------|---------|-----------|
| **Raspberry Pi / Rachel OS** | Production: systemd timers, `flock`, Docker Postgres, AWS CLI | Yes |
| **Developer laptop (Linux/macOS/WSL/Cygwin bash)** | Run unit and bash smoke tests only | Smoke tests only |
| **Windows (native)** | Nothing in production | **No.** The README states "Not for Windows" ([README.md:3](https://github.com/ComDevNet/cdn-auto/blob/main/README.md#L3)). Linux-only locking tests skip on `win32` ([scripts/data/automation/test_verified_cleanup.py:29](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/test_verified_cleanup.py#L29)). |

::: warning Windows
Editing on Windows is fine (the runner strips CRLF from `scripts/**/*.sh` on every run: [scripts/data/automation/runner.sh:12-13](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L12)), but the harvest/dispatch path depends on `systemd`, `flock`, `/proc/meminfo`, `/var/log/*`, and the `pi` user. None of that exists on Windows.
:::

## Part 1: Raspberry Pi install

### Prerequisites

| Requirement | Why | Evidence |
|-------------|-----|----------|
| User `pi` with the repo at `/home/pi/cdn-auto` | Lock file, symlink, cleanup verifier and wrappers hard-code this path | [scripts/data/automation/install.sh:76](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L76), [install.sh:54](https://github.com/ComDevNet/cdn-auto/blob/main/install.sh#L54), [scripts/data/automation/verify_s3_cleanup.py:156](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/verify_s3_cleanup.py#L156) |
| `sudo` access | Automation install, configure, timers, backups all need root | [scripts/data/automation/install.sh:4-7](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L4) |
| Internet during first install | `apt`, `pip`, ZeroTier installer, figlet font download | [install.sh:10-30](https://github.com/ComDevNet/cdn-auto/blob/main/install.sh#L10) |
| AWS credentials for user `pi` | `aws s3 cp` runs as `pi`; configure runs a live put-object test | [scripts/data/automation/configure.sh:485-515](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L485) |
| OC4D server and Docker container `oc4d_db` | Only if assessments or DB backups are enabled | [scripts/database/lib.sh:5](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/lib.sh#L5) |
| Log sources present (`/var/log/oc4d`, `/var/log/modulegaze`, ...) | Missing dirs are warned and skipped, not fatal | [scripts/data/automation/runner.sh:133](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L133) |

### Step-by-step

```bash
cd /home/pi
git clone https://github.com/ComDevNet/cdn-auto.git
cd cdn-auto
chmod +x install.sh
./install.sh                              # host bootstrap (interactive)

sudo ./scripts/data/automation/install.sh # systemd units + wrappers
sudo ./scripts/data/automation/configure.sh
./scripts/data/automation/status.sh

# optional
sudo ./scripts/data/automation/migrate_near_realtime.sh   # 15-minute cadence
sudo ./scripts/database/install.sh                        # needs Docker oc4d_db
```

Source: [README.md:22-37](https://github.com/ComDevNet/cdn-auto/blob/main/README.md#L22).

### What the root `install.sh` does

| Step | Detail | Line |
|------|--------|------|
| Ask for the current date/time and `date --set` | Pis without an RTC need a sane clock for time windows | [install.sh:4-7](https://github.com/ComDevNet/cdn-auto/blob/main/install.sh#L4) |
| `apt update && apt upgrade -y` | | [install.sh:10](https://github.com/ComDevNet/cdn-auto/blob/main/install.sh#L10) |
| Install `figlet`, `lolcat`, the `3d` figlet font | Banner cosmetics for the menus | [install.sh:13-18](https://github.com/ComDevNet/cdn-auto/blob/main/install.sh#L13) |
| `pip install -r requirements.txt --break-system-packages` (plus `user-agents`, `tqdm`) | The processors import `user_agents` | [install.sh:21-24](https://github.com/ComDevNet/cdn-auto/blob/main/install.sh#L21) |
| Install ZeroTier via `curl ... \| sudo bash` | See [Security](../08-security/security.md) | [install.sh:27](https://github.com/ComDevNet/cdn-auto/blob/main/install.sh#L27) |
| `apt install awscli`, optional `aws configure` | Only prompts if `~/.aws/config` is missing | [install.sh:30-47](https://github.com/ComDevNet/cdn-auto/blob/main/install.sh#L30) |
| Symlink `cdn-auto` into `~/bin` and `/usr/local/bin` | | [install.sh:50-54](https://github.com/ComDevNet/cdn-auto/blob/main/install.sh#L50) |
| Create `/var/backups/oc4d/...` dirs, `chmod +x` scripts, `exec ./main.sh` | | [install.sh:66-69](https://github.com/ComDevNet/cdn-auto/blob/main/install.sh#L66) |

After this, `cdn-auto` launches the menu ([README.md:41-46](https://github.com/ComDevNet/cdn-auto/blob/main/README.md#L41)). For configure prompts and timers, see [Runbooks](../06-operations/runbooks.md).

### Verify the install

```bash
./scripts/data/automation/status.sh
systemctl status v5-log-harvester.timer v5-log-dispatcher.timer
tail -f /var/log/v5_log_processor/automation.log
```

`status.sh` prints config, timer last/next run, per-stage queue counts, markers, DNS/HTTPS reachability, AWS identity, and the last 50 journal lines ([scripts/data/automation/status.sh:86-254](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/status.sh#L86)).

## Part 2: Laptop smoke tests

These tests need no Pi, no AWS and no OC4D. They prove the queue state machine, time windows, assessment mapping, processor idempotency and cleanup safety.

### Prerequisites

- Python 3.10+ (the code uses `str | None` union syntax and `removeprefix`; the repository's `__pycache__` shows CPython 3.14 was used) ([scripts/data/automation/time_window.py:19-20](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/time_window.py#L19)).
- A `bash` with GNU coreutils (`sha256sum`, `find -printf`, `sed -i`). Linux, macOS with GNU tools, WSL, or Cygwin/Git Bash.
- `python3 -m pip install -r requirements.txt` ([README.md:86-89](https://github.com/ComDevNet/cdn-auto/blob/main/README.md#L86)). Only `user-agents` is imported by the processors; the Flask pins appear unused ([scripts/data/process/processors/logv2.py:6](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/logv2.py#L6)).

### Run them

```bash
python3 -m pip install -r requirements.txt

# Queue state machine, markers, OC4D sidecars, scheme upload order
bash scripts/data/lib/test_queue_states.sh
# Processed-folder cleanup after upload / copy failure / oversize refusal
bash scripts/data/lib/test_cleanup_routes.sh
# Offline retry, memory tiers, disk gate, receipts, upload timeout
bash scripts/data/lib/test_resilience.sh

python3 scripts/data/process/processors/test_assessment.py
python3 scripts/data/process/processors/test_processor_logging.py
python3 scripts/data/automation/test_time_window.py
PYTHONDONTWRITEBYTECODE=1 python3 scripts/data/automation/test_verified_cleanup.py

# Combined near-realtime path check (time windows + queue + window gate)
bash scripts/data/automation/validate_near_realtime.sh
```

Commands are documented in [README.md:86-93](https://github.com/ComDevNet/cdn-auto/blob/main/README.md#L86), [scripts/data/automation/README.md:136-141](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/README.md#L136) and [scripts/data/automation/validate_near_realtime.sh:1-3](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/validate_near_realtime.sh#L1).

::: tip Observed during authoring
On a Windows machine with Cygwin bash 5.3 and Python 3.14, the three Python-only tests passed (`test_assessment.py` 12 tests, `test_processor_logging.py` 3, `test_time_window.py`), `test_verified_cleanup.py` ran 3 tests with 2 skipped (Linux locking), and `test_queue_states.sh` (21 checks), `test_cleanup_routes.sh` (17 checks) and `test_resilience.sh` passed. This is a smoke result, not a support statement: Windows remains non-production.
:::

### Side effects to know about

- `test_queue_states.sh` and `test_cleanup_routes.sh` create scratch dirs under `00_DATA/.queue_state_test` and `00_DATA/.cleanup_route_test` ([test_queue_states.sh:51](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_queue_states.sh#L51), [test_cleanup_routes.sh:54](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_cleanup_routes.sh#L54)). `/00_DATA` is gitignored ([.gitignore:1](https://github.com/ComDevNet/cdn-auto/blob/main/.gitignore#L1)).
- `test_resilience.sh` uses `mktemp -d` and cleans up on exit ([test_resilience.sh:6-7](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_resilience.sh#L6)).
- Importing the processors can write `__pycache__`. Use `PYTHONDONTWRITEBYTECODE=1` to avoid it, as the repo's own docs do.
- None of the tests call real AWS. Upload functions are stubbed or `aws` is replaced with a fake that sleeps ([test_resilience.sh:13-16,87-91](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_resilience.sh#L13)).

### Poking at helpers interactively

```bash
source scripts/data/lib/oc4d_assessment_helpers.sh
build_oc4d_assessment_key "Home-Schooling" "stu" "asm" "Module 1 Quiz" "2026-06-09T15:30:00Z"
# -> Home-Schooling/Assessments/stu/asm/module-1-quiz__2026-06-09T15-30-00Z.csv
```

The key builder is [scripts/data/lib/oc4d_assessment_helpers.sh:72-86](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L72). To exercise the assessment harvest without a Pi, point `OC4D_DATABASE_URL` at a Postgres with the expected tables (see [docs/DEVELOPER-WIKI.md:713](https://github.com/ComDevNet/cdn-auto/blob/main/docs/DEVELOPER-WIKI.md#L713)).

## Related Pages

- [Overview](./overview.md)
- [Quick reference](./quick-reference.md)
- [Testing guide](../07-testing/testing-guide.md)
- [Runbooks](../06-operations/runbooks.md)
- [Security](../08-security/security.md)
- [Contributor guide](../onboarding/contributor-guide.md)

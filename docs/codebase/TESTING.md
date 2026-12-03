# Testing Patterns

## Core Sections (Required)

### 1) Test Stack and Commands

- Primary test framework: Python `unittest` (stdlib); bash custom assert harnesses; one plain-assert script for time windows
- Assertion/mocking tools: `unittest.TestCase`, `unittest.mock.patch`; bash `assert_eq` / `assert_true`
- Commands:

```bash
# Queue FSM / helpers (bash)
bash scripts/data/lib/test_queue_states.sh
bash scripts/data/lib/test_resilience.sh
bash scripts/data/lib/test_cleanup_routes.sh

# Python unit tests
python3 scripts/data/process/processors/test_assessment.py
python3 scripts/data/process/processors/test_processor_logging.py
python3 scripts/data/automation/test_time_window.py
PYTHONDONTWRITEBYTECODE=1 python3 scripts/data/automation/test_verified_cleanup.py

# Near-realtime local smoke (device-oriented)
./scripts/data/automation/validate_near_realtime.sh
```

No coverage or CI test job exists in this repository.

### 2) Test Layout

- Test file placement pattern: co-located next to the code under test
- Naming convention: `test_*.py`, `test_*.sh`
- Setup files and where they run: none shared (`conftest` / pytest absent); each script bootstraps its own temp dirs / sources helpers

### 3) Test Scope Matrix

| Scope | Covered? | Typical target | Notes |
|-------|----------|----------------|-------|
| Unit | Yes | Assessment ID mapping, answer sync, time windows, processor logging | Fast; no Pi required for most |
| Integration | Partial | Queue states, resilience, verified cleanup (local FS + mocked AWS pieces) | Some cleanup tests skip on Windows |
| E2E | No automated suite in-repo | Historical manual checklists in handoff doc | Requires live Pi + seeded DB + S3 |

### 4) Mocking and Isolation Strategy

- Main mocking approach: patch `user_agents` / filesystem / AWS interactions; bash tests create temp queue trees
- Isolation guarantees: temp directories; no shared global fixture runner
- Common failure mode in tests: Windows skips for Linux flock paths (`test_verified_cleanup.py`); Pi-only paths cannot be fully exercised on a Windows laptop

### 5) Coverage and Quality Signals

- Coverage tool + threshold: none / `[TODO]` if team wants one
- Current reported coverage: unknown (not measured in repo)
- Known gaps/flaky areas:
  - No automated tests for interactive menus or `configure.sh` prompts
  - No CI gate — regressions rely on manual runs
  - Full S3/DB E2E is manual (`docs/OC4D-ASSESSMENT-INTEGRATION-TEST-HANDOFF.md`)
  - Processors beyond assessment/logging have little/no dedicated unit coverage

### 6) Evidence

- `scripts/data/process/processors/test_assessment.py`
- `scripts/data/lib/test_queue_states.sh`
- `scripts/data/automation/test_time_window.py`
- `scripts/data/automation/test_verified_cleanup.py`
- Scan: no CI/CD pipelines

## Extended Sections (Optional)

### Recommended local verification order (laptop)

1. Install Python deps: `python3 -m pip install -r requirements.txt`
2. Run bash queue tests
3. Run `test_assessment.py` and `test_time_window.py`
4. Run `test_verified_cleanup.py` on Linux (or accept Windows skips)

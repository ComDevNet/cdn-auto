# CDN Auto documentation

Central entry point for developer and operator documentation.

CDN Auto is edge automation for CDN / Rachel OS (Raspberry Pi): harvest usage logs and OC4D assessments, queue uploads offline-safe, and back up local Postgres. **Production install is Linux/Pi only — not for Windows.**

## Start here

| Audience | Go to |
|----------|--------|
| New contributor | [Onboarding hub](./wiki/onboarding/index.md) → [Contributor guide](./wiki/onboarding/contributor-guide.md) |
| Staff / principal engineer | [Staff engineer guide](./wiki/onboarding/staff-engineer-guide.md) |
| Engineering leadership | [Executive guide](./wiki/onboarding/executive-guide.md) |
| Product / non-engineering | [Product manager guide](./wiki/onboarding/product-manager-guide.md) |
| Fast laptop smoke tests | [Local setup](./wiki/01-getting-started/local-setup.md) · [Testing](./wiki/07-testing/testing-guide.md) |

## Documentation map

### Structured wiki (`docs/wiki/`)

| Section | Contents |
|---------|----------|
| [Getting started](./wiki/01-getting-started/overview.md) | Overview, Pi/laptop setup, quick reference |
| [Architecture](./wiki/02-architecture/system-overview.md) | System design, harvest/dispatch, queue FSM, repo map |
| [Data pipeline](./wiki/03-data-pipeline/collection-and-processing.md) | Collection, processors, assessments, upload/S3 |
| [Configuration](./wiki/04-configuration/automation-conf.md) | `automation.conf` keys and env overrides |
| [Integrations](./wiki/05-integrations/external-systems.md) | S3, Postgres, oc4d-server, ModuleGaze, ZeroTier |
| [Operations](./wiki/06-operations/runbooks.md) | Systemd, runbooks, troubleshooting, DB backup |
| [Testing](./wiki/07-testing/testing-guide.md) | Unit/smoke tests and gaps |
| [Security](./wiki/08-security/security.md) | Credentials, device trust, supply chain |
| [ADRs](./wiki/09-decisions/adrs.md) | Architecture decisions (evidenced vs inferred) |
| [Wiki catalogue](./wiki/catalogue.json) | Machine-readable section catalogue |

### Codebase knowledge snapshots (`docs/codebase/`)

Produced by Acquire Codebase Knowledge — short, evidence-backed onboarding facts:

| File | Topic |
|------|--------|
| [STACK.md](./codebase/STACK.md) | Languages, deps, commands |
| [STRUCTURE.md](./codebase/STRUCTURE.md) | Directory map and entry points |
| [ARCHITECTURE.md](./codebase/ARCHITECTURE.md) | Patterns and data flow |
| [CONVENTIONS.md](./codebase/CONVENTIONS.md) | Naming, logging, tests |
| [INTEGRATIONS.md](./codebase/INTEGRATIONS.md) | External systems |
| [TESTING.md](./codebase/TESTING.md) | How to run tests |
| [CONCERNS.md](./codebase/CONCERNS.md) | Risks, debt, `[ASK USER]` items |

### Single-file and historical references

| Doc | Role |
|-----|------|
| [DEVELOPER-WIKI.md](./DEVELOPER-WIKI.md) | Complete single-file technical reference (kept for offline / grep) |
| [OC4D-ASSESSMENT-INTEGRATION-TEST-HANDOFF.md](./OC4D-ASSESSMENT-INTEGRATION-TEST-HANDOFF.md) | Historical E2E notes — partially superseded; trust wiki + code on conflicts |

### Module READMEs (ops shortcuts)

| Path | Topic |
|------|--------|
| [config/README.md](../config/README.md) | Conf keys |
| [scripts/data/automation/README.md](../scripts/data/automation/README.md) | Harvester / dispatcher day-to-day |
| [scripts/data/README.md](../scripts/data/README.md) | Pipeline overview |
| [scripts/database/README.md](../scripts/database/README.md) | Postgres backup/restore |
| Other `scripts/*/README.md` | Menu-area notes |

## Source of truth order

1. **Source code** in this repository  
2. Structured **`docs/wiki/`** + **`docs/codebase/`**  
3. **`docs/DEVELOPER-WIKI.md`**  
4. Module READMEs and historical handoff notes  

Related repos (not documented as code here): `oc4d-server` (Pi app + Postgres), `oc4d` (cloud ingest + dashboard).

## Maintenance rule

Any PR that changes queue layout, S3 keys, assessment SQL/CSV shape, consumed API fields, schedule semantics, or systemd installers must update the relevant `docs/wiki/` pages (and `DEVELOPER-WIKI.md` when that single-file reference still covers the topic) in the same change.

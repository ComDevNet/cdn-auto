# External Integrations

## Core Sections (Required)

### 1) Integration Inventory

| System | Type | Purpose | Auth model | Criticality | Evidence |
|--------|------|---------|------------|-------------|----------|
| AWS S3 (`S3_BUCKET`) | Object storage | RACHEL + ModuleGaze CSV upload | AWS CLI profile/keys (`aws configure`) | High | `s3_helpers.sh`, `runner.sh` |
| AWS S3 (`OC4D_BUCKET`, default `oc4d-raw-reports`) | Object storage | Assessment CSVs + marking schemes + subject JSON | AWS CLI | High when assessments enabled | `oc4d_assessment_helpers.sh`, `assessment.py` |
| Local Postgres (`oc4d_db` / `DATABASE_URL`) | DB | DB-first assessment results harvest; backups | Docker exec as `postgres` or URL in file/env | High when assessments/backups used | `assessment.py` `resolve_database_url`, `scripts/database/` |
| `oc4d-server` HTTP (`http://127.0.0.1:3000`) | Local API | Assessment results fallback; token mint | Bearer / login identifier+password | Medium (fallback) | `runner.sh` defaults; `assessment.py` `resolve_api_token` |
| ModuleGaze API (`http://127.0.0.1:3002`) | Local API | Module name enrichment | [TODO] unauthenticated local assumed | Low–medium | `MODULEGAZE_API_BASE_URL` in `runner.sh` |
| Cloud student roster (optional HTTP/S3) | API / S3 | Auto-map student IDs | Optional bearer `OC4D_CLOUD_API_TOKEN` | Medium when configured | `assessment.py` `load_cloud_student_rows` |
| ZeroTier | VPN | Field network overlay | ZeroTier identity | Ops | `scripts/vpn/*`, `install.sh` |
| Sibling cloud `oc4d` Lambda | Downstream consumer | Ingests RACHEL / Kolibri / ModuleGaze usage + Assessments / MarkingSchemes on watched bucket | AWS (outside this repo) | External | Re-verified 2026-03-03 in `../oc4d` `csv-report-generator-triggered.ts`; see wiki §14 |

### 2) Data Stores

| Store | Role | Access layer | Key risk | Evidence |
|-------|------|--------------|----------|----------|
| On-disk upload queue | Durable pending uploads | `s3_helpers.sh` / OC4D helpers | Disk fill from oversized CSVs | `00_DATA/00_UPLOAD_QUEUE` |
| `uploaded-state.json` | Assessment result idempotency | `assessment.py` load/save_state | Loss causes re-upload noise | `OC4D_STATE_FILE` |
| Docker Postgres `oc4d` | Source of assessment truth + backup target | `psql`/`pg_dump` via docker | Schema owned by `oc4d-server`, not this repo | `scripts/database/README.md` |
| `/var/log/{apache2,oc4d,dhub,modulegaze}` | Source logs | `cp`/`find` in harvest | Missing dirs → stream skipped | `process_rachel_logs` |
| `/var/backups/oc4d/database` | Gzipped SQL dumps | `backup.sh` / `restore.sh` | Restore stops web service | `scripts/database/` |

### 3) Secrets and Credentials Handling

- Credential sources: `config/automation.conf` (chmod 600); `config/oc4d/api-credentials` example pattern; AWS `~/.aws`; optional `config/oc4d/database.url`; env `OC4D_API_*` / `OC4D_CLOUD_API_TOKEN`
- Hardcoding checks: default API identifier `admin@comdevnet.com` appears as default in `runner.sh` (password empty); example bucket `s3://example-bucket`; no AWS secret keys in git
- Rotation or lifecycle notes: `[ASK USER]` operational rotation process for AWS keys and OC4D API passwords; conf rewrite via `configure.sh`

### 4) Reliability and Failure Behavior

- Retry/backoff behavior: dispatcher retries on timer; failed transfers stay `pending`; interrupted `uploading/` recovered to `pending` on prepare; resilience helpers bound network/transfer attempts
- Timeout policy: `has_internet` uses `timeout 5s` DNS/curl; transfer deadlines scale with file size in resilience helpers
- Circuit-breaker or fallback behavior: assessment DB-first then API; light harvest under low RAM; collection pause under low free disk

### 5) Observability for Integrations

- Logging around external calls: yes — automation.log + tagged runner logs; status via `status.sh`
- Metrics/tracing coverage: none (no Prometheus/APM)
- Missing visibility gaps: no centralized alerting; operators rely on markers (`.last_*`) and menu status; cloud ingest success not verified inside cdn-auto beyond optional S3 cleanup verification

### 6) Evidence

- `scripts/data/lib/s3_helpers.sh`
- `scripts/data/lib/oc4d_assessment_helpers.sh`
- `scripts/data/process/processors/assessment.py`
- `config/README.md`
- `config/oc4d/api-credentials.example`

## Extended Sections (Optional)

### S3 key patterns (summary)

| Stream | Typical key shape |
|--------|-------------------|
| RACHEL | `{S3_BUCKET}/{S3_SUBFOLDER?}/RACHEL/{RACHEL_SUBFOLDER?}/{csv}` |
| ModuleGaze | `{S3_BUCKET}/{S3_SUBFOLDER?}/ModuleGaze/{MODULEGAZE_SUBFOLDER?}/{csv}` |
| Assessments | `{parentOrg}/Assessments/{studentId}/{assessmentId}/{base}__{isoTs}.csv` on `OC4D_BUCKET` |
| Marking schemes | `{parentOrg}/MarkingSchemes/{assessmentId}/pi-sync-marking-scheme.csv` (+ subject JSON) |

Canonical detail: `docs/wiki/03-data-pipeline/upload-and-s3.md` and `docs/DEVELOPER-WIKI.md` §13.

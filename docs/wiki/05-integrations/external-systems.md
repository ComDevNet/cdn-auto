---
title: "External Systems"
description: "Everything cdn-auto talks to outside its own repo: S3, local Postgres, the oc4d-server API, ModuleGaze, ZeroTier, the cloud ingest Lambda, and the sibling repositories that own them"
---

# External Systems

cdn-auto is a collector. It owns no web server, database schema, or cloud code; it reads from services on the same Pi, writes to S3, and relies on other repositories for everything on either side. This page lists each dependency, how the code reaches it, what happens when it is missing, and which repo owns it.

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#2d333b','primaryTextColor':'#e6edf3','primaryBorderColor':'#6d5dfc','lineColor':'#8b949e','secondaryColor':'#161b22','tertiaryColor':'#161b22','background':'#161b22','mainBkg':'#2d333b','nodeBorder':'#6d5dfc','clusterBkg':'#161b22','clusterBorder':'#30363d','titleColor':'#e6edf3','edgeLabelBackground':'#161b22','labelColor':'#e6edf3','transitionColor':'#8b949e','stateLabelColor':'#e6edf3','stateBkg':'#2d333b','compositeBackground':'#161b22','altBackground':'#161b22','noteBkgColor':'#2d333b','noteTextColor':'#e6edf3','attributeBackgroundColorOdd':'#2d333b','attributeBackgroundColorEven':'#161b22'}}}%%
flowchart LR
  subgraph pi["Raspberry Pi"]
    auto["cdn-auto runner and processors"]
    logs["/var/log: apache2, oc4d, dhub, modulegaze"]
    pg[("Postgres oc4d_db in Docker")]
    oc4d["oc4d-server :3000"]
    gaze["ModuleGaze :3002"]
    zt["zerotier-one"]
  end
  subgraph cloud["AWS"]
    s3a[("S3_BUCKET")]
    s3b[("OC4D_BUCKET")]
    lam["csv-report-generator-triggered Lambda"]
    dyn[("DynamoDB tables")]
  end
  gw["oc4d-gateway"]
  logs --> auto
  pg -->|"psql or docker exec"| auto
  oc4d -.->|"HTTP fallback"| auto
  gaze -.->|"GET /api/modules"| auto
  auto -->|"aws s3 cp"| s3a
  auto -->|"aws s3 cp"| s3b
  s3a -->|"OBJECT_CREATED"| lam
  s3b -->|"OBJECT_CREATED"| lam
  lam --> dyn
  zt --- gw
  zt --- pi
  classDef n fill:#2d333b,stroke:#6d5dfc,color:#e6edf3
  classDef d fill:#161b22,stroke:#30363d,color:#8b949e
  class auto,lam n
  class logs,pg,oc4d,gaze,zt,s3a,s3b,dyn,gw d
```
<!-- Sources: scripts/data/automation/runner.sh:130-195, scripts/data/process/processors/assessment.py:1059-1139, scripts/data/process/processors/modulegaze.py:107-126, scripts/data/lib/s3_helpers.sh:62-90, scripts/data/lib/oc4d_assessment_helpers.sh:181-202 -->

The dashed edges are optional or fallback paths. The Lambda and DynamoDB are in the sibling `oc4d` repo and are described from a checkout, not from this repo.

## Inventory

| System | Direction | Reached via | Required for | If absent |
|---|---|---|---|---|
| AWS S3, `S3_BUCKET` | out | `aws s3 cp` | RACHEL and ModuleGaze upload | Items stay `pending`; retried every dispatcher tick |
| AWS S3, `OC4D_BUCKET` | out | `aws s3 cp` | Assessments and schemes | Same |
| Local Postgres | in | `psql` or `docker exec` | Assessment harvest (preferred) | Falls back to HTTP; if that fails too, exit 1 |
| `oc4d-server` HTTP | in | `curl`-style HTTP from Python | Assessment fallback | Only matters when DB is also unreachable |
| ModuleGaze HTTP | in | `GET /api/modules` | Friendly module names | Raw ids are kept; 5 s timeout |
| ModuleGaze log files | in | `/var/log/modulegaze` | ModuleGaze stream | Stream skipped |
| ZeroTier | ops | `zerotier-cli` | Remote access to the Pi | No effect on data flow |
| Cloud student roster | in | file, S3 object, or HTTP | Better student mapping | Local map and S3 prefixes are used |
| `oc4d` cloud Lambda | downstream | S3 events | Dashboards | Objects sit in S3 until processed |

## Amazon S3

### Credentials and region

cdn-auto has no AWS key handling of its own. It relies on the AWS CLI configured for the **service user** (`aws configure`, menu option or via `configure.sh`), and optionally an `AWS_PROFILE` and `AWS_REGION` in `automation.conf`. The runner exports the profile only if it is non-empty (otherwise it `unset`s it), and maps `AWS_REGION` to `AWS_DEFAULT_REGION` ([scripts/data/automation/runner.sh:45-46](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L45-L46)).

The bucket region is looked up per upload with `s3api get-bucket-location` (20 s timeout), defaulting to `us-east-1` and mapping `EU` to `eu-west-1` ([scripts/data/lib/s3_helpers.sh:24-43](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L24-L43), [scripts/data/lib/oc4d_assessment_helpers.sh:31-45](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L31-L45)). Because `get-bucket-location` is called on every upload, the service user needs that permission as well as `s3:PutObject`; a failure falls through to `us-east-1`.

`configure.sh` validates the setup by uploading a small test object with `put-object`, then retrying with `--server-side-encryption AES256` for buckets whose policy requires SSE ([scripts/data/automation/configure.sh:485-525](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L485-L525)).

### Bandwidth and timeouts

- `install-safeguards.sh` sets `s3.max_bandwidth=1MB/s` and `s3.max_concurrent_requests=2` on the configured profile and keeps a copy of the previous AWS config under `/home/pi/cdn-auto-backups` ([scripts/data/automation/install-safeguards.sh:5-16](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install-safeguards.sh#L5-L16)).
- Every automatic upload goes through `background_aws_upload`: a size-scaled `timeout`, 3 attempts in standard retry mode, `--cli-connect-timeout 10`, `--cli-read-timeout 30` ([scripts/data/lib/resilience_helpers.sh:84-93](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L84-L93)).
- Connectivity is probed with a DNS lookup and a 5 s `curl -I` to `https://s3.amazonaws.com` ([scripts/data/automation/runner.sh:110-116](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L110-L116)).

### Bucket and key contracts

| Bucket variable | Default | Streams | Key |
|---|---|---|---|
| `S3_BUCKET` | `s3://example-bucket` | RACHEL, ModuleGaze | `{S3_SUBFOLDER}/RACHEL/{RACHEL_SUBFOLDER}/file`, `{S3_SUBFOLDER}/ModuleGaze/{MODULEGAZE_SUBFOLDER}/file` |
| `OC4D_BUCKET` | `oc4d-raw-reports` | Assessments, schemes | `{parentOrg}/Assessments/...`, `{parentOrg}/MarkingSchemes/...` |

Full contracts, the manual-upload differences, and the verified-cleanup job are in [Upload and S3](../03-data-pipeline/upload-and-s3.md).

S3 is also read, not just written: the assessment processor lists `{parentOrg}/Assessments/`, `StudentReports/` and `RACHEL/` prefixes to learn existing student folders, and can read a student roster object from `OC4D_CLOUD_STUDENT_MAP_S3_URI` ([scripts/data/process/processors/assessment.py:276-337](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L276-L337), [scripts/data/process/processors/assessment.py:374-397](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L374-L397)). The verified-cleanup job downloads objects to compare hashes ([scripts/data/automation/verify_s3_cleanup.py:52-67](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/verify_s3_cleanup.py#L52-L67)).

For mapped Pi results, the assessment CSV can carry the immutable result UUID and the ZeroTier node ID for Self learning. The node ID comes from the local ZeroTier public identity file or `OC4D_SOURCE_NODE_ID` in the service configuration. The cloud still records assessment uploads when neither source provides a valid node ID.

## Local PostgreSQL (OC4D database)

The `oc4d-server` stack runs Postgres in a Docker container, by default named `oc4d_db`, database `oc4d`, user `postgres`. cdn-auto touches it in two unrelated ways.

### Assessment harvest (read-only)

`assessment.py` runs SQL through `psql` using a URL if one is found, otherwise through `docker exec {container} psql -U postgres -d oc4d`, preferring `sudo docker` when `sudo` exists. Both routes use `-t -A` with `ON_ERROR_STOP=1` and a 120 s timeout ([scripts/data/process/processors/assessment.py:1059-1139](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L1059-L1139)). The URL search order and the SQL result shape are covered in [Assessments](../03-data-pipeline/assessments.md#database-access).

The SQL in `_fetch_db_results_page` and the questions query read tables owned by the `oc4d-server` Prisma schema. cdn-auto does not own that schema, so a schema change upstream can break the harvest ([scripts/data/process/processors/assessment.py:1173-1231](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L1173-L1231)).

### Backup and restore (operations)

`scripts/database/` is a separate operator tool, not part of the harvest. `lib.sh` defines the shared settings ([scripts/database/lib.sh:5-12](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/lib.sh#L5-L12)):

| Setting | Default |
|---|---|
| `OC4D_DB_CONTAINER` | `oc4d_db` |
| `OC4D_DB_NAME` / `OC4D_DB_USER` | `oc4d` / `postgres` |
| `OC4D_DB_BACKUP_DIR` | `/var/backups/oc4d/database` |
| `OC4D_DB_BACKUP_MAX` | `10` |
| `OC4D_WEB_SERVICE` | `oc4d.service` |

`backup.sh` runs `docker exec ... pg_dump --clean --if-exists | gzip` into a temp file, renames it to `oc4d-backup-{stamp}.sql.gz` with mode `600`, and rotates down to `OC4D_DB_BACKUP_MAX` files ([scripts/database/backup.sh:16-39](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/backup.sh#L16-L39)). `scripts/database/install.sh` installs a systemd timer for it, every 6 hours ([scripts/database/install.sh:2](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/install.sh#L2), [scripts/database/install.sh:74](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/install.sh#L74)). See [Database backup](../06-operations/database-backup.md).

### Assessment source fallback

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#2d333b','primaryTextColor':'#e6edf3','primaryBorderColor':'#6d5dfc','lineColor':'#8b949e','secondaryColor':'#161b22','tertiaryColor':'#161b22','background':'#161b22','mainBkg':'#2d333b','nodeBorder':'#6d5dfc','clusterBkg':'#161b22','clusterBorder':'#30363d','titleColor':'#e6edf3','edgeLabelBackground':'#161b22','labelColor':'#e6edf3','transitionColor':'#8b949e','stateLabelColor':'#e6edf3','stateBkg':'#2d333b','compositeBackground':'#161b22','altBackground':'#161b22','noteBkgColor':'#2d333b','noteTextColor':'#e6edf3','attributeBackgroundColorOdd':'#2d333b','attributeBackgroundColorEven':'#161b22'}}}%%
stateDiagram-v2
  [*] --> TryDatabase: OC4D_ASSESSMENT_SOURCE not api
  [*] --> TryApi: OC4D_ASSESSMENT_SOURCE is api
  TryDatabase --> Psql: URL resolved and psql installed
  TryDatabase --> Docker: no URL or psql failed
  Psql --> Payload: exit 0
  Psql --> Docker: non-zero or timeout
  Docker --> Payload: exit 0
  Docker --> TryApi: RuntimeError, warn JSON printed
  TryApi --> Payload: HTTP 200 with bearer
  TryApi --> Failed: HTTP or network error
  Payload --> [*]
  Failed --> [*]: exit 1 unless OC4D_SOURCE_DIR set
```
<!-- Sources: scripts/data/process/processors/assessment.py:1362-1373, scripts/data/process/processors/assessment.py:1059-1139, scripts/data/process/processors/assessment.py:2106-2110 -->

## `oc4d-server` HTTP API

Used only as the assessment fallback and when `OC4D_ASSESSMENT_SOURCE=api` is set. Base URL: `OC4D_API_BASE_URL`, default `http://127.0.0.1:3000`.

| Call | When | Code |
|---|---|---|
| `POST /api/authentication` with `{identifier, password}` | No `OC4D_API_TOKEN` | [assessment.py:947-994](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L947-L994), [oc4d_assessment_helpers.sh:353-398](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L353-L398) |
| `GET /api/assessment-results?scope=all&take=N&startDate=D` | Fetch results | [assessment.py:1376-1415](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L1376-L1415) |

The login identifier defaults to `admin@comdevnet.com` with an empty password, so token minting fails unless a password, credentials file, or token is supplied. The error message explicitly says the DB path does not need a password ([scripts/data/lib/oc4d_assessment_helpers.sh:373-376](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L373-L376)).

Server side (sibling `oc4d-server`, HEAD `0ef47c4d`, 2026-11-25): `workspaces/website/app/api/authentication/route.ts` (`POST`, accepts `identifier` or `email`, returns `accessToken`) and `workspaces/website/app/api/assessment-results/route.ts` (`GET`, `scope=all` enables admin scope, `take` is clamped, default 500). cdn-auto does not call `oc4d-server` for usage analytics.

## ModuleGaze

ModuleGaze is a separate Next.js app on port 3002 (`cdn-module-gaze`) that records who is viewing which module on an OC4D host. cdn-auto touches it in two ways.

**Log files.** The harvester copies `modulegaze-sessions.log` and `modulegaze-sessions-*.log.zip` from `/var/log/modulegaze` into a run folder. The `modulegaze-access*` files are explicitly cleared from the run folder and are **not** collected ([scripts/data/automation/runner.sh:262-270](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L262-L270)). The tab-separated session format and the parsing rules are in [Collection and Processing](../03-data-pipeline/collection-and-processing.md#modulegazepy-modulegaze-sessions).

**Catalog API.** `modulegaze.py` calls `GET {MODULEGAZE_API_BASE_URL}/api/modules` with a 5 s timeout, accepts either `{"modules": [...]}` or a bare list, and indexes each module by id, name, `indexHtmlUrl`, and a stable slug. Any failure prints a message and continues with an empty catalog ([scripts/data/process/processors/modulegaze.py:107-153](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/modulegaze.py#L107-L153)). The CSV at `MODULEGAZE_MODULE_MAP_FILE` (`source_module_id,moduleName`) is applied afterwards and wins on conflicts ([config/oc4d/module-map.csv](https://github.com/ComDevNet/cdn-auto/blob/main/config/oc4d/module-map.csv)).

The runner forwards only `MODULEGAZE_API_BASE_URL` and `MODULEGAZE_MODULE_MAP_FILE` to the processor ([scripts/data/automation/runner.sh:281-283](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L281-L283)).

Sibling evidence (`cdn-module-gaze`, HEAD `8cfcdf8`, 2026-11-05): the README states port `3002`, logs under `/var/log/modulegaze` with daily zip archives, and `GET /api/modules` as the catalog endpoint; `docs/API-Reference.md` documents `/api/modules` and the append to `modulegaze-sessions.log`.

## ZeroTier

ZeroTier gives field Pis a private overlay address for remote support. It is not on the data path. Scripts under `scripts/vpn/` wrap `zerotier-cli`; the root `install.sh` installs it from `https://install.zerotier.com` ([install.sh:26-27](https://github.com/ComDevNet/cdn-auto/blob/main/install.sh#L26-L27)).

| Script | What it does |
|---|---|
| `connect.sh` | Stops `zerotier-one`, **deletes** `identity.secret` and `identity.public`, restarts the service, asks for a network id, joins, then polls `listnetworks` every 4 s until the line shows `OK` ([scripts/vpn/connect.sh:12-61](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/vpn/connect.sh#L12-L61)) |
| `status.sh` | `listnetworks` only; never joins or regenerates identity ([scripts/vpn/status.sh:12-43](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/vpn/status.sh#L12-L43)) |
| `disconnect.sh` | `zerotier-cli leave` for every network showing `OK` ([scripts/vpn/disconnect.sh:11-41](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/vpn/disconnect.sh#L11-L41)) |

`connect.sh` generates a **new node identity every time**, so a device that reconnects must be re-authorised in the ZeroTier dashboard and appears as a new member. `status.sh` exists so operators can check without that side effect.

The sibling `oc4d-gateway` is a Node proxy and SSH bridge that reaches Pis on the ZeroTier network (from its README); cdn-auto does not call it.

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#2d333b','primaryTextColor':'#e6edf3','primaryBorderColor':'#6d5dfc','lineColor':'#8b949e','secondaryColor':'#161b22','tertiaryColor':'#161b22','background':'#161b22','mainBkg':'#2d333b','nodeBorder':'#6d5dfc','actorBkg':'#2d333b','actorBorder':'#6d5dfc','actorTextColor':'#e6edf3','actorLineColor':'#8b949e','signalColor':'#8b949e','signalTextColor':'#e6edf3','noteBkgColor':'#2d333b','noteTextColor':'#e6edf3','noteBorderColor':'#30363d','activationBkgColor':'#30363d','sequenceNumberColor':'#e6edf3','loopTextColor':'#e6edf3','labelBoxBkgColor':'#2d333b','labelBoxBorderColor':'#30363d','labelTextColor':'#e6edf3'}}}%%
sequenceDiagram
  autonumber
  participant Op as operator
  participant C as vpn/connect.sh
  participant Z as zerotier-one
  participant D as ZeroTier dashboard
  Op->>C: choose connect
  C->>Z: stop service
  C->>Z: delete identity.secret and identity.public
  C->>Z: start and enable service
  Op->>C: network id
  C->>Z: zerotier-cli join
  Z-->>C: 200 join OK
  loop every 4 seconds
    C->>Z: listnetworks
    Z-->>C: status line
  end
  Op->>D: authorise new member
  Z-->>C: OK
```
<!-- Sources: scripts/vpn/connect.sh:9-73, scripts/vpn/status.sh:1-40, scripts/vpn/README.md:1-12 -->

## Cloud student roster

Optional. `assessment.py` merges rows from up to four places ahead of the local `student-map.csv`: a local JSON or CSV file, an S3 object, an exact URL (with `{parentOrg}`), and a base API URL, each with an optional bearer token (`OC4D_CLOUD_API_TOKEN`). Each failure is a warning only ([scripts/data/process/processors/assessment.py:339-371](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L339-L371)). The roster shape is parsed by `read_json_or_csv_mapping` ([scripts/data/process/processors/assessment.py:224-250](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L224-L250)). The cloud side of `/admin/students` and the `unassigned` redirect are in the `oc4d` repo.

## Sibling repositories

Every sibling below sits next to this repo in `C:\Users\llewe\Documents\00-CODES`. The HEAD commit and date were read locally on 2026-12-03 and describe the checkout, not any deployed version.

| Repo | HEAD | Role relative to cdn-auto | Evidence of the link |
|---|---|---|---|
| `oc4d` | `8482daae` (2026-12-03) | Cloud: S3-triggered Lambda `oc4d-csv-report-generator-triggered-lambda`, DynamoDB, dashboards, `/admin/students` | `workspaces/infra/lib/lambda/csv-report-generator-triggered.ts` routes `MarkingSchemes`, `Assessments`, `StudentReports`, `RACHEL`, `ModuleGaze` keys |
| `oc4d-server` | `0ef47c4d` (2026-11-25) | Field server on the Pi: web UI, Postgres schema, `/api/authentication`, `/api/assessment-results`, writes `/var/log/oc4d` | `workspaces/website/app/api/*` |
| `cdn-module-gaze` | `8cfcdf8` (2026-11-05) | Live module-viewing dashboard on port 3002; writes `/var/log/modulegaze` | `README.md`, `docs/API-Reference.md` |
| `oc4d-gateway` | `97efcaf` (2026-11-25) | Proxy and SSH bridge across ZeroTier | `README.md` |

Within this repo, `docs/DEVELOPER-WIKI.md` already states what it does **not** own: `oc4d-server` Prisma migrations, cloud Lambdas and DynamoDB, OC4D Docker images, Terraform, GitHub Actions ([docs/DEVELOPER-WIKI.md:12](https://github.com/ComDevNet/cdn-auto/blob/main/docs/DEVELOPER-WIKI.md#L12)). It also records that cdn-auto does not POST analytics to `oc4d-server` ([docs/DEVELOPER-WIKI.md:60](https://github.com/ComDevNet/cdn-auto/blob/main/docs/DEVELOPER-WIKI.md#L60)).

> **Doc drift.** `docs/DEVELOPER-WIKI.md` §14 describes the Lambda as accepting only `RACHEL` and `Kolibri` and skipping assessments. The checkout above also has handlers for `Assessments`, `MarkingSchemes`, `StudentReports`, and `ModuleGaze`. Re-verify against the repo you actually deploy.

## Failure behaviour summary

| Dependency fails | What cdn-auto does |
|---|---|
| `/var/log/*` source missing | Skip that stream, continue the run |
| Postgres unreachable | Log a JSON warning, try the API |
| API unreachable too | Assessment stage returns 1; harvest continues; RACHEL and ModuleGaze are unaffected |
| ModuleGaze API down | Names fall back to the map CSV or the raw id |
| S3 unreachable | `has_internet` or the upload fails; items stay pending; marker `.last_dispatch_offline` or `.last_dispatch_error` |
| Cloud roster unreachable | Warning; local map and S3 prefixes still apply |
| AWS CLI missing | Prefix sync is skipped with a warning ([assessment.py:386-388](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L386-L388)); uploads fail |

## Related Pages

- [Upload and S3](../03-data-pipeline/upload-and-s3.md): key contracts, flush, verified cleanup, cloud ingest
- [Assessments](../03-data-pipeline/assessments.md): Postgres and API use in detail
- [Collection and Processing](../03-data-pipeline/collection-and-processing.md): ModuleGaze session parsing
- [automation.conf reference](../04-configuration/automation-conf.md): endpoint and bucket keys
- [Security](../08-security/security.md): credentials, sudo docker, ZeroTier identity handling
- [Database backup](../06-operations/database-backup.md)
- [Architecture overview](../02-architecture/system-overview.md)

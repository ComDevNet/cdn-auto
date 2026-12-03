---
title: "OC4D Assessments"
description: "How assessment.py reads results from the local OC4D database (API fallback), resolves student and assessment identities, builds marking schemes, and queues S3 uploads"
---

# OC4D Assessments

The assessment stream copies quiz and exam results from the local `oc4d-server` install into the cloud `oc4d` bucket. It is separate from the usage-log stream described in [Collection and Processing](./collection-and-processing.md): it has its own processor (`assessment.py`), its own queue stage (`OC4DAssessments`), its own bucket (`OC4D_BUCKET`, default `oc4d-raw-reports`), and its own key contract.

It only runs when `OC4D_ASSESSMENTS_ENABLED` is `1` (or `true`) in `automation.conf` ([scripts/data/lib/oc4d_assessment_helpers.sh:126-128](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L126-L128)). The configure menu offers it only for `v2` and `v6` servers ([scripts/data/automation/configure.sh:296-315](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L296-L315)).

## What one harvest does

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#2d333b','primaryTextColor':'#e6edf3','primaryBorderColor':'#6d5dfc','lineColor':'#8b949e','secondaryColor':'#161b22','tertiaryColor':'#161b22','background':'#161b22','mainBkg':'#2d333b','nodeBorder':'#6d5dfc','clusterBkg':'#161b22','clusterBorder':'#30363d','titleColor':'#e6edf3','edgeLabelBackground':'#161b22','labelColor':'#e6edf3','transitionColor':'#8b949e','stateLabelColor':'#e6edf3','stateBkg':'#2d333b','compositeBackground':'#161b22','altBackground':'#161b22','noteBkgColor':'#2d333b','noteTextColor':'#e6edf3','attributeBackgroundColorOdd':'#2d333b','attributeBackgroundColorEven':'#161b22'}}}%%
flowchart TB
  start["runner.sh process_oc4d_assessments"]
  en{"OC4D_ASSESSMENTS_ENABLED"}
  src{"OC4D_ASSESSMENT_SOURCE is api"}
  db["fetch_db_payload via psql URL or docker exec"]
  api["fetch_api_payload GET /api/assessment-results"]
  payload["JSON payload: data, questionsByAssessmentId, richQuestionsByAssessmentId, assessmentsById"]
  auto["automatic_assessment_id_map"]
  schemes["process_marking_schemes"]
  results["process_api_results"]
  manifest["staging_TS/manifest.json"]
  queue["queue_oc4d_one into OC4DAssessments/pending"]
  skip["skip stage"]
  fail["exit 1 when no source dir"]
  start --> en
  en -->|"no"| skip
  en -->|"yes"| src
  src -->|"no"| db
  src -->|"yes"| api
  db -->|"RuntimeError"| api
  db --> payload
  api --> payload
  api -->|"RuntimeError"| fail
  payload --> auto --> schemes --> results --> manifest --> queue
  classDef n fill:#2d333b,stroke:#6d5dfc,color:#e6edf3
  classDef d fill:#161b22,stroke:#30363d,color:#8b949e
  class start,db,api,payload,auto,schemes,results,manifest,queue n
  class en,src,skip,fail d
```
<!-- Sources: scripts/data/automation/runner.sh:314-440, scripts/data/process/processors/assessment.py:1362-1373, scripts/data/process/processors/assessment.py:1994-2119 -->

The orchestration happens in `main()`:

1. Create `00_DATA/00_OC4D_ASSESSMENTS/staging_{YYYYmmdd_HHMMSS}` ([assessment.py:1997-2000](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L1997-L2000)).
2. Load maps and state (below).
3. If `OC4D_SOURCE_DIR` points at a directory, ingest `*.csv` files named `{assessment}__{student}.csv` first ([assessment.py:2062-2073](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L2062-L2073)).
4. Fetch the payload, DB first ([assessment.py:2075-2077](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L2075-L2077)).
5. Build automatic assessment IDs, then marking schemes, then per-result CSVs ([assessment.py:2078-2105](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L2078-L2105)).
6. Write `manifest.json`, prune old staging folders, and return 1 only if there were failures and nothing ready ([assessment.py:2112-2119](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L2112-L2119)).

A fetch failure is fatal (exit 1) unless a source directory was also supplied, in which case it is logged as a warning ([assessment.py:2106-2110](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L2106-L2110)).

## Data source: database first, API second

`fetch_assessment_payload` tries the local Postgres, and only when that raises `RuntimeError` does it fall back to HTTP. Setting `OC4D_ASSESSMENT_SOURCE=api` skips the DB attempt ([assessment.py:1362-1373](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L1362-L1373)). The DB path needs no admin password; the API path does (or a token).

### Database access

`_run_psql_query` tries two routes in order, each with a 120 s timeout ([assessment.py:1059-1139](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L1059-L1139)):

1. `psql "$DATABASE_URL" -t -A -c ...` when a URL was resolved **and** `psql` is installed.
2. `sudo docker exec {container} psql -U postgres -d oc4d ...` (plain `docker exec` if there is no sudo). The container is `OC4D_DB_DOCKER_CONTAINER`, then `OC4D_POSTGRES_CONTAINER`, then `oc4d_db` ([assessment.py:1051-1056](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L1051-L1056)).

The URL is searched in this order ([assessment.py:1014-1048](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L1014-L1048)):

| Order | Source |
|---|---|
| 1 | `OC4D_DATABASE_URL` |
| 2 | file named by `OC4D_DATABASE_URL_FILE` |
| 3 | `config/oc4d/database.url`, then `config/oc4d/.database.url` (first line, `#` lines ignored) |
| 4 | `DATABASE_URL` in `/home/pi/oc4d-server/workspaces/website/.env.local`, `/home/pi/oc4d-server/.env`, or `~/oc4d-server/workspaces/website/.env.local` |

`fetch_db_payload` pages through results using `OC4D_API_TAKE` as page size (default 2000) up to `OC4D_API_MAX_RESULTS` (default 100000), from `OC4D_API_START_DATE` (default `2020-01-01`). If a full page still exists past the cap it flags truncation ([assessment.py:1232-1257](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L1232-L1257)). It returns the same JSON shape as the HTTP endpoint, so everything after this point is source-agnostic.

> **Config caveat.** `runner.sh` only forwards a fixed list of `OC4D_*` variables to `assessment.py`, and `automation.conf` is sourced, not exported. `OC4D_API_TAKE`, `OC4D_API_START_DATE`, `OC4D_MARKING_SCHEMES_ENABLED` and `OC4D_POSTGRES_CONTAINER` are **not** in the forwarded list ([scripts/data/automation/runner.sh:331-355](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L331-L355)), so setting them only in `automation.conf` has no effect; the processor falls back to its defaults. The manual scripts forward an even shorter list and omit the DB and source-selection variables ([scripts/data/upload/oc4d_assessments.sh:72-87](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/upload/oc4d_assessments.sh#L72-L87)).

### HTTP fallback

`GET {OC4D_API_BASE_URL}/api/assessment-results?scope=all&take={take}&startDate={date}` with a bearer token, 60 s timeout ([assessment.py:1376-1415](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L1376-L1415)). The token is `OC4D_API_TOKEN`, or minted by POSTing `identifier` and `password` to `/api/authentication` (credentials from `OC4D_API_IDENTIFIER`, `OC4D_API_PASSWORD`, or `OC4D_API_CREDENTIALS_FILE`). On 401 or 403 with a supplied token, it retries once with a freshly minted one ([assessment.py:947-994](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L947-L994), [assessment.py:1396-1409](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L1396-L1409)). The server side of these two routes lives in the sibling `oc4d-server` repo; see [External Systems](../05-integrations/external-systems.md).

## Identity mapping

Every result row needs a **student ID** and an **assessment ID**, plus a **parent org**, because they are path segments of the S3 key.

### Student IDs

Rows are indexed from two sources, and the later source overrides the earlier one ([assessment.py:2039-2040](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L2039-L2040)):

1. **Cloud roster** (first): a local file, an S3 object, an exact URL (with `{parentOrg}` substituted), and/or a roster API base URL, in that order ([assessment.py:339-371](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L339-L371)). Failures are warnings, not errors.
2. **Local `student-map.csv`** (override): columns `source_student_name,studentId,parentOrg`.

`resolve_student_id` then follows this ladder ([assessment.py:424-482](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L424-L482)):

1. Look up, in order, lower-cased email, username, name, user id, and raw user id in the map.
2. Else look for an existing student folder in S3 whose normalized name matches the username, email local-part, email, name, or id (`OC4D_STUDENT_PREFIX_SYNC`, default on). These prefixes are listed under `{parentOrg}/Assessments/`, `{parentOrg}/StudentReports/` and `{parentOrg}/RACHEL/` ([assessment.py:374-421](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L374-L421)).
3. Else use `OC4D_UNASSIGNED_STUDENT_ID` (default `unassigned`), mark the entry `unassigned`, and add four `Source ...` identity columns to the CSV so the cloud can match it later.

Rows ingested from `OC4D_SOURCE_DIR` use only the map (step 1). An unmapped student raises `KeyError`, which becomes a `failed` manifest entry; there is **no** `unassigned` fallback on that path ([assessment.py:1591-1599](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L1591-L1599), [assessment.py:1633-1641](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L1633-L1641)).

### Assessment IDs

`resolve_assessment_mapping` checks, in order ([assessment.py:485-525](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L485-L525)):

1. The local server's assessment id in `assessment-map.csv` (`source_assessment_name,assessmentId,parentOrg`).
2. An **automatic** id from `automatic_assessment_id_map`; if the title is also in the map it borrows that row's org.
3. The assessment title in the map.
4. Otherwise a slug of the title (or id), with no forced org, so the student's resolved organisation is kept ([assessment.py:521-525](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L521-L525)).

### Automatic IDs by question fingerprint

Two local assessments can share a title but have different questions. `automatic_assessment_id_map` groups unmapped assessments by their base slug and hashes each one's canonical question set ([assessment.py:562-657](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L562-L657)):

- One distinct fingerprint in a group: every source id gets the plain slug.
- Several fingerprints: the one with the **oldest result** keeps the plain slug; the others get `{slug}-{first 8 hex of fingerprint}`.
- Identical question sets deliberately share one ID and one marking scheme.
- Assessments already matched directly in the map are skipped.

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#2d333b','primaryTextColor':'#e6edf3','primaryBorderColor':'#6d5dfc','lineColor':'#8b949e','secondaryColor':'#161b22','tertiaryColor':'#161b22','background':'#161b22','mainBkg':'#2d333b','nodeBorder':'#6d5dfc','clusterBkg':'#161b22','clusterBorder':'#30363d','titleColor':'#e6edf3','edgeLabelBackground':'#161b22','labelColor':'#e6edf3','transitionColor':'#8b949e','stateLabelColor':'#e6edf3','stateBkg':'#2d333b','compositeBackground':'#161b22','altBackground':'#161b22','noteBkgColor':'#2d333b','noteTextColor':'#e6edf3','attributeBackgroundColorOdd':'#2d333b','attributeBackgroundColorEven':'#161b22'}}}%%
flowchart LR
  row["result row"]
  m1{"in student map"}
  m2{"matching S3 student prefix"}
  un["studentId = unassigned plus Source columns"]
  sid["studentId"]
  a1{"assessment id in map"}
  a2{"automatic id exists"}
  a3{"title in map"}
  slug["slug of title"]
  aid["assessmentId"]
  key["build_object_key"]
  row --> m1
  m1 -->|"yes"| sid
  m1 -->|"no"| m2
  m2 -->|"yes"| sid
  m2 -->|"no"| un --> sid
  row --> a1
  a1 -->|"yes"| aid
  a1 -->|"no"| a2
  a2 -->|"yes"| aid
  a2 -->|"no"| a3
  a3 -->|"yes"| aid
  a3 -->|"no"| slug --> aid
  sid --> key
  aid --> key
  classDef n fill:#2d333b,stroke:#6d5dfc,color:#e6edf3
  classDef d fill:#161b22,stroke:#30363d,color:#8b949e
  class row,sid,aid,key,un,slug n
  class m1,m2,a1,a2,a3 d
```
<!-- Sources: scripts/data/process/processors/assessment.py:424-525, scripts/data/process/processors/assessment.py:1466-1503 -->

## Result CSVs

For each result not yet in the state file, `write_result_csv` writes a two-row CSV: a header and one data row ([assessment.py:882-924](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L882-L924)).

| Column group | Content |
|---|---|
| `Timestamp` | `createdAt` normalised by `parse_created_at` |
| `Source Email`, `Source Username`, `Source Name`, `Source User Id` | only for `unassigned` rows |
| question columns | one per question, headed by the question prompt, valued with the selected answer text |

If a question set is unavailable it falls back to generic columns derived from the raw answers (`used_answer_fallback: true`). Duplicate headers are made unique and the finished file is validated by re-reading it ([assessment.py:770-780](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L770-L780), [assessment.py:865-879](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L865-L879)).

The file name comes from the S3 key (below) so local and remote names match.

## Marking schemes

Unless `OC4D_MARKING_SCHEMES_ENABLED` is `0`, `process_marking_schemes` emits two files per (assessment, org) pair ([assessment.py:1780-1960](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L1780-L1960)):

| File | Format | Contents |
|---|---|---|
| `pi-sync-marking-scheme.csv` | two rows | row 1 = question prompts, row 2 = correct answers ([assessment.py:1765-1777](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L1765-L1777)) |
| `pi-sync-subject.json` | JSON | `subjectName`, `moduleName`, `assessmentName`, `source: "pi-sync"`, `questions`, `targetOrg`, `sourceAssessmentId`, `autoAssessmentMapping` ([assessment.py:1737-1762](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L1737-L1762)) |

**Subject name** is the first category of the assessment's module, else the module name, else the assessment title, else `General` ([assessment.py:1671-1689](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L1671-L1689)).

**Target orgs** are the mapped org if there is one; otherwise every organisation in which a student actually has a result for that assessment. If neither exists the scheme is `skipped` with reason `no organisation mapping or organisation-scoped result` ([assessment.py:1888-1904](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L1888-L1904)).

Both files are written even when the results are already uploaded; they are not filtered by the state file. De-duplication happens later, in the queue, with a content hash and a delivery version (see [Queue behaviour](#queue-behaviour)).

## S3 key contract

All assessment objects go to `OC4D_BUCKET` (not `S3_BUCKET`), with no `S3_SUBFOLDER`.

| Object | Key | Built by |
|---|---|---|
| Student result | `{parentOrg}/Assessments/{studentId}/{assessmentId}/{base}__{isoTs}.csv` | `build_object_key` in Python, `build_oc4d_assessment_key` in bash |
| Marking scheme CSV | `{parentOrg}/MarkingSchemes/{assessmentId}/pi-sync-marking-scheme.csv` | `process_marking_schemes` |
| Subject metadata | `{parentOrg}/MarkingSchemes/{assessmentId}/pi-sync-subject.json` | `process_marking_schemes` |

Details of the result key:

- `base` is the lower-cased title with anything outside `[a-z0-9._-]` replaced by `-` ([assessment.py:42-45](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L42-L45)).
- `isoTs` is the result's `createdAt` with `:` turned into `-` so the key is filename safe ([assessment.py:37-39](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L37-L39)).
- The key must match `^[^/]+/Assessments/[^/]+/[^/]+/[^/]+__[^/]+\.csv$` or the row fails ([assessment.py:28-30](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L28-L30), [assessment.py:52-69](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L52-L69)).
- The upload helper re-validates with shell globs: `*/Assessments/*/*/*__*.csv`, or `*/MarkingSchemes/*/*.csv` or `.json` ([scripts/data/lib/oc4d_assessment_helpers.sh:88-124](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L88-L124)).

Because `createdAt` is part of the key, re-running the harvest on an unchanged result regenerates the same key.

## Manifest

`manifest.json` in the staging folder is the hand-off between Python and bash ([assessment.py:1963-1991](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L1963-L1991)):

| Field | Meaning |
|---|---|
| `ready` | result CSVs with `csv`, `s3_key`, `result_id`, `unassigned`, `auto_assessment_mapping`, `question_count` |
| `marking_schemes` | scheme entries with `csv`, `s3_key`, `subject_json`, `subject_s3_key`, `parent_org` |
| `failed` | entries with a `reason` |
| `skipped` | already-uploaded results and unscoped schemes |
| `counts` | totals of the four lists |

The processor also prints one JSON object per stage to stdout (`source`, `counts`, `entries`), which ends up in `automation.log`.

Only the newest `OC4D_STAGING_KEEP` (default 2) `staging_*` folders are kept; older ones are deleted at the end of every run ([assessment.py:1148-1170](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L1148-L1170)).

## Queue behaviour

After the processor exits, `process_oc4d_assessments` reads the newest manifest and enqueues in a fixed order ([scripts/data/automation/runner.sh:357-421](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L357-L421)):

1. every scheme's `pi-sync-subject.json`;
2. every scheme's `pi-sync-marking-scheme.csv`;
3. every result CSV, **with its `result_id`**.

The order matters: the cloud needs subject metadata before the scheme CSV triggers ingestion, though the handler also reprocesses on late metadata arrival ([scripts/data/lib/oc4d_assessment_helpers.sh:305-309](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L305-L309)).

`queue_oc4d_one` copies the file into `OC4DAssessments/pending` and writes a `.oc4dkey` sidecar whose lines are the S3 key, the optional result id, and for marking schemes the delivery version ([scripts/data/lib/oc4d_assessment_helpers.sh:276-291](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L276-L291)). It skips the file when any of these hold ([scripts/data/lib/oc4d_assessment_helpers.sh:226-274](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L226-L274)):

- an `.s3receipt` in `completed/` matches the payload hash, key, bucket, and (for schemes) version;
- an identical payload with the same key is already in `uploading/` or `completed/`;
- an identical payload with the same key is already `pending` (the sidecar's result id is refreshed).

`OC4D_SCHEME_DELIVERY_VERSION` (default 2) is bumped when completed schemes must be sent again; a version mismatch defeats the skip ([scripts/data/lib/oc4d_assessment_helpers.sh:8-14](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L8-L14)). Details of flushing and receipts are in [Upload and S3](./upload-and-s3.md).

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#2d333b','primaryTextColor':'#e6edf3','primaryBorderColor':'#6d5dfc','lineColor':'#8b949e','secondaryColor':'#161b22','tertiaryColor':'#161b22','background':'#161b22','mainBkg':'#2d333b','nodeBorder':'#6d5dfc','actorBkg':'#2d333b','actorBorder':'#6d5dfc','actorTextColor':'#e6edf3','actorLineColor':'#8b949e','signalColor':'#8b949e','signalTextColor':'#e6edf3','noteBkgColor':'#2d333b','noteTextColor':'#e6edf3','noteBorderColor':'#30363d','activationBkgColor':'#30363d','sequenceNumberColor':'#e6edf3','loopTextColor':'#e6edf3','labelBoxBkgColor':'#2d333b','labelBoxBorderColor':'#30363d','labelTextColor':'#e6edf3'}}}%%
sequenceDiagram
  autonumber
  participant R as runner.sh harvest
  participant P as assessment.py
  participant S as staging manifest
  participant Q as OC4DAssessments pending
  participant D as runner.sh dispatch
  participant B as OC4D_BUCKET
  participant U as uploaded-state.json
  R->>P: run with forwarded OC4D env
  P->>U: load uploadedIds
  P->>S: write CSVs, schemes, manifest.json
  R->>S: read manifest
  R->>Q: queue_oc4d_one subject, scheme, results
  Note over Q: sidecar line 1 key, line 2 result id, line 3 version
  D->>Q: flush_oc4d_queue
  Q->>B: aws s3 cp via background_aws_upload
  B-->>D: success
  D->>U: record_oc4d_uploaded_id after success only
```
<!-- Sources: scripts/data/automation/runner.sh:314-440, scripts/data/lib/oc4d_assessment_helpers.sh:144-179, scripts/data/lib/oc4d_assessment_helpers.sh:294-351 -->

## Uploaded state (idempotency)

`00_DATA/00_OC4D_ASSESSMENTS/uploaded-state.json` holds `{"formatVersion": 2, "uploadedIds": [...]}` ([scripts/data/lib/oc4d_assessment_helpers.sh:149-177](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L149-L177)). The rules:

- `assessment.py` **reads** it (`load_state`) and skips any result whose id is listed, recording the reason `already uploaded` in the manifest ([assessment.py:927-935](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L927-L935), [assessment.py:1448-1454](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L1448-L1454)).
- The **only writer in the live path** is `record_oc4d_uploaded_id`, called after a successful S3 upload in `flush_oc4d_queue` (and by the manual upload scripts). It writes atomically through a `.tmp` file and `replace`.
- `save_state` in `assessment.py` exists but nothing calls it, so enqueueing alone never marks a result as done ([assessment.py:938-944](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L938-L944)).
- Marking-scheme files carry no result id, so they never touch the state file; they are de-duplicated by hash and version instead.

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#2d333b','primaryTextColor':'#e6edf3','primaryBorderColor':'#6d5dfc','lineColor':'#8b949e','secondaryColor':'#161b22','tertiaryColor':'#161b22','background':'#161b22','mainBkg':'#2d333b','nodeBorder':'#6d5dfc','clusterBkg':'#161b22','clusterBorder':'#30363d','titleColor':'#e6edf3','edgeLabelBackground':'#161b22','labelColor':'#e6edf3','transitionColor':'#8b949e','stateLabelColor':'#e6edf3','stateBkg':'#2d333b','compositeBackground':'#161b22','altBackground':'#161b22','noteBkgColor':'#2d333b','noteTextColor':'#e6edf3','attributeBackgroundColorOdd':'#2d333b','attributeBackgroundColorEven':'#161b22'}}}%%
stateDiagram-v2
  [*] --> Staged: manifest ready entry
  Staged --> Pending: queue_oc4d_one with sidecar
  Staged --> Skipped: receipt or identical payload
  Pending --> Uploading: flush moves item
  Uploading --> Completed: aws s3 cp ok
  Uploading --> Pending: upload failed
  Completed --> Recorded: result_id added to state file
  Completed --> Verified: verify_s3_cleanup writes s3receipt
  Verified --> [*]: local copy deleted
  Recorded --> [*]
  Skipped --> [*]
```
<!-- Sources: scripts/data/lib/oc4d_assessment_helpers.sh:204-351, scripts/data/automation/verify_s3_cleanup.py:118-150, scripts/data/lib/s3_helpers.sh:132-148 -->

## Manual runs

`Upload → 3. Upload OC4D Assessments` runs `oc4d_assessments.sh`; `oc4d_assessments_once.sh` is the non-interactive variant. Both flush the existing queue first when online, run the processor, then upload each manifest entry directly (`upload_oc4d_one`) and queue only on failure or when offline ([scripts/data/upload/oc4d_assessments.sh:62-69](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/upload/oc4d_assessments.sh#L62-L69), [scripts/data/upload/oc4d_assessments.sh:160-197](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/upload/oc4d_assessments.sh#L160-L197), [scripts/data/upload/oc4d_assessments_once.sh:141-178](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/upload/oc4d_assessments_once.sh#L141-L178)). State ids are written at the end for the results that were uploaded.

## Cloud side

What the cloud does with these keys is documented from the sibling `oc4d` checkout (HEAD `8482daae`, 2026-12-03) in [Upload and S3](./upload-and-s3.md#cloud-ingest-reality). In short, `Assessments/` and `MarkingSchemes/` keys are handled by dedicated ingest functions in the same S3-triggered Lambda, and an `unassigned` student folder is redirected when the cloud can match the `Source ...` identity columns to a student.

## Local mapping files

| File | Columns | Notes |
|---|---|---|
| `config/oc4d/student-map.csv` | `source_student_name,studentId,parentOrg` | gitignored; created from the example on configure; overrides cloud roster |
| `config/oc4d/assessment-map.csv` | `source_assessment_name,assessmentId,parentOrg` | gitignored; keys may be an id or a title |
| `config/oc4d/database.url` | one line | optional Postgres URL |
| `config/oc4d/api-credentials` | `OC4D_API_IDENTIFIER`, `OC4D_API_PASSWORD` | optional; point `OC4D_API_CREDENTIALS_FILE` at it |

Templates are in [config/README.md](https://github.com/ComDevNet/cdn-auto/blob/main/config/README.md) and `config/oc4d/*.example*`. Mapping CSV loading is in [assessment.py:72-107](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L72-L107) and the copy-on-configure logic in [scripts/data/automation/configure.sh:105-115](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L105-L115).

## Related Pages

- [Collection and Processing](./collection-and-processing.md): the usage-log stream that shares the harvest run
- [Upload and S3](./upload-and-s3.md): flush, receipts, and what the cloud ingests
- [automation.conf reference](../04-configuration/automation-conf.md): every `OC4D_*` key and which ones reach the processor
- [External Systems](../05-integrations/external-systems.md): Postgres, `oc4d-server` API, cloud roster
- [Queue protocol](../02-architecture/queue-protocol.md)
- [Harvest and dispatch](../02-architecture/harvest-dispatch.md)

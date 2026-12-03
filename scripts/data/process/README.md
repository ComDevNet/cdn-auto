# Processing

Turn collected logs into CSV summaries.

Processors

- v1/v4 -> [processors/log.py](./processors/log.py)
- v2/v5 (oc4d) -> [processors/logv2.py](./processors/logv2.py)
- v2/v5 (cape_coast_d) -> [processors/castle.py](./processors/castle.py)
- v3/dhub -> [processors/dhub.py](./processors/dhub.py)
- v4/v6 -> [processors/log-v6.py](./processors/log-v6.py)
- ModuleGaze -> [processors/modulegaze.py](./processors/modulegaze.py)
- OC4D assessments -> [processors/assessment.py](./processors/assessment.py) (DB-first results + marking schemes; used by automation / upload menus, not the log `logs.sh` path)

Outputs

- summary.csv written to 00_DATA/00_PROCESSED/RUN_FOLDER/
- Individual per-file CSVs are also generated alongside summary.csv
- After successful processing, the raw collection folder in 00_DATA/RUN_FOLDER/ is removed automatically
- Automation removes the processed working folder after verifying the durable queue copy; manual uploads remove it after success. Empty schedule windows also remove the working folder. Failed enqueue attempts preserve it.
- V5/V6 and D-Hub summaries combine only per-log CSVs created in the current processing pass, excluding prior filtered exports and stale CSVs.

CSV schemas

- v4/log.py: columns = [IP Address, Access Date, Module Viewed, Status Code, Data Saved (GB), Device Used, Browser Used]
- v5/logv2.py: columns = [IP Address, Access Date, Module Viewed, Status Code, Data Saved (GB), Device Used, Browser Used]
- v5/castle.py: columns = [IP Address, Access Date, Access Time, Module Viewed, Location Viewed, Status Code, Data Saved (GB), Device Used, Browser Used]
- v3/dhub.py: columns = [IP Address, Access Date, Module Viewed, Status Code, Data Saved (GB), Device Used, Browser Used]
- v6/log-v6.py: columns = [IP Address, Access Date, Access Time, User, Module Viewed, Status Code, Data Saved (GB), Device Used, Browser Used]
- ModuleGaze/modulegaze.py: columns = [User, Access Time, IP Address, Access Date, Module Viewed, Duration Seconds]
- OC4D assessments: first column `Timestamp`, then question prompts (or generic answer columns); S3 key `{parentOrg}/Assessments/{studentId}/{assessmentId}/{base}__{isoTs}.csv`. Marking schemes upload separately under `MarkingSchemes/`. See [Assessments wiki](../../../docs/wiki/03-data-pipeline/assessments.md) and [DEVELOPER-WIKI.md §10–11](../../../docs/DEVELOPER-WIKI.md#10-oc4d-assessment-pipeline-detailed).

Notes & edge cases

- logv2.py expects each line to be JSON with a message field containing a combined-log-like string
- dhub.py is based on logv2.py but extracts module names from extended D-Hub paths: `/uploads/modules/[id]/[module-name]`, `/modules/[id]/[module-name]`, or `/uploads/other-modules/[module-name]`
- log-v6.py is similar to dhub.py but for logs stored in /var/log/oc4d folder with oc4d-*.log filename pattern
- castle.py parses a more structured message; it logs regex and timestamp errors into error_log.txt in the processed folder and normalizes IPv6 ::ffff: prefix
- All processors normalize sizes to gigabytes and parse user agents to OS family and browser family
- ModuleGaze processing uses only session-duration rows from modulegaze-sessions logs so it can be filtered and uploaded as one monthly or scheduled CSV

Usage

- Menu: [main.sh](./main.sh)
- Direct: [logs.sh](./logs.sh)

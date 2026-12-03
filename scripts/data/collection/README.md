# Collection

Collect server logs from:

- v4 (Apache) at /var/log/apache2 (access.log*)
- v5 (OC4D) at /var/log/oc4d (oc4d-*.log, capecoastcastle-*.log, *.gz; excludes *exceptions*)
- v3 (D-Hub) at /var/log/dhub (*.log)
- v6 (Server v6) at /var/log/oc4d (oc4d-*.log, oc4d-*.log.gz; excludes *exceptions*)
- ModuleGaze at /var/log/modulegaze (active session log and daily session .log.zip archives)

Outputs

- Creates a run folder in `00_DATA`:
  - `collection/all.sh` (menu Collect → all types): always `{LOCATION}_logs_YYYY_MM_DD` — including ModuleGaze option 5
  - Dedicated ModuleGaze path `scripts/data/all/v5/collection.sh` and automation harvest: `{LOCATION}_modulegaze_logs_YYYY_MM_DD` (required by `all/v5/process/logs.sh`, which only lists `*modulegaze*logs*`)
- Copies relevant files there
- Decompresses any .gz files in-place for the existing server log processors
- Skips exception logs (e.g., oc4d-exceptions-*.log) to avoid noise

**Pitfall:** After Collect → ModuleGaze via `collection/all.sh`, the hand-off into `v5/process/logs.sh` may show an empty folder list because the folder name lacks `modulegaze`. Prefer Data → Start → V5 ModuleGaze, or automation harvest, for ModuleGaze.

Usage

- Run the menu: [scripts/data/collection/main.sh](../../data/collection/main.sh)
- To collect directly: [scripts/data/collection/all.sh](../../data/collection/all.sh)

Inner workings

- The script prompts for server type and device location (used in the folder name)
- v4 copies files matching access.log* from /var/log/apache2
- v5 copies oc4d logs, Cape Coast Castle logs, and any *.gz files
- v3 copies *.log files from /var/log/dhub
- v6 copies oc4d-*.log and oc4d-*.log.gz files from /var/log/oc4d (excluding exceptions)
- ModuleGaze copies only modulegaze-sessions.log and modulegaze-sessions-*.log.zip from /var/log/modulegaze
- The resulting folder is moved into 00_DATA for the processing stage
- After processing succeeds, that raw run folder is removed automatically; the processed output remains until automation verifies its durable queue copy, or a manual upload succeeds

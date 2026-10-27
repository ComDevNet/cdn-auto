#!/bin/bash

# Memory gates (MemAvailable KiB from /proc/meminfo). Override via env on tight or roomy Pis.
# Light harvest (~256MiB): OC4D assessments only — small DB/API pull + enqueue.
# Full harvest / background upload (~512MiB): RACHEL + ModuleGaze collect/process + dispatch/cleanup.
# Previous hard 768MiB gate blocked all afternoon on 2GB devices with oc4d + other Next apps.
CDN_AUTO_HARVEST_LIGHT_MEM_KB="${CDN_AUTO_HARVEST_LIGHT_MEM_KB:-262144}"   # 256 MiB
CDN_AUTO_HARVEST_FULL_MEM_KB="${CDN_AUTO_HARVEST_FULL_MEM_KB:-524288}"     # 512 MiB
# Uploads (esp. small OC4D assessment CSVs) may proceed below full-harvest headroom.
CDN_AUTO_BG_MEM_MIN_KB="${CDN_AUTO_BG_MEM_MIN_KB:-393216}"                 # 384 MiB

mem_available_kb() {
  local memfile="${CDN_AUTO_MEMINFO_FILE:-/proc/meminfo}"
  awk '/^MemAvailable:/ {print $2}' "$memfile" 2>/dev/null || true
}

_kb_to_mib() {
  local kb="${1:-0}"
  echo $(( (kb + 512) / 1024 ))
}

# Dispatch / verified-cleanup / other background work that should wait for fuller headroom.
background_memory_ready() {
  local available min_kb="${CDN_AUTO_BG_MEM_MIN_KB}"
  available="$(mem_available_kb)"
  if [[ ! "$available" =~ ^[0-9]+$ ]] || (( available < min_kb )); then
    log "[memory] Background work deferred until at least $(_kb_to_mib "$min_kb")MiB is available; data stays queued."
    return 1
  fi
  return 0
}

# Sets HARVEST_MEMORY_TIER to full|light|none. Exit 0 for full/light, 1 for none.
# Tier is a global (not stdout) so log lines are not captured by callers.
harvest_memory_tier() {
  local available light_kb="${CDN_AUTO_HARVEST_LIGHT_MEM_KB}" full_kb="${CDN_AUTO_HARVEST_FULL_MEM_KB}"
  HARVEST_MEMORY_TIER=none
  available="$(mem_available_kb)"
  if [[ ! "$available" =~ ^[0-9]+$ ]]; then
    log "[memory] Cannot read MemAvailable; deferring harvest."
    return 1
  fi
  if (( available >= full_kb )); then
    HARVEST_MEMORY_TIER=full
    return 0
  fi
  if (( available >= light_kb )); then
    HARVEST_MEMORY_TIER=light
    log "[memory] Light harvest only: MemAvailable=${available}kB (<$(_kb_to_mib "$full_kb")MiB full / >=$(_kb_to_mib "$light_kb")MiB light). Skipping RACHEL/ModuleGaze; running OC4D assessments."
    return 0
  fi
  log "[memory] Harvest deferred until at least $(_kb_to_mib "$light_kb")MiB is available (have ${available}kB); data stays queued."
  return 1
}

# Disk pressure only. Memory tiering is separate (harvest_memory_tier).
harvest_storage_ready() {
  local data_dir="$1" queue_root="$2"
  local min_kb="${CDN_AUTO_MIN_FREE_KB:-5242880}"
  local resume_kb="${CDN_AUTO_RESUME_FREE_KB:-8388608}"
  local available used marker
  marker="$queue_root/.harvest_storage_paused"
  read -r available used < <(df -Pk "$data_dir" | awk 'NR==2 {gsub(/%/, "", $5); print $4, $5}')
  if [[ ! "$available" =~ ^[0-9]+$ || ! "$used" =~ ^[0-9]+$ ]]; then
    log "[storage] Cannot measure free space; preserving sources and skipping collection."
    return 1
  fi
  if (( available < min_kb || used >= 90 )); then
    printf '%s free_kb=%s used_percent=%s\n' "$(date -Iseconds)" "$available" "$used" > "$marker"
    log "[storage] Collection paused: free=${available}KB, used=${used}%. Pending uploads and source data are retained."
    return 1
  fi
  if [[ -f "$marker" ]]; then
    if (( available < resume_kb || used > 85 )); then
      log "[storage] Waiting for recovery: need ${resume_kb}KB free and <=85% used."
      return 1
    fi
    rm -f -- "$marker"
    log "[storage] Free space recovered; collection resumed."
  fi
  return 0
}

background_aws_upload() {
  local file_path="$1" destination="$2" region="$3" bytes budget
  bytes="$(wc -c < "$file_path")"
  # Allow large files time to finish at the background bandwidth limit.
  budget="${CDN_AUTO_UPLOAD_TIMEOUT_SECONDS:-$((120 + bytes / 524288))}"
  timeout --signal=TERM --kill-after=10s "${budget}s" \
    env AWS_RETRY_MODE=standard AWS_MAX_ATTEMPTS=3 AWS_PAGER= \
    aws --cli-connect-timeout 10 --cli-read-timeout 30 --region "$region" \
    s3 cp --no-progress --only-show-errors "$file_path" "$destination"
}

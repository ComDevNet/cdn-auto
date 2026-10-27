#!/bin/sh
# cdn-auto status: harvest/dispatch timers, pending queue, upload window

HARVESTER_SERVICE="v5-log-harvester.service"
HARVESTER_TIMER="v5-log-harvester.timer"
DISPATCHER_SERVICE="v5-log-dispatcher.service"
DISPATCHER_TIMER="v5-log-dispatcher.timer"
LEGACY_TIMER="v5-log-processor.timer"
SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" >/dev/null 2>&1 && pwd)
PROJECT_ROOT=$(CDPATH= cd -- "$SCRIPT_DIR/../../.." >/dev/null 2>&1 && pwd)
CONFIG_FILE="$PROJECT_ROOT/config/automation.conf"
LOG_DIR="/var/log/v5_log_processor"
LOG_FILE="$LOG_DIR/automation.log"
QUEUE_DIR="$PROJECT_ROOT/00_DATA/00_UPLOAD_QUEUE"
PROCESSED_DIR="$PROJECT_ROOT/00_DATA/00_PROCESSED"

ts() { date '+%Y-%m-%d %H:%M:%S'; }
say() { echo "[$(ts)] $*"; }

hr() {
  cols=$(tput cols 2>/dev/null || echo 80)
  printf '%*s\n' "$cols" '' | tr ' ' '-'
}

have() { command -v "$1" >/dev/null 2>&1; }

as_root() {
  if [ "$(id -u)" -eq 0 ]; then
    "$@" 2>/dev/null
    return $?
  fi
  if have sudo && sudo -n true >/dev/null 2>&1; then
    sudo "$@" 2>/dev/null
    return $?
  fi
  "$@" 2>/dev/null
}

CFG_METHOD=""
read_config() {
  f="$CONFIG_FILE"
  if [ -r "$f" ]; then
    CFG_METHOD="direct"
    cat "$f" 2>/dev/null
    return 0
  fi
  if have sudo; then
    if sudo -n cat "$f" >/dev/null 2>&1; then
      CFG_METHOD="sudo-n"
      sudo -n cat "$f" 2>/dev/null
      return $?
    elif sudo cat "$f" >/dev/null 2>&1; then
      CFG_METHOD="sudo"
      sudo cat "$f" 2>/dev/null
      return $?
    fi
  fi
  CFG_METHOD="unreadable"
  return 1
}

count_state() {
  stage="$1"
  state="$2"
  dir="$QUEUE_DIR/$stage/$state"
  if [ ! -d "$dir" ]; then
    echo 0
    return 0
  fi
  find "$dir" -maxdepth 1 -type f \( -name '*.csv' -o -name '*.json' \) 2>/dev/null | wc -l | tr -d ' '
}

show_timer() {
  unit="$1"
  label="$2"
  T_ACTIVE="$(as_root systemctl show "$unit" -p ActiveState --value)"
  T_LAST="$(as_root systemctl show "$unit" -p LastTriggerUSec --value)"
  T_NEXT="$(as_root systemctl show "$unit" -p NextElapseUSecRealtime --value)"
  [ -z "$T_NEXT" ] && T_NEXT="$(as_root systemctl show "$unit" -p NextElapseUSec --value)"
  echo "  $label"
  echo "    Timer      : $unit (${T_ACTIVE:-unknown})"
  echo "    Last run   : ${T_LAST:-<unknown>}"
  echo "    Next run   : ${T_NEXT:-<unknown>}"
}

hr
echo "cdn-auto STATUS  ($(date))"
hr
echo "Project root : $PROJECT_ROOT"
echo "Config file  : $CONFIG_FILE"
echo "Config read  : ${CFG_METHOD:-<not yet>}"

echo
echo "CONFIG"
UPLOAD_WINDOW=""
HARVEST_INTERVAL=""
SCHEDULE_TYPE=""
if content="$(read_config)"; then
  SERVER_VERSION=$(echo "$content" | awk -F= '/^SERVER_VERSION=/{print $2}' | sed 's/^"//; s/"$//')
  DEVICE_LOCATION=$(echo "$content" | awk -F= '/^DEVICE_LOCATION=/{print $2}' | sed 's/^"//; s/"$//')
  PYTHON_SCRIPT=$(echo "$content" | awk -F= '/^PYTHON_SCRIPT=/{print $2}' | sed 's/^"//; s/"$//')
  S3_BUCKET=$(echo "$content" | awk -F= '/^S3_BUCKET=/{print $2}' | sed 's/^"//; s/"$//')
  S3_SUBFOLDER=$(echo "$content" | awk -F= '/^S3_SUBFOLDER=/{print $2}' | sed 's/^"//; s/"$//')
  AWS_PROFILE=$(echo "$content" | awk -F= '/^AWS_PROFILE=/{print $2}' | sed 's/^"//; s/"$//')
  AWS_REGION=$(echo "$content" | awk -F= '/^AWS_REGION=/{print $2}' | sed 's/^"//; s/"$//')
  MODULEGAZE_ENABLED=$(echo "$content" | awk -F= '/^MODULEGAZE_ENABLED=/{print $2}' | sed 's/^"//; s/"$//')
  MODULEGAZE_API_BASE_URL=$(echo "$content" | awk -F= '/^MODULEGAZE_API_BASE_URL=/{print $2}' | sed 's/^"//; s/"$//')
  MODULEGAZE_MODULE_MAP_FILE=$(echo "$content" | awk -F= '/^MODULEGAZE_MODULE_MAP_FILE=/{print $2}' | sed 's/^"//; s/"$//')
  OC4D_ASSESSMENTS_ENABLED=$(echo "$content" | awk -F= '/^OC4D_ASSESSMENTS_ENABLED=/{print $2}' | sed 's/^"//; s/"$//')
  OC4D_API_BASE_URL=$(echo "$content" | awk -F= '/^OC4D_API_BASE_URL=/{print $2}' | sed 's/^"//; s/"$//')
  OC4D_BUCKET=$(echo "$content" | awk -F= '/^OC4D_BUCKET=/{print $2}' | sed 's/^"//; s/"$//')
  OC4D_PARENT_ORG=$(echo "$content" | awk -F= '/^OC4D_PARENT_ORG=/{print $2}' | sed 's/^"//; s/"$//')
  SCHEDULE_TYPE=$(echo "$content" | awk -F= '/^SCHEDULE_TYPE=/{print $2}' | sed 's/^"//; s/"$//')
  HARVEST_INTERVAL=$(echo "$content" | awk -F= '/^HARVEST_INTERVAL=/{print $2}' | sed 's/^"//; s/"$//')
  UPLOAD_WINDOW=$(echo "$content" | awk -F= '/^UPLOAD_WINDOW=/{print $2}' | sed 's/^"//; s/"$//')
  echo "  SERVER_VERSION = ${SERVER_VERSION:-<unset>}"
  echo "  PYTHON_SCRIPT  = ${PYTHON_SCRIPT:-<unset>}"
  echo "  DEVICE_LOCATION= ${DEVICE_LOCATION:-<unset>}"
  echo "  S3_BUCKET      = ${S3_BUCKET:-<unset>}"
  echo "  S3_SUBFOLDER   = ${S3_SUBFOLDER:-<unset>}"
  echo "  FILTER WINDOW  = ${SCHEDULE_TYPE:-<unset>}"
  echo "  HARVEST_INTVL  = ${HARVEST_INTERVAL:-3600}s"
  echo "  UPLOAD_WINDOW  = ${UPLOAD_WINDOW:-<default>}"
  echo "  MODULEGAZE     = ${MODULEGAZE_ENABLED:-1}"
  echo "  MODULEGAZE API = ${MODULEGAZE_API_BASE_URL:-http://127.0.0.1:3002}"
  echo "  MODULEGAZE map = ${MODULEGAZE_MODULE_MAP_FILE:-$PROJECT_ROOT/config/oc4d/module-map.csv}"
  echo "  OC4D assess.   = ${OC4D_ASSESSMENTS_ENABLED:-0}"
  echo "  OC4D API       = ${OC4D_API_BASE_URL:-<unset>}"
  echo "  OC4D bucket    = ${OC4D_BUCKET:-oc4d-raw-reports}"
  echo "  OC4D parentOrg = ${OC4D_PARENT_ORG:-Home-Schooling}"
  echo "  AWS_PROFILE    = ${AWS_PROFILE:-<none>}"
  echo "  AWS_REGION     = ${AWS_REGION:-<none>}"
else
  echo "  (missing or unreadable)"
fi
echo

echo "SYSTEMD"
if have systemctl; then
  show_timer "$HARVESTER_TIMER" "Harvester"
  show_timer "$DISPATCHER_TIMER" "Dispatcher"
  if systemctl list-unit-files "$LEGACY_TIMER" >/dev/null 2>&1; then
    LEG_ACTIVE="$(as_root systemctl show "$LEGACY_TIMER" -p ActiveState --value)"
    echo "  Legacy      : $LEGACY_TIMER (${LEG_ACTIVE:-unknown}) — reinstall to migrate"
  fi
else
  echo "  systemctl not available."
fi
echo

echo "QUEUE"
mkdir -p "$QUEUE_DIR" 2>/dev/null
echo "  Directory  : $QUEUE_DIR"
for stage in RACHEL ModuleGaze OC4DAssessments; do
  p=$(count_state "$stage" pending)
  u=$(count_state "$stage" uploading)
  c=$(count_state "$stage" completed)
  f=$(count_state "$stage" failed)
  echo "  $stage : pending=$p uploading=$u completed=$c failed=$f"
  if [ "$p" != "0" ]; then
    find "$QUEUE_DIR/$stage/pending" -maxdepth 1 -type f \( -name '*.csv' -o -name '*.json' \) -printf '    %TY-%Tm-%Td %TH:%TM %p\n' 2>/dev/null | sort
  fi
done
LAST_H=$(tr -d '\r\n' < "$QUEUE_DIR/.last_harvest_ok" 2>/dev/null || true)
LAST_U=$(tr -d '\r\n' < "$QUEUE_DIR/.last_upload_ok" 2>/dev/null || true)
if [[ -f "$QUEUE_DIR/.harvest_storage_paused" ]]; then
  echo "  Collection paused for storage: $(cat "$QUEUE_DIR/.harvest_storage_paused")"
fi
if [[ -f "$QUEUE_DIR/.last_harvest_memory_blocked" ]]; then
  echo "  Last harvest memory-blocked: $(tr -d '\r\n' < "$QUEUE_DIR/.last_harvest_memory_blocked")"
fi
if [[ -f "$QUEUE_DIR/.last_harvest_light" ]]; then
  echo "  Last light harvest (assessments only): $(tr -d '\r\n' < "$QUEUE_DIR/.last_harvest_light")"
fi
echo "  Last dispatch attempt: $(cat "$QUEUE_DIR/.last_dispatch_attempt" 2>/dev/null || echo '<never>')"
echo "  Last dispatch error: $(cat "$QUEUE_DIR/.last_dispatch_error" 2>/dev/null || echo '<never>')"
echo "  Last harvest OK : ${LAST_H:-<never>}"
echo "  Last upload OK  : ${LAST_U:-<never>}"
if [ -z "$UPLOAD_WINDOW" ] || [ "$UPLOAD_WINDOW" = "always" ]; then
  echo "  Next upload win : always (when dispatcher runs + online)"
else
  echo "  Upload window   : $UPLOAD_WINDOW"
fi
echo

echo "PROCESSED"
if [ -d "$PROCESSED_DIR" ]; then
  LATEST_DIR="$(find "$PROCESSED_DIR" -maxdepth 1 -mindepth 1 -type d -printf '%T@ %p\n' 2>/dev/null | sort -nr | head -n1 | cut -d' ' -f2-)"
  if [ -n "$LATEST_DIR" ]; then
    echo "  Latest dir : $LATEST_DIR"
    find "$LATEST_DIR" -maxdepth 1 -type f -name '*.csv' -printf '    %TY-%Tm-%Td %TH:%TM %p\n' 2>/dev/null | sort
  else
    echo "  No processed runs yet."
  fi
else
  echo "  $PROCESSED_DIR not found."
fi
echo

echo "CONNECTIVITY"
if getent hosts s3.amazonaws.com >/dev/null 2>&1; then
  echo "  DNS        : OK (s3.amazonaws.com)"
else
  echo "  DNS        : FAIL (cannot resolve s3.amazonaws.com)"
fi
if have curl && timeout 5s curl -Is https://s3.amazonaws.com >/dev/null 2>&1; then
  echo "  HTTPS      : OK (S3 endpoint reachable)"
else
  echo "  HTTPS      : FAIL (cannot reach S3 endpoint)"
fi
echo

echo "AWS"
if have aws; then
  WHO="$(as_root aws sts get-caller-identity --query 'Arn' --output text 2>/dev/null)"
  if [ -z "$WHO" ]; then
    WHO="$(aws sts get-caller-identity --query 'Arn' --output text 2>/dev/null)"
  fi
  if [ -z "$WHO" ]; then
    echo "  Identity   : <unavailable>"
  else
    echo "  Identity   : $WHO"
  fi
  if [ -n "$S3_BUCKET" ]; then
    BNAME="${S3_BUCKET#s3://}"; BNAME="${BNAME%%/*}"
    if aws s3api head-bucket --bucket "$BNAME" >/dev/null 2>&1; then
      echo "  Bucket     : $BNAME (reachable)"
    else
      echo "  Bucket     : $BNAME (head-bucket denied/not reachable)"
    fi
    if [ -n "$S3_SUBFOLDER" ]; then
      echo "  Prefix     : ${S3_SUBFOLDER}/RACHEL/"
      echo "  ModuleGaze : ${S3_SUBFOLDER}/ModuleGaze/"
    else
      echo "  Prefix     : RACHEL/"
      echo "  ModuleGaze : ModuleGaze/"
    fi
  fi
else
  echo "  AWS CLI    : not installed"
fi
echo

echo "LOGS (last 50 lines)"
if have journalctl; then
  as_root journalctl -u "$HARVESTER_SERVICE" -u "$DISPATCHER_SERVICE" --no-pager -n 50 2>/dev/null || true
elif [ -f "$LOG_FILE" ]; then
  as_root tail -n 50 "$LOG_FILE" 2>/dev/null || true
else
  echo "  No logs available."
fi
echo
hr
echo "Done."

if [ -t 0 ]; then
  printf "\nPress Enter to return to the main screen..."
  IFS= read -r _
fi

MAIN="$SCRIPT_DIR/main.sh"
if [ -x "$MAIN" ]; then
  exec "$MAIN"
fi

exit 0

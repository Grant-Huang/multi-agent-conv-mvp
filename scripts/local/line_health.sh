#!/usr/bin/env bash
# 各线定时任务健康检查（#628 / R-04，第 6 线）
# 用法：
#   line_health.sh --status                一条命令列出各线状态（cron 装没装/最后成功/最近退出码/暂停）
#   line_health.sh --check                 某线 >6h 无成功 → 向公告单发告警（同因 24h 去重）
#   line_health.sh --self-test             合成假日志自测（不联网、不耗用量）
# 可用环境变量：
#   LINE_TICK_HOME     各线 tick 状态目录（默认 ~/.agentnexus-lines，与 scripts/lines/line-tick.sh 一致）
#   HEALTH_LINES       检查的线号列表（默认 "1 2 3 4 5 6 10"）
#   HEALTH_ALERT_CMD   告警命令模板（默认调 gh 发公告单；自测时用本地文件捕获）
#   HEALTH_ISSUE       公告单号（默认 674，2026 年 12 月公告单；#312 已停用）
#   HEALTH_STALE_HOURS 告警阈值小时数（默认 6）
# 纯 shell，不调用模型。告警走 gh issue comment（cron 环境需 gh 已登录）。
set -u

STATE_HOME="${LINE_TICK_HOME:-$HOME/.agentnexus-lines}"
LINES="${HEALTH_LINES:-1 2 3 4 5 6 10}"
STALE_HOURS="${HEALTH_STALE_HOURS:-6}"
ISSUE="${HEALTH_ISSUE:-674}"
ALERT_CMD="${HEALTH_ALERT_CMD:-gh issue comment $ISSUE --body-file}"
HEALTH_DIR="$STATE_HOME/health-state"
REPO="${HEALTH_REPO:-Grant-Huang/multi-agent-conv-mvp}"

mode="${1:---status}"

# 把日志时间戳 `[YYYY-MM-DD HH:MM:SS]` 转成 epoch（macOS/Linux 兼容）
ts_to_epoch() {
  local ts="$1"
  if date -j -f '%F %T' "$ts" '+%s' >/dev/null 2>&1; then
    date -j -f '%F %T' "$ts" '+%s'
  else
    date -d "$ts" '+%s' 2>/dev/null || echo ""
  fi
}

# 主检出根目录：worktree 下取公共 .git 的上一级；LINE_HEALTH_MAIN_DIR 可覆盖（自测用）
MAIN_DIR="${LINE_HEALTH_MAIN_DIR:-}"
main_dir() {
  if [ -n "$MAIN_DIR" ]; then printf '%s' "$MAIN_DIR"; return 0; fi
  local repo gd
  repo="$(cd "$(dirname "$0")/.." && pwd)"
  gd="$(git -C "$repo" rev-parse --path-format=absolute --git-common-dir 2>/dev/null)" || return 0
  [ -n "$gd" ] && printf '%s' "$(dirname "$gd")"
  return 0
}

# 主目录线号残留（D-73：线号只允许设在各线自己的目录；主目录残留即异常）
main_dir_line() {
  local md; md="$(main_dir)"
  [ -n "$md" ] && [ -d "$md" ] || return 0
  git -C "$md" config --get agentnexus.line 2>/dev/null || true
}

# 同因 24h 去重；返回 0=应告警。$1=状态键 $2=原因 $3=now_epoch
dedup_ok() {
  local key="$1" reason="$2" now_e="$3" pr pe
  [ -e "$key" ] || return 0
  pr="$(cut -d'|' -f1 "$key")"; pe="$(cut -d'|' -f2 "$key")"
  if [ "$pr" = "$reason" ] && [ -n "$pe" ] && [ $(( now_e - pe )) -lt 86400 ]; then return 1; fi
  return 0
}

# 告警体投递（沿用 HEALTH_CAPTURE / ALERT_CMD=CAPTURE / 命令串约定）；失败返回 1
deliver_body() { # $1=body 文件路径
  local body="$1"
  if [ -n "${HEALTH_CAPTURE:-}" ]; then
    mkdir -p "$(dirname "$HEALTH_CAPTURE")"
    cat "$body" >> "$HEALTH_CAPTURE"
    return 0
  fi
  if [ "$ALERT_CMD" = "CAPTURE" ]; then
    mkdir -p "$(dirname /tmp/health-alerts.txt)"
    cat "$body" >> /tmp/health-alerts.txt
    return 0
  fi
  local -a acmd
  read -r -a acmd <<< "$ALERT_CMD"
  if ! "${acmd[@]}" "$body"; then
    echo "告警发送失败（ALERT_CMD 退出码 $?）: $ALERT_CMD" >&2
    return 1
  fi
  return 0
}

# 某线最后成功（结束，退出码 0）的时间戳与文件；stdout: "epoch|时间串|日志文件"，失败输出空
last_success() {
  local n="$1" log_dir="$STATE_HOME/logs" f best_f="" best_ts="" line ts
  [ -d "$log_dir" ] || return 0
  for f in "$log_dir"/line-"$n"-*.log; do
    [ -e "$f" ] || continue
    while IFS= read -r line; do
      ts="${line#\[*\] }"; ts="${line#\[]}"; ts="$(printf '%s' "$line" | sed -E 's/^\[([0-9-]{10} [0-9:]{8})\] .*/\1/')"
      case "$line" in
        *结束，退出码\ 0*)
          if [ -z "$best_ts" ] || [ "$(ts_to_epoch "$ts")" -gt "$(ts_to_epoch "$best_ts")" ] 2>/dev/null; then
            best_ts="$ts"; best_f="$f"
          fi ;;
      esac
    done < "$f"
  done
  [ -n "$best_ts" ] && printf '%s|%s|%s\n' "$(ts_to_epoch "$best_ts")" "$best_ts" "$best_f"
  return 0
}

# 某线最近一条结果行（退出码/超时/暂停），stdout: "结果串|时间串"，无则空
last_result() {
  local n="$1" f log_dir="$STATE_HOME/logs" best_ts="" best_line="" line ts
  for f in "$log_dir"/line-"$n"-*.log; do
    [ -e "$f" ] || continue
    while IFS= read -r line; do
      case "$line" in
        *结束，退出码*|*超时，已终止*|*已暂停*|*加锁失败*)
          ts="$(printf '%s' "$line" | sed -E 's/^\[([0-9-]{10} [0-9:]{8})\] .*/\1/')"
          best_line="${line#\[*\] }"; best_ts="$ts" ;;
      esac
    done < "$f"
  done
  [ -n "$best_line" ] && printf '%s|%s\n' "$best_line" "$best_ts"
  return 0
}

cron_installed() {
  crontab -l 2>/dev/null | grep -q "line-tick.sh[[:space:]]*$1\b" && echo yes || echo no
}

do_status() {
  printf '%-4s %-6s %-12s %-22s %-28s %s\n' 线 cron 已暂停 最后成功 最近结果 日志
  for n in $LINES; do
    local ci ci_s paused ps last
    ci="$(cron_installed "$n")"; [ "$ci" = yes ] && ci_s=已装 || ci_s=未装
    [ -e "$STATE_HOME/line-$n.pause" ] && ps=是 || ps=否
    last="$(last_success "$n")"
    if [ -n "$last" ]; then
      ls_t="$(printf '%s' "$last" | cut -d'|' -f2)"
      ls_f="$(printf '%s' "$last" | cut -d'|' -f3)"
    else
      ls_t="从未成功"; ls_f="-"
    fi
    lr="$(last_result "$n")"
    lr_s="$(printf '%s' "$lr" | cut -d'|' -f1)"; [ -z "$lr_s" ] && lr_s="无日志"
    printf '%-4s %-6s %-12s %-22s %-28s %s\n' "$n" "$ci_s" "$ps" "$ls_t" "${lr_s:0:26}" "$(basename "$ls_f")"
  done
  local ml
  ml="$(main_dir_line)"
  if [ -n "$ml" ]; then
    printf '%s\n' "主目录线号: ${ml}（异常——主目录不应设线号；删除：git config --worktree --unset agentnexus.line）"
  else
    printf '%s\n' "主目录线号: （空，正常）"
  fi
}

alert() { # $1=线号 $2=原因 $3=最后成功描述
  local n="$1" reason="$2" lastdesc="$3"
  local body; body="$(mktemp)"
  cat > "$body" <<EOF
**⏰ 线程定时任务告警（本机健康检查，#628/R-04）** — $(date '+%F %T')

- **第 ${n} 线**超过 ${STALE_HOURS} 小时没有成功跑完一轮 line-tick。
- 最后成功：${lastdesc}
- 现状原因：${reason}
- 本机健康检查输出见 \`scripts/local/line_health.sh --status\`（同因 24 小时内只告警一次）。
EOF
  if [ -n "${HEALTH_CAPTURE:-}" ]; then
    mkdir -p "$(dirname "$HEALTH_CAPTURE")"
    cat "$body" >> "$HEALTH_CAPTURE"
    echo "告警已捕获: $HEALTH_CAPTURE"
  elif [ "$ALERT_CMD" = "CAPTURE" ]; then
    mkdir -p "$(dirname /tmp/health-alerts.txt)"
    cat "$body" >> /tmp/health-alerts.txt
  else
    # ALERT_CMD 是带参数的命令串（默认 `gh issue comment <单号> --body-file`），
    # 必须按词拆分执行；整串当命令名会 "command not found"（2026-12-05 实测修复）。
    deliver_body "$body" || { rm -f "$body"; return 1; }
  fi
  rm -f "$body"
}

alert_maindir() { # $1=线号残留值 $2=原因
  local body; body="$(mktemp)"
  cat > "$body" <<EOF
**⏰ 主目录线号残留告警（本机健康检查，#794）** — $(date '+%F %T')

- 主检出配置里残留 \`agentnexus.line=$1\`（$2）。
- 危害：主目录钩子或脚本一旦读取线号，会把主目录误认成第 $1 线（D-73：线号只设各线目录）。
- 删除：主目录运行 \`git config --worktree --unset agentnexus.line\`。
- 本机健康检查输出见 \`scripts/local/line_health.sh --status\`（同因 24 小时内只告警一次）。
EOF
  if deliver_body "$body"; then rm -f "$body"; return 0; else rm -f "$body"; return 1; fi
}

do_check() {
  mkdir -p "$HEALTH_DIR"
  local now now_e alerted=0 failed=0
  now="$(date '+%F %T')"; now_e="$(ts_to_epoch "$now")"
  for n in $LINES; do
    # 暂停中的线不告警（人工对话期间）
    [ -e "$STATE_HOME/line-$n.pause" ] && continue
    local last reason lastdesc hours
    last="$(last_success "$n")"
    if [ -z "$last" ]; then
      reason="无任何成功记录（line-tick 可能未安装：crontab $(cron_installed "$n")，状态目录 $( [ -d "$STATE_HOME/logs" ] && echo 存在 || echo 缺失 )）"
      lastdesc="从未"
    else
      local se; se="$(printf '%s' "$last" | cut -d'|' -f1)"
      lastdesc="$(printf '%s' "$last" | cut -d'|' -f2)"
      [ -z "$se" ] && continue
      hours=$(( (now_e - se) / 3600 ))
      [ "$hours" -lt "$STALE_HOURS" ] && continue
      reason="距最后成功 ${hours} 小时"
    fi
    # 同因 24h 去重：原因前缀 + 线号为键
    local key="$HEALTH_DIR/line-$n-last-alert"; local now_dedup="$(ts_to_epoch "$now")"
    if ! dedup_ok "$key" "$reason" "$now_dedup"; then
      continue
    fi
    if alert "$n" "$reason" "$lastdesc"; then
      # 发送成功才记去重键；失败下轮重试
      printf '%s|%s\n' "$reason" "$now_dedup" > "$key"
      alerted=$((alerted + 1))
    else
      failed=$((failed + 1))
    fi
  done
  # 主目录线号残留（#794）：残留即告警，文案带删除命令；同因 24h 去重
  local mline mreason
  mline="$(main_dir_line)"
  if [ -n "$mline" ]; then
    mreason="主目录残留线号 agentnexus.line=${mline}（D-73：线号只设各线目录）"
    if dedup_ok "$HEALTH_DIR/maindir-last-alert" "$mreason" "$now_e"; then
      if alert_maindir "$mline" "$mreason"; then
        printf '%s|%s\n' "$mreason" "$now_e" > "$HEALTH_DIR/maindir-last-alert"
        alerted=$((alerted + 1))
      else
        failed=$((failed + 1))
      fi
    fi
  fi
  if [ "$failed" -gt 0 ]; then
    echo "检查完成：$alerted 条告警，$failed 条发送失败"
  else
    echo "检查完成：$alerted 条告警"
  fi
}

do_self_test() {
  local tmp; tmp="$(mktemp -d)"
  mkdir -p "$tmp/logs"
  local old_ts fresh_ts
  old_ts="$(date -v-8H '+%F %T' 2>/dev/null || date -d '8 hours ago' '+%F %T')"
  fresh_ts="$(date -v-1H '+%F %T' 2>/dev/null || date -d '1 hour ago' '+%F %T')"
  # 线 1：8 小时前成功（应告警）
  printf '[%s] 第1线 结束，退出码 0\n' "$old_ts" > "$tmp/logs/line-1-$(date +%Y%m%d).log"
  # 线 2：1 小时前成功（不应告警）
  printf '[%s] 第2线 结束，退出码 0\n' "$fresh_ts" > "$tmp/logs/line-2-$(date +%Y%m%d).log"
  local cap="$tmp/alerts.txt"
  local out a1 a2 total
  out="$(LINE_TICK_HOME="$tmp" HEALTH_LINES="1 2" HEALTH_CAPTURE="$cap" HEALTH_ALERT_CMD=CAPTURE "$0" --check)"
  a1=$(grep -c "第 1 线" "$cap" 2>/dev/null || true); a1="${a1:-0}"
  a2=$(grep -c "第 2 线" "$cap" 2>/dev/null || true); a2="${a2:-0}"
  local rc=0
  if [ "$a1" -ge 1 ] && [ "$a2" -eq 0 ]; then
    echo "自测通过：陈旧(8h)→告警，正常(1h)→不告警"
  else
    echo "自测失败：line1 告警数=$a1（期望≥1），line2 告警数=$a2（期望 0）"; rc=1
  fi
  # 再跑一次 --check：同因去重应生效（不新增告警）
  out="$(LINE_TICK_HOME="$tmp" HEALTH_LINES="1 2" HEALTH_CAPTURE="$cap" HEALTH_ALERT_CMD=CAPTURE "$0" --check)"
  total=$(grep -c "第 1 线" "$cap" 2>/dev/null || true); total="${total:-0}"
  if [ "$total" -eq 1 ]; then echo "自测通过：同因 24h 去重生效（重复检查未新增）"
  else echo "自测失败：去重失效，line1 告警数=$total（期望 1）"; rc=1; fi
  # 3) 多词 ALERT_CMD 按词拆分执行（默认值 gh issue comment N --body-file 曾被整串当命令名，2026-12-05 修复）
  local tmp3; tmp3="$(mktemp -d)"
  mkdir -p "$tmp3/logs"
  printf '[%s] 第1线 结束，退出码 0\n' "$old_ts" > "$tmp3/logs/line-1-$(date +%Y%m%d).log"
  out="$(LINE_TICK_HOME="$tmp3" HEALTH_LINES="1" HEALTH_ALERT_CMD="echo ALERT-DELIVERY-OK" "$0" --check 2>&1)"
  if printf '%s' "$out" | grep -q "ALERT-DELIVERY-OK"; then
    echo "自测通过：多词 ALERT_CMD 按词拆分执行"
  else
    echo "自测失败：多词 ALERT_CMD 未正确执行"; rc=1
  fi
  out="$(LINE_TICK_HOME="$tmp3" HEALTH_LINES="2" HEALTH_ALERT_CMD="definitely-not-a-cmd-xyz" "$0" --check 2>&1)"
  if printf '%s' "$out" | grep -q "告警发送失败"; then
    echo "自测通过：发送失败会显式报错（不静默、不写去重键）"
  else
    echo "自测失败：发送失败被静默吞掉"; rc=1
  fi
  rm -rf "$tmp3"
  # 5) 主目录线号残留：假主目录设线号 → 告警；未设 → 不新增告警（#794）
  local tmp4; tmp4="$(mktemp -d)"
  git -C "$tmp4" init -q 2>/dev/null || true
  git -C "$tmp4" config agentnexus.line 4
  local cap4="$tmp4/alerts.txt"; : > "$cap4"
  LINE_TICK_HOME="$tmp" HEALTH_LINES="1" LINE_HEALTH_MAIN_DIR="$tmp4" HEALTH_CAPTURE="$cap4" "$0" --check >/dev/null 2>&1
  local a4; a4=$(grep -c "残留" "$cap4" 2>/dev/null || true); a4="${a4:-0}"
  git -C "$tmp4" config --unset agentnexus.line 2>/dev/null || true
  LINE_TICK_HOME="$tmp" HEALTH_LINES="1" LINE_HEALTH_MAIN_DIR="$tmp4" HEALTH_CAPTURE="$cap4" "$0" --check >/dev/null 2>&1
  local a4b; a4b=$(grep -c "残留" "$cap4" 2>/dev/null || true); a4b="${a4b:-0}"
  if [ "$a4" -ge 1 ] && [ "$a4b" -eq "$a4" ]; then
    echo "自测通过：主目录线号残留→告警，无线号→不告警"
  else
    echo "自测失败：主目录检查（残留告警=$a4 期望≥1；unset 后=$a4b 期望不增）"; rc=1
  fi
  rm -rf "$tmp4"
  rm -rf "$tmp"
  exit $rc
}

case "$mode" in
  --status) do_status ;;
  --check) do_check ;;
  --self-test) do_self_test ;;
  *) echo "用法：$0 --status|--check|--self-test" >&2; exit 2 ;;
esac

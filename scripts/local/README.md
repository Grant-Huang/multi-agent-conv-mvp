# 本地长程 / 故障辅助脚本（第 6 线）

不改 `crates/`、`web/src/`。权威设计见 `docs/testing/LOCAL_E2E.md` §5（W4）与 §6（W5）。

## soak.py

按“工作周”时间表驱动已启动的 AgentNexus：

```bash
python3 scripts/local/soak.py \
  --base http://127.0.0.1:8787 \
  --duration-hours 8 \
  --day-minutes 240 \
  --min-interval 120 --max-interval 300 \
  --out /tmp/line6-soak/events.jsonl
```

- `--day-minutes`：压缩一个“工作日”的墙钟分钟数（含上班+离开）。
- `--work-ratio`：日长中上班占比（默认 0.75）。

## soak_metrics.py

每 N 秒采样后端 RSS、FD、监听端口、DB/日志体积、agent 子进程数，写 CSV：

```bash
python3 scripts/local/soak_metrics.py \
  --pid "$(lsof -nP -iTCP:8787 -sTCP:LISTEN -t | head -1)" \
  --db data/agentnexus.db \
  --log-dir logs \
  --out /tmp/line6-soak/metrics.csv \
  --interval 300 \
  --duration-hours 8
```

## line_health.sh（各线定时任务健康检查，#628）

一条命令列出各线 line-tick 状态（cron 装没装、最后成功时间、最近退出码、是否暂停）：

```bash
bash scripts/local/line_health.sh --status
```

- `--check`：某线超过 `HEALTH_STALE_HOURS`（默认 6）小时没有成功跑完一轮 line-tick，向公告单（`HEALTH_ISSUE`，默认 #674 当月公告单）发告警；同因 24 小时内只告警一次，放 pause 文件的线不告警。纯 shell，不调用模型。
- `--self-test`：合成假日志自测（陈旧→告警、正常→不告警、同因去重），不联网、不耗用量。
- 状态文件在 `~/.agentnexus-lines/health-state/`。

**安装（每 2 小时一次，避开整点半点）**：`crontab -e` 加入（line-tick 本体没装时，`--check` 会按「无任何成功记录」告警，这正是真实状态，装好后告警自动消失）：

```
PATH=/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin
23 1,3,5,7,9,11,13,15,17,19,21,23 * * * /bin/bash $HOME/dev/AgentDeck/.base/multi-agent-conv-mvp/scripts/local/line_health.sh --check >> $HOME/.agentnexus-lines/health-check.log 2>&1
```

cron 里告警走 `gh issue comment`，需 gh 已登录；脚本路径用主检出（`.base/multi-agent-conv-mvp`），不用各线 worktree（会被重开/改名）。line-tick 本体的安装见 `scripts/lines/README.md` 第 3 节，不在本文件重复。

## 阶梯

1. 脚本冒烟（压缩时钟，≤1h）
2. **8h 冒烟**（真实模型 + ≥1 本机 agent）
3. 24h → 72h

证据写 `docs/testing/evidence/local-soak-<日期>.md`。

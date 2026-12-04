#!/bin/sh
# 同一评测集跑两套配置，再输出对比报告。
# 用法：evals/compare.sh 左.toml 右.toml [评测集.jsonl]
# 已有结果：evals/compare.sh --results 左.jsonl 右.jsonl
set -eu
cd "$(dirname "$0")/.."

if [ "${1:-}" = "--results" ]; then
  left=${2:?需要左侧 jsonl}
  right=${3:?需要右侧 jsonl}
  shift 3
  exec cargo run -q -p an-server --bin an-eval -- --compare "$left" "$right" "$@"
fi

left_cfg=${1:?需要左侧配置 toml}
right_cfg=${2:?需要右侧配置 toml}
dataset=${3:-evals/routing.jsonl}
stamp=$(date +%Y%m%d-%H%M%S)

cargo run -q -p an-server --bin an-eval -- "$left_cfg" "$dataset" --label "cmp-${stamp}-left"
cargo run -q -p an-server --bin an-eval -- "$right_cfg" "$dataset" --label "cmp-${stamp}-right"

left_result=$(find evals/results -name "*cmp-${stamp}-left*.jsonl" | head -n 1)
right_result=$(find evals/results -name "*cmp-${stamp}-right*.jsonl" | head -n 1)
if [ -z "$left_result" ] || [ -z "$right_result" ]; then
  echo "没有找到本次两份结果文件" >&2
  exit 1
fi

exec cargo run -q -p an-server --bin an-eval -- --compare "$left_result" "$right_result"

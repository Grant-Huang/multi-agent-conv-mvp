# 对比两次路由评测

同一份评测集，比较两次结果。两次可以来自两个 git 提交，也可以是同一次提交下的两套配置。不改路由代码，也不进每次提交的 CI。

提示词目前没有单独的版本号。报告里的提示词版本写成 `prompts.rs@<该侧提交>`，表示用的是那次提交里的 `crates/runtime/src/prompts.rs`。

## 一条命令跑两套配置

在仓库根目录：

```sh
evals/compare.sh config-a.toml config-b.toml evals/routing.jsonl
```

评测集可省略，默认 `evals/routing.jsonl`。脚本会各跑一遍 `an-eval`，再打印对比报告。需要本机能连上两份配置里的模型。

## 已经有两份结果

两次提交各自跑完后，把两份 `evals/results/*.jsonl` 拿来比。旁边的 `.summary.json` 会带上数据集版本、提交、模型、提示词版本；缺了就在命令里补上。

```sh
cargo run -p an-server --bin an-eval -- --compare \
  evals/results/左侧.jsonl evals/results/右侧.jsonl \
  --dataset-version "路由评测集 v2" \
  --left-sha <左侧提交> --right-sha <右侧提交> \
  --left-model <左侧模型> --right-model <右侧模型> \
  --out evals/reports/compare.md
```

报告包含：每条有差异的样本（通过与否、实际动作）、两侧准确率、新增错误、已修复。左侧通过而右侧失败的样本算新增错误。人为把一条路由规则改坏之后，这条样本应出现在新增错误里，右侧准确率应下降。

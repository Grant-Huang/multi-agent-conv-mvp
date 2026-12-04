# 验收用例

一个用例一个文件，目录是 [`cases/`](cases/)。特性元信息在 [`features/`](features/)，一个特性一个文件。特性的用例清单不在特性文件里重复，由用例文件的 `feature` 字段推导。

新增用例：在 `docs/testing/cases/` 加 `<用例编号>.yaml`（文件名与 `id` 相同）。字段见 [CASE_REGISTRY.md](CASE_REGISTRY.md)。

给人看的汇总表不入库。在仓库根执行：

```bash
node web/verification/build-registry.mjs
```

产物在 `web/test-results/features.json` 和 `web/test-results/CASES.md`（已 gitignore）。`npm run test:map` 会生成它们，CI 把这两份文件当作产物上传。

在途 PR 还在改旧的两个大文件时：先把 master 合进自己的分支。若 `features.json` 报“被修改又被删除”，用本分支那一版再迁移，然后丢掉旧文件：

```bash
git checkout --ours docs/testing/features.json docs/testing/CASES.md
node web/verification/migrate-pr-cases.mjs
git checkout origin/master -- docs/testing/CASES.md
git rm -f docs/testing/features.json
```

脚本会把相对“切换前最后一版旧文件”新增或改过的用例写成 `cases/<编号>.yaml`。两边都没动过的用例不会重写。


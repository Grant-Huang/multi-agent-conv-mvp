# SW-06 隔离 Odoo 模拟实例本机部署取证 — 2026-12-05

| 项 | 值 |
|---|---|
| Issue | #800（第 0 线解除 queued 后由第 6 线执行；D-165） |
| 日期 | 2026-12-05（America/Vancouver） |
| 清单 | MOM-MCP `docs/acceptance/ODOO_SIMULATION_LOCAL.md`（第 8 线交付，PR MOM-MCP#234） |
| 部署脚本提交 | MOM-MCP `master` @ `4986a46a`（脚本 blob `b9292e09`，克隆于部署时点） |
| 镜像摘要（compose 固定） | `odoo@sha256:03a47921f9eef2c225ded1167fe7828465d2b3177883f30d173bb1c3c792949b`、`postgres@sha256:ce81150802644ddfac1db4da9e63be6f2a3818aa6ee98a7a28838aeea65dc37a` |
| 宿主提交 | 本证据文档所在 PR 的提交（AgentDeck `line6/800-odoo-sim-evidence` 分支） |
| 宿主环境 | macOS（Darwin 27.2.0）arm64；colima VM（4 CPU / 8 GiB / 60 GiB，runtime=docker）；Docker server 29.2.1；Compose v2 5.1.3 |
| 凭据 | 每运行 4 个（postgres / odoo-db / odoo-admin / odoo-master），`~/.local/share/mom-sw06/<run>/`，权限 0600，openssl 32 字节随机；**只存本机，不入库、不出现在本证据** |

## 清单项 1：本机端口和镜像 — **通过**

两个运行并存（`docker ps`，compose 项目标签过滤）：

| 运行 | Compose 项目 | Odoo 发布 | PostgreSQL 发布 | 镜像摘要核对 |
|---|---|---|---|---|
| line6-demo | `mom-sw06-line6-demo` | `127.0.0.1:8069`（仅环回） | **0 条**（未发布） | 与 compose 固定摘要一致 |
| line6-demo2 | `mom-sw06-line6-demo2` | `127.0.0.1:8070`（仅环回） | **0 条**（未发布） | 与 compose 固定摘要一致 |

`docker port` 原始输出摘录：`127.0.0.1:8069->8069/tcp`、`127.0.0.1:8070->8069/tcp`；两个 postgres 容器均为 `5432/tcp`（未映射宿主）。

## 清单项 2：实例身份和按运行建库 — **通过（宿主绑定待复验）**

管理员侧只读 SQL（清单 §38 认可的引导验收方法）：

| 运行 | 数据库 | `mom_sw06.instance` | 期望 |
|---|---|---|---|
| line6-demo | `sw06_line6_demo` | `sw06:simulated:sw06_line6_demo` | `sw06:simulated:<数据库名>` ✓ |
| line6-demo2 | `sw06_line6_demo2` | `sw06:simulated:sw06_line6_demo2` | 同上 ✓ |

- 两运行各自独立 Compose 项目、独立数据库与卷、独立凭据目录；同机并存互不干扰。
- 脚本 verify 阶段输出：`provenance=simulated`（两运行一致）。
- **待复验**：宿主真实绑定（AgentDeck 侧）及「宿主绑定须声明模拟」——宿主接线未建（#816 拆分），接线后沿用本清单复验。

## 清单项 3～6 — **待复验**（清单 §50 明示：缺对应来源/宿主实现则标待复验，正式接线后沿用本清单）

| 项 | 状态 | 缺什么 |
|---|---|---|
| 主数据读回 | 待复验 | 需冻结场景数据与来源实现（设备/工艺/班次/BOM/物料/编号规则的灌入与投影比对） |
| 三方指纹 | 待复验 | 需 DES 冻结指纹与宿主绑定记录（本机仅有 Odoo 侧） |
| 越范围拒绝 | 待复验 | 需宿主授权绑定实现（跨运行 A/B 的授权与水位核对） |
| 1,440 分钟预热（O-04） | 待复验 | 需完整 DES 提交驱动——DES 驱动已拆至 **#816**；启动后本实例常驻，可随时接入计时 |

## O-03 与清理

- **未删除任何数据库或卷**（两运行数据保留，容器常驻）。如需删除，另行出方案报用户批准后执行。
- 验收后停止方式：`docker compose --project-name mom-sw06-line6-demo stop`（数据保留）；接续方式：原参数重跑部署脚本。

## 结论与下一步

- **部署与隔离取证：通过**（清单项 1、2）；项 3～6 待宿主/DES 接线后按本清单复验，不阻塞 #800 的部署部分关闭。
- 实测预热数据（O-04）待 #816 接入 DES 驱动后测量，届时直报第 0 线。
- 证据脱敏口径：本文仅含状态、标记与摘要，无凭据、无内部配置内容、无数据库导出。

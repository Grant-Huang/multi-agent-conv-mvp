//! Agent 之间共用的小工具：命令查找、`~` 展开、git 改动证据收集。

use anyhow::bail;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::AsyncReadExt;

use an_core::{truncate_chars, Artifact, Evidence};
use tokio::process::Command;

/// 展开路径开头的 `~`（子进程不经过 shell，`~` 不会被自动展开）
pub fn expand_tilde(s: &str) -> String {
    match std::env::var("HOME") {
        Ok(home) => expand_tilde_in(s, &home),
        Err(_) => s.into(),
    }
}

/// 同 [`expand_tilde`]，home 显式传入（测试零环境变量改动，避免并行互踩）
pub(crate) fn expand_tilde_in(s: &str, home: &str) -> String {
    match s.strip_prefix("~/") {
        Some(rest) => format!("{home}/{rest}"),
        None if s == "~" => home.to_string(),
        None => s.into(),
    }
}

/// 除 PATH 外额外查找的目录。
/// 从桌面应用或服务方式启动时 PATH 往往不完整，这些是 npm / pip / brew / cargo 等的常见安装位置。
const EXTRA_DIRS: &[&str] = &[
    "~/.npm-global/bin",
    "~/.local/bin",
    "~/.opencode/bin",
    "~/.bun/bin",
    "~/.cargo/bin",
    "~/.hermes/bin",
    "/opt/homebrew/bin",
    "/usr/local/bin",
];

/// 查找可执行文件：
/// - 含路径分隔符（如 `~/bin/x`、`./x`、`/usr/bin/x`）时直接检查该路径；
/// - 否则依次在 PATH 和常见安装目录中查找。
///
/// 只检查文件是否存在且可执行，不会运行它（有些 agent 的 `--version` 会启动交互）。
/// 命令解析（K5 统一定位，迁移清单②）三级顺序：
/// ①显式路径（含 `~`，用户自定命令照旧）→ ②目录候选（`catalog::resolve_in_catalog`，
/// 按预设逐 agent 声明的显式候选）→ ③宿主 PATH（**迁移期兜底**：与契约 §7②
/// 「先告警后拒绝」同构，命中时记 WARN `agent.command_from_path`；期满翻转拒绝
/// 随里程碑拍板）。
pub fn resolve_command(cmd: &str) -> Option<PathBuf> {
    let path_env = std::env::var_os("PATH");
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    resolve_command_in(cmd, path_env.as_deref(), home.as_deref())
}

/// 同 [`resolve_command`]，PATH 与 HOME 显式传入（测试零环境变量改动）
pub(crate) fn resolve_command_in(
    cmd: &str,
    path_env: Option<&std::ffi::OsStr>,
    home: Option<&std::path::Path>,
) -> Option<PathBuf> {
    let expanded = match home {
        Some(h) => expand_tilde_in(cmd, &h.to_string_lossy()),
        None => cmd.to_string(),
    };
    if expanded.contains('/') {
        let p = PathBuf::from(&expanded);
        return is_executable(&p).then_some(p);
    }
    if let Some(p) = crate::catalog::resolve_in_catalog_in(
        cmd,
        home.map(|h| h.to_string_lossy().into_owned()).as_deref(),
    ) {
        return Some(p);
    }
    let path_dirs = path_env
        .map(|p| std::env::split_paths(p).collect::<Vec<_>>())
        .unwrap_or_default();
    let extra_dirs = match home {
        Some(h) => EXTRA_DIRS
            .iter()
            .map(|d| PathBuf::from(expand_tilde_in(d, &h.to_string_lossy())))
            .collect::<Vec<_>>(),
        None => EXTRA_DIRS.iter().map(PathBuf::from).collect(),
    };
    let found = path_dirs
        .into_iter()
        .chain(extra_dirs)
        .map(|d| d.join(&expanded))
        .find(|p| is_executable(p));
    if found.is_some() {
        tracing::warn!(
            event = "agent.command_from_path",
            command = %cmd,
            "命令经宿主 PATH 定位（迁移期兜底；目录候选未命中）"
        );
    }
    found
}

pub(crate) fn is_executable(p: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        p.metadata()
            .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        p.is_file()
    }
}

/// 在工作目录执行 git 命令，返回 stdout（失败返回 None）
async fn git(workdir: &Path, args: &[&str]) -> Option<String> {
    git_with_index(workdir, None, args).await
}

/// 私有目录避免索引文件名竞争；最后一个 Git 操作退出后才删除 index/lock。
struct PrivateIndex {
    dir: PathBuf,
}
impl PrivateIndex {
    async fn copy_from(workdir: &Path) -> Option<Arc<Self>> {
        let dir = std::env::temp_dir().join(an_core::new_id("an-git-index"));
        std::fs::create_dir(&dir).ok()?;
        let index = Arc::new(Self { dir });
        let path = git(workdir, &["rev-parse", "--git-path", "index"]).await?;
        match std::fs::copy(workdir.join(path.trim()), index.path()) {
            Ok(_) => Some(index),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(index),
            Err(_) => None,
        }
    }
    fn path(&self) -> PathBuf {
        self.dir.join("index")
    }
}
impl Drop for PrivateIndex {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

struct CancelGit(Option<tokio::sync::oneshot::Sender<()>>);
impl Drop for CancelGit {
    fn drop(&mut self) {
        if let Some(tx) = self.0.take() {
            let _ = tx.send(());
        }
    }
}

/// 每条命令最多30秒；调用方取消后由拥有索引的任务终止并回收进程，再释放目录。
async fn git_with_index(
    workdir: &Path,
    index: Option<&Arc<PrivateIndex>>,
    args: &[&str],
) -> Option<String> {
    let mut cmd = Command::new("git");
    cmd.arg("-C")
        .arg(workdir)
        .args(args)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null());
    if let Some(index) = index {
        cmd.env("GIT_INDEX_FILE", index.path());
    }
    crate::proc_group::configure(&mut cmd);
    let lease = index.cloned();
    let (tx, mut rx) = tokio::sync::oneshot::channel();
    let _cancel = CancelGit(Some(tx));
    tokio::spawn(async move {
        let _lease = lease;
        let mut child = crate::proc_group::GroupChild::spawn(&mut cmd, "git-evidence").ok()?;
        let mut stdout = child.child_mut().stdout.take()?;
        let mut bytes = Vec::new();
        let result = {
            let operation = async {
                tokio::try_join!(
                    async {
                        let status = child.wait().await;
                        child.kill_leftovers();
                        status
                    },
                    stdout.read_to_end(&mut bytes)
                )
                .ok()
            };
            tokio::select! {
                r = operation => r,
                _ = tokio::time::sleep(Duration::from_secs(30)) => None,
                _ = &mut rx => None,
            }
        };
        if result.is_none() {
            child.terminate("cancelled_or_timeout").await;
        }
        result.and_then(|(status, _)| {
            status
                .success()
                .then(|| String::from_utf8_lossy(&bytes).to_string())
        })
    })
    .await
    .ok()
    .flatten()
}

/// 给工作区（含未跟踪文件，遵守 .gitignore）拍快照，返回 git 树对象的哈希。
/// 任务开始前调用，结束后用 [`collect_git_changes`] 只对比任务期间的改动。
/// 不是 git 仓库或 git 出错时返回 None。
pub async fn snapshot_worktree(workdir: &Path) -> Option<String> {
    git(workdir, &["rev-parse", "--is-inside-work-tree"]).await?;
    let tmp_index = PrivateIndex::copy_from(workdir).await?;
    let tree = match git_with_index(workdir, Some(&tmp_index), &["add", "-A"]).await {
        Some(_) => git_with_index(workdir, Some(&tmp_index), &["write-tree"])
            .await
            .map(|s| s.trim().to_string()),
        None => None,
    };
    tree.filter(|t| !t.is_empty())
}

/// 收集工作目录的代码改动：`git diff --stat` 作为证据，完整 diff 作为产物。
/// "Agent 说改好了"不等于"改对了"，审查要看证据。
/// `baseline` 为任务开始前 [`snapshot_worktree`] 的结果：有它时只包含任务期间的改动，
/// 没有时退回到与 HEAD 比较（会包含任务开始前就存在的未提交改动）。
pub async fn collect_git_changes(
    workdir: &Path,
    baseline: Option<&str>,
) -> (Vec<Evidence>, Vec<Artifact>) {
    let mut evidence = vec![];
    let mut artifacts = vec![];
    if git(workdir, &["rev-parse", "--is-inside-work-tree"])
        .await
        .is_none()
    {
        evidence.push(Evidence {
            kind: "git_diff_stat".into(),
            content: "工作目录不是 git 仓库，无法收集代码改动".into(),
        });
        return (evidence, artifacts);
    }
    let after = match baseline {
        Some(_) => snapshot_worktree(workdir).await,
        None => None,
    };
    // 所有 fallback 的读写都使用同一私有索引，保留既有 staged/unstaged 边界。
    let fallback = if baseline.is_some() && after.is_some() {
        None
    } else {
        PrivateIndex::copy_from(workdir).await
    };
    let (stat, diff, names) = match (baseline, after.as_deref(), fallback.as_ref()) {
        (Some(before), Some(after), _) => (
            git(workdir, &["diff", "--stat", before, after]).await,
            git(workdir, &["diff", before, after]).await,
            git(
                workdir,
                &["diff", "--name-only", "--diff-filter=ACMR", before, after],
            )
            .await,
        ),
        (_, _, Some(index))
            if git_with_index(workdir, Some(index), &["add", "-N", "."])
                .await
                .is_some() =>
        {
            (
                git_with_index(workdir, Some(index), &["diff", "--stat"]).await,
                git_with_index(workdir, Some(index), &["diff"]).await,
                git_with_index(
                    workdir,
                    Some(index),
                    &["diff", "--name-only", "--diff-filter=ACMR"],
                )
                .await,
            )
        }
        _ => (None, None, None),
    };
    if stat.is_none() || diff.is_none() || names.is_none() {
        evidence.push(Evidence {
            kind: "git_diff_stat".into(),
            content: "Git 证据不可用：采集失败、超时或无法建立私有索引".into(),
        });
        return (evidence, artifacts);
    }
    if let Some(stat) = stat {
        evidence.push(Evidence {
            kind: "git_diff_stat".into(),
            content: if stat.trim().is_empty() {
                "无改动".into()
            } else {
                stat
            },
        });
    }
    if let Some(diff) = diff.filter(|d| !d.trim().is_empty()) {
        artifacts.push(Artifact {
            kind: "diff".into(),
            name: "git diff".into(),
            content: truncate_chars(&diff, 20000),
        });
    }
    if let Some(names) = names {
        for rel in names
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .take(20)
        {
            if let Some(file) = read_text_file(workdir, rel).await {
                artifacts.push(file);
            }
        }
    }
    (evidence, artifacts)
}

/// 把工作区相对路径解析到工作目录内；越界则报错。文件工具与任务产物收集共用
/// （#500 与 R-20261120-M8 合流，避免双实现）。
///
/// 不依赖目标存在（写文件时目标还不存在）。边界判定两道：
/// ① 字面解析（`..` 逐级弹出、绝对路径拒绝）；
/// ② 对**已存在的最长前缀**做 canonicalize（解析符号链接）——工作区里的
///    `link -> 区外` 不得借道读写（如 `link/.ssh/id_rsa`）。尾部不存在的部分
///    不可能有链接可跟随，字面已在界内即安全。
pub fn resolve_in_workspace(root: &Path, rel: &str) -> anyhow::Result<PathBuf> {
    let mut out = root.to_path_buf();
    for comp in Path::new(rel).components() {
        match comp {
            Component::Normal(c) => out.push(c),
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() || !out.starts_with(root) {
                    bail!("路径越界：{rel}");
                }
            }
            // 绝对路径、Windows 盘符一律拒绝
            Component::RootDir | Component::Prefix(_) => bail!("只允许工作目录内的相对路径：{rel}"),
        }
    }
    if !out.starts_with(root) {
        bail!("路径越界：{rel}");
    }
    let root_canon = root.canonicalize()?;
    let mut probe = root_canon.clone();
    for comp in out.strip_prefix(root)?.components() {
        probe.push(comp);
        match probe.canonicalize() {
            Ok(real) => {
                if !real.starts_with(&root_canon) {
                    bail!("路径越界：{rel}");
                }
                // 已存在且在界内：以真实路径继续向下探测（可能刚跨过界内符号链接）
                probe = real;
            }
            Err(_) => break,
        }
    }
    Ok(out)
}

/// 把任务改过的文本文件收成可下载的产物。二进制和超过 512KB 的文件不内联。
async fn read_text_file(workdir: &Path, rel: &str) -> Option<Artifact> {
    // #500：同一 workspace 边界校验（符号链接借道读区外，I6/R-20261120-M8）
    let p = match resolve_in_workspace(workdir, rel) {
        Ok(p) => p,
        Err(_) => return None,
    };
    let bytes = tokio::fs::read(p).await.ok()?;
    if bytes.contains(&0) || bytes.len() > 512 * 1024 {
        return None;
    }
    let content = String::from_utf8(bytes).ok()?;
    Some(Artifact {
        kind: "file".into(),
        name: rel.into(),
        content,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_commands() {
        assert!(resolve_command("sh").is_some());
        assert!(resolve_command("/bin/sh").is_some());
        assert!(resolve_command("definitely-not-a-command-xyz").is_none());
        assert!(resolve_command("/no/such/file").is_none());
    }

    fn temp_repo() -> PathBuf {
        let dir = std::env::temp_dir().join(an_core::new_id("an-util-git"));
        std::fs::create_dir_all(&dir).unwrap();
        let git = |args: &[&str]| {
            std::process::Command::new("git")
                .arg("-C")
                .arg(&dir)
                .args(args)
                .output()
                .unwrap()
        };
        git(&["init", "-q"]);
        std::fs::write(dir.join("tracked.txt"), "v1\n").unwrap();
        git(&["add", "tracked.txt"]);
        git(&[
            "-c",
            "user.email=t@t",
            "-c",
            "user.name=t",
            "commit",
            "-q",
            "-m",
            "init",
        ]);
        dir
    }

    #[tokio::test]
    async fn diff_only_contains_changes_after_snapshot() {
        let dir = temp_repo();
        // 任务开始前就存在、尚未提交的改动：不属于本次任务
        std::fs::write(dir.join("old_untracked.py"), "print('old')\n").unwrap();
        let index_before = std::fs::read(dir.join(".git/index")).unwrap();

        let baseline = snapshot_worktree(&dir).await;
        assert!(baseline.is_some(), "git 仓库应能生成快照");

        // 任务期间的改动：新建文件 + 修改已提交文件
        std::fs::write(dir.join("new_file.py"), "print('new')\n").unwrap();
        std::fs::write(dir.join("tracked.txt"), "v2\n").unwrap();

        let (evidence, artifacts) = collect_git_changes(&dir, baseline.as_deref()).await;
        // diff 只在文本非空时才写入，后面还可能有 kind=file。不能靠下标 0。
        let diff = &artifacts
            .iter()
            .find(|a| a.kind == "diff")
            .expect("有改动时应有 kind=diff 的产物")
            .content;
        assert!(
            diff.contains("new_file.py") && diff.contains("tracked.txt"),
            "{diff}"
        );
        assert!(
            !diff.contains("old_untracked.py"),
            "任务开始前已有的改动不应计入：{diff}"
        );
        let stat = &evidence
            .iter()
            .find(|e| e.kind == "git_diff_stat")
            .unwrap()
            .content;
        assert!(
            stat.contains("new_file.py") && !stat.contains("old_untracked.py"),
            "{stat}"
        );
        assert_eq!(
            std::fs::read(dir.join(".git/index")).unwrap(),
            index_before,
            "不应改动用户仓库的暂存区"
        );
        let file = artifacts
            .iter()
            .find(|a| a.kind == "file" && a.name == "new_file.py")
            .expect("新建文件应能下载");
        assert_eq!(file.content, "print('new')\n");
    }

    #[tokio::test]
    async fn no_changes_after_snapshot() {
        let dir = temp_repo();
        std::fs::write(dir.join("old_untracked.py"), "print('old')\n").unwrap();
        let baseline = snapshot_worktree(&dir).await;
        let (evidence, artifacts) = collect_git_changes(&dir, baseline.as_deref()).await;
        assert!(artifacts.is_empty(), "没有新改动时不应有 diff 产物");
        assert_eq!(
            evidence
                .iter()
                .find(|e| e.kind == "git_diff_stat")
                .unwrap()
                .content,
            "无改动"
        );
    }

    #[tokio::test]
    async fn snapshot_outside_git_repo() {
        let dir = std::env::temp_dir().join(an_core::new_id("an-util-nogit"));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(snapshot_worktree(&dir).await.is_none());
        let (evidence, artifacts) = collect_git_changes(&dir, None).await;
        assert!(artifacts.is_empty());
        assert!(evidence[0].content.contains("不是 git 仓库"));
    }

    /// K5（迁移清单②）：目录候选命中优先于宿主 PATH——两处同名可执行，取目录侧
    /// （path/home 显式注入，不读环境变量，不与并行测试互踩）
    #[test]
    fn resolve_command_prefers_catalog_over_path() {
        let root = std::env::temp_dir().join(an_core::new_id("k5util"));
        let home = root.join("home");
        let path_bin = root.join("pathbin");
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(&path_bin).unwrap();
        let mk = |p: &std::path::Path| {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, "#!/bin/sh\nexit 0\n").unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
            }
        };
        let catalog_hit = home.join(".hermes/bin/hermes");
        let path_hit = path_bin.join("hermes");
        mk(&catalog_hit);
        mk(&path_hit);
        let got = resolve_command_in("hermes", Some(path_bin.as_os_str()), Some(&home));
        assert_eq!(got, Some(catalog_hit), "目录候选应优先于宿主 PATH");
        // 目录候选未命中（home 里没有 .hermes）→ PATH 兜底照常工作（迁移期保留）
        let empty_home = root.join("empty-home");
        std::fs::create_dir_all(&empty_home).unwrap();
        let fallback = resolve_command_in("hermes", Some(path_bin.as_os_str()), Some(&empty_home));
        assert_eq!(fallback, Some(path_hit), "PATH 兜底应命中（迁移期保留）");
        let _ = std::fs::remove_dir_all(&root);
    }
}

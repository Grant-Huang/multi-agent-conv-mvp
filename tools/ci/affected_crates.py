#!/usr/bin/env python3
"""按 workspace 依赖图选择要跑的 crate（#434）。

改了哪个 crate，就测它以及依赖它的 crate。下面这些情况依赖图判断不了，一律全量
（打印 ALL）：根清单、锁文件、工具链、config/、fixtures/、.github/、构建脚本、
编进二进制的文档、生成的 bindings，以及任何对不上包的路径。

标准输入：一行一个改动路径。标准输出：ALL，或每行一个包名。
判断失败也打印 ALL，退出码仍为 0：宁可多测，不可漏测。
"""
from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path
from typing import Iterable

# 命中任一即全量。crates/<包>/Cargo.toml 不算根清单。
_FULL_EXACT = {"Cargo.toml", "Cargo.lock", "rust-toolchain.toml"}
_FULL_PREFIXES = (
    "config/",
    "fixtures/",
    ".github/",
    ".cargo/",
    "web/src/bindings/",
    "docs/mom/",
    "web/mom/",
)


def _norm(path: str) -> str:
    while path.startswith("./"):
        path = path[2:]
    return path


def needs_all(path: str) -> bool:
    path = _norm(path)
    if path in _FULL_EXACT or path.endswith("build.rs"):
        return True
    return any(path == prefix.rstrip("/") or path.startswith(prefix) for prefix in _FULL_PREFIXES)


def packages_from_metadata(meta: dict, workspace: Path) -> list[dict]:
    """从 cargo metadata 取出工作区成员：包名、相对根目录、路径依赖的包名。"""
    members = set(meta.get("workspace_members") or [])
    by_id = {pkg["id"]: pkg for pkg in meta.get("packages") or []}
    found: list[dict] = []
    for member_id in members:
        pkg = by_id.get(member_id)
        if pkg is None:
            continue
        root = Path(pkg["manifest_path"]).parent
        try:
            rel = root.relative_to(workspace).as_posix()
        except ValueError:
            continue
        deps = [
            dep["name"]
            for dep in pkg.get("dependencies") or []
            if dep.get("path") and dep.get("name")
        ]
        found.append({"name": pkg["name"], "root": rel, "deps": deps})
    return found


def _owner(path: str, packages: list[dict]) -> str | None:
    path = _norm(path)
    best: str | None = None
    best_len = -1
    for pkg in packages:
        root = str(pkg["root"]).rstrip("/") + "/"
        if path.startswith(root) and len(root) > best_len:
            best = str(pkg["name"])
            best_len = len(root)
    return best


def select(paths: Iterable[str], packages: list[dict]) -> list[str] | None:
    """返回要测的包名（排序）。None 表示全量。"""
    changed = [_norm(path) for path in paths if path and path.strip()]
    if not changed or not packages:
        return None
    names = {str(pkg["name"]) for pkg in packages}
    for pkg in packages:
        for dep in pkg["deps"]:
            if dep not in names:
                return None

    seeds: list[str] = []
    for path in changed:
        if needs_all(path):
            return None
        owner = _owner(path, packages)
        if owner is None:
            return None
        seeds.append(owner)

    reverse: dict[str, set[str]] = {name: set() for name in names}
    for pkg in packages:
        for dep in pkg["deps"]:
            reverse[dep].add(str(pkg["name"]))

    seen = set(seeds)
    stack = list(seeds)
    while stack:
        current = stack.pop()
        for child in reverse.get(current, ()):
            if child not in seen:
                seen.add(child)
                stack.append(child)
    return sorted(seen)


def untested_failures(selected: list[str] | None, failed: Iterable[str]) -> list[str]:
    """全量失败、但当天增量没测到的包。selected 为 None（当时是全量）时没有漏测。"""
    if selected is None:
        return []
    covered = set(selected)
    return sorted({name for name in failed if name not in covered})


def main(argv: list[str] | None = None) -> int:
    del argv
    try:
        raw = subprocess.check_output(
            ["cargo", "metadata", "--format-version", "1", "--no-deps"],
            text=True,
        )
        packages = packages_from_metadata(json.loads(raw), Path.cwd())
        selected = select((line.rstrip("\n") for line in sys.stdin), packages)
    except Exception:  # noqa: BLE001 —— 判断不了就全量
        print("ALL")
        return 0
    if selected is None:
        print("ALL")
    else:
        for name in selected:
            print(name)
    return 0


if __name__ == "__main__":
    sys.exit(main())

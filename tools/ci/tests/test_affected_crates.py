"""affected_crates.py：叶子只测下游，判断不了就全量。"""
from pathlib import Path

import affected_crates as ac

PACKAGES = [
    {"name": "an-core", "root": "crates/core", "deps": []},
    {"name": "an-llm", "root": "crates/llm", "deps": ["an-core"]},
    {"name": "an-runtime", "root": "crates/runtime", "deps": ["an-core", "an-llm"]},
    {"name": "an-server", "root": "crates/server", "deps": ["an-runtime"]},
]


def test_leaf_crate_tests_only_itself():
    assert ac.select(["crates/server/src/main.rs"], PACKAGES) == ["an-server"]


def test_middle_crate_includes_dependents():
    assert ac.select(["crates/llm/src/lib.rs"], PACKAGES) == [
        "an-llm",
        "an-runtime",
        "an-server",
    ]


def test_core_reaches_almost_everything():
    selected = ac.select(["crates/core/src/lib.rs"], PACKAGES)
    assert selected == ["an-core", "an-llm", "an-runtime", "an-server"]


def test_lockfile_config_and_build_script_are_full():
    assert ac.select(["Cargo.lock"], PACKAGES) is None
    assert ac.select(["config/risk-policy.toml"], PACKAGES) is None
    assert ac.select(["crates/llm/build.rs"], PACKAGES) is None
    assert ac.select(["fixtures/seed.json"], PACKAGES) is None
    assert ac.select(["docs/mom/DESIGN.md"], PACKAGES) is None


def test_unknown_path_is_full():
    assert ac.select(["scripts/not-a-crate.sh"], PACKAGES) is None


def test_unmapped_dependency_is_full():
    broken = [{"name": "an-llm", "root": "crates/llm", "deps": ["missing"]}]
    assert ac.select(["crates/llm/src/lib.rs"], broken) is None


def test_gap_is_empty_when_the_run_was_full():
    assert ac.untested_failures(None, ["an-llm"]) == []


def test_gap_lists_failures_outside_the_selection():
    assert ac.untested_failures(["an-server"], ["an-server", "an-llm"]) == ["an-llm"]


def test_metadata_uses_workspace_relative_roots(tmp_path: Path):
    workspace = tmp_path
    meta = {
        "workspace_members": ["id-core"],
        "packages": [
            {
                "id": "id-core",
                "name": "an-core",
                "manifest_path": str(workspace / "crates" / "core" / "Cargo.toml"),
                "dependencies": [],
            }
        ],
    }
    found = ac.packages_from_metadata(meta, workspace)
    assert found == [{"name": "an-core", "root": "crates/core", "deps": []}]
